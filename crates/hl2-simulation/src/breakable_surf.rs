//! func_breakable_surf (Source SDK `game/server/func_breakablesurf.cpp` CBreakableSurface):
//! a window, solid until its first hit. That hit (`Window::die`) builds a grid of 12-unit
//! panes (at most 16 per axis, stretched), plays the face's break sound, fires OnBreak and
//! makes the window a non-solid trigger. Panes then go by trace damage, blasts, the Shatter
//! input and touch, and unsupported panes fall in the same tick ([`window`]).
//!
//! Wiring: brush_solidity makes whole windows solid; a crack sets the state's `not_solid`, so
//! the host drops the collider. Shots and club swings then cross a cracked window as retail's
//! TraceAttackToTriggers does (the shot is not stopped; the pane where it crosses, its edge
//! neighbour and the panes above go even through a hole). Damage aimed at a window is taken
//! out of the entity damage list ([`Scene::breakable_surf_damage`]); the host passes the
//! boxes that touch cracked windows ([`Scene::touch_breakable_surfs`]).
pub mod falling;
pub mod grid;
#[cfg(test)]
mod tests;
pub mod window;

use crate::entities::Scene;
use crate::physics::{Physics, RayHit};
use crate::player_damage::{DMG_BLAST, DMG_BULLET, DMG_CLUB, DMG_SONIC};
use crate::projectiles::{Attacker, Damage, DamageTarget};
use glam::Vec3;
use modkit_core::{parse_vec3, Entity, World};
use serde::Serialize;
use std::collections::BTreeMap;
pub use window::{Ctx, Window};

/// What window logic sends back to the scene and the host.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The first break: the window is no longer solid.
    Cracked(usize),
    /// The face material's break sound (PhysBreakSound) at the window.
    BreakSound(usize, Vec3),
    /// CBreakable::DamageSound for a pane, or CBreakable::Die's sound for the Break input.
    PaneSound(&'static str, Vec3),
    /// An output with its activator.
    Output(usize, &'static str, usize),
    /// A pane bursts into shards (CreateShards) from its corner.
    Shatter {
        id: usize,
        pane: (usize, usize),
        position: Vec3,
        force: Vec3,
    },
    /// A pane falls whole (CWindowPane at its corner).
    Drop {
        id: usize,
        pane: (usize, usize),
        position: Vec3,
    },
    /// UTIL_Remove (the Break input).
    Remove(usize),
}

/// One window for the report.
#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub id: usize,
    pub cracked: bool,
    pub broken: usize,
    pub grid: Option<(usize, usize)>,
}

#[derive(Default)]
pub struct BreakableSurfs {
    pub pieces: Vec<falling::Piece>,
    windows: BTreeMap<usize, Window>,
    events: Vec<Event>,
    /// Keep bursts across fixed ticks until the next presentation can consume them.
    pub(crate) breaks: Vec<(u64, f64, Event)>,
    pub(crate) serial: u64,
    /// Random draws taken so far (the salt of the next one).
    draws: u64,
    cracked: bool,
}

/// QUAD_ERR_MULT_FACES and QUAD_ERR_NOT_QUAD: vbsp's verdict on the face.
fn rejected(e: &Entity) -> bool {
    matches!(e.get("error").map(str::trim), Some("1" | "2"))
}

/// The window's brush model.
fn brush_model<'a>(world: &'a World, e: &Entity) -> Option<&'a modkit_core::BrushModel> {
    let model = e.get("model")?.strip_prefix('*')?.parse::<usize>().ok()?;
    world.brush_models.iter().find(|m| m.id == model)
}

/// The drawn materials of the window's brush model (tool faces aside), one for all looks of the
/// same: Spawn rejects a model with more than one.
fn materials(model: &modkit_core::BrushModel) -> Vec<&str> {
    let mut names: Vec<&str> = model
        .surfaces
        .iter()
        .map(|s| s.material.as_str())
        .filter(|m| !m.to_ascii_lowercase().starts_with("tools/"))
        .collect();
    names.sort_unstable();
    let base = modkit_core::look::base;
    names.dedup_by(|a, b| base(a).eq_ignore_ascii_case(base(b)));
    names
}

/// A window from its keys, or None when Spawn removes it.
pub fn spawn_window(world: &World, e: &Entity) -> Option<Window> {
    let corner = |key| e.get(key).and_then(parse_vec3);
    let corners = [
        corner("lowerleft")?,
        corner("lowerright")?,
        corner("upperleft")?,
        corner("upperright")?,
    ];
    let model = brush_model(world, e);
    if rejected(e) || model.is_some_and(|m| materials(m).len() > 1) {
        return None;
    }
    let origin = e.origin();
    let bounds = model.map_or_else(
        || {
            let min = corners
                .iter()
                .copied()
                .reduce(Vec3::min)
                .unwrap_or_default();
            let max = corners
                .iter()
                .copied()
                .reduce(Vec3::max)
                .unwrap_or_default();
            (min - Vec3::ONE, max + Vec3::ONE)
        },
        |m| (origin + m.mins, origin + m.maxs),
    );
    let number = |key, default| crate::entities::number(e, key, default).trunc();
    let mut window = Window::new(corners, number("fragility", 100.), 0, bounds);
    window.material = number("material", 0.) as i32;
    window.tile = number("surfacetype", 0.) == 1.;
    window.break_sound = model
        .and_then(|m| materials(m).first().map(|m| m.to_ascii_lowercase()))
        .and_then(|m| world.material_surfaceprops.get(&m))
        .and_then(|prop| world.surface_materials.get(prop))
        .or_else(|| world.surface_materials.get("glass"))
        .and_then(|m| m.break_sound.clone());
    Some(window)
}

/// The segment's crossing of the window's quad: where TraceAttackToTriggers' ClipRayToEntity
/// meets the brush.
fn crossing(grid: &grid::Grid, start: Vec3, end: Vec3) -> Option<Vec3> {
    let (a, b) = (
        grid.normal.dot(start - grid.corner),
        grid.normal.dot(end - grid.corner),
    );
    if a * b > 0. || a == b {
        return None;
    }
    let point = start + (end - start) * (a / (a - b));
    let (w, h) = grid.pane_pos(point);
    let inside = (0. ..=grid.wide as f32).contains(&w) && (0. ..=grid.high as f32).contains(&h);
    inside.then_some(point)
}

fn activator(attacker: Attacker) -> Option<usize> {
    match attacker {
        Attacker::None => None,
        Attacker::Player => Some(usize::MAX),
        Attacker::Entity(id) => Some(id),
    }
}

impl BreakableSurfs {
    /// Every func_breakable_surf; the ids Spawn removes.
    pub fn spawn(&mut self, world: &World) -> Vec<usize> {
        *self = Self::default();
        let mut removed = Vec::new();
        for (id, e) in world.entities.iter().enumerate() {
            if e.class() != "func_breakable_surf" {
                continue;
            }
            match spawn_window(world, e) {
                Some(window) => {
                    self.windows.insert(id, window);
                }
                None => removed.push(id),
            }
        }
        removed
    }
    pub fn has_glass(&self) -> bool {
        self.windows.values().any(|w| !w.tile)
    }
    pub fn sound_cues(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.windows.values().flat_map(|w| {
            [w.damage_sound(), w.break_input_sound()]
                .into_iter()
                .flatten()
        })
    }
    pub fn get(&self, id: usize) -> Option<&Window> {
        self.windows.get(&id)
    }
    pub fn expire_bursts(&mut self, time: f64) {
        self.breaks.retain(|(_, at, _)| time - at < 0.5);
    }
    pub fn any_cracked(&self) -> bool {
        self.cracked
    }
    /// Whether `point` lies within `margin` of a cracked window's bounds.
    pub fn near_cracked(&self, point: Vec3, margin: f32) -> bool {
        (self.windows.values()).any(|w| {
            w.cracked()
                && point.cmpge(w.bounds.0 - margin).all()
                && point.cmple(w.bounds.1 + margin).all()
        })
    }
    pub fn summaries(&self) -> Vec<Summary> {
        (self.windows.iter())
            .map(|(&id, w)| Summary {
                id,
                cracked: w.cracked(),
                broken: w.grid.as_ref().map_or(0, grid::Grid::broken_count),
                grid: w.grid.as_ref().map(|g| (g.wide, g.high)),
            })
            .collect()
    }
    /// Runs a rule on one window with the deterministic draws of this entity and time.
    fn run(
        &mut self,
        (id, activator, time): (usize, Option<usize>, f64),
        rule: impl FnOnce(&mut Window, &mut Ctx),
    ) -> bool {
        let Some(window) = self.windows.get_mut(&id) else {
            return false;
        };
        let draws = &mut self.draws;
        let mut random = || {
            *draws += 1;
            crate::fire::roll(id, time, *draws)
        };
        let mut ctx = Ctx {
            id,
            activator,
            events: &mut self.events,
            random: &mut random,
        };
        rule(window, &mut ctx);
        self.cracked |= window.cracked();
        true
    }
}

impl Scene {
    /// Spawn: windows from their keys; rejected faces are removed.
    pub(crate) fn spawn_breakable_surfs(&mut self, world: &World) {
        for id in self.breakable_surfs.spawn(world) {
            self.remove_entity(id);
        }
    }
    /// A blast's aim point when the entity has no collider to aim at: a window's centre (its
    /// collider goes once it cracks; RadiusDamage aims at WorldSpaceCenter), an NPC's chest,
    /// else the origin.
    pub(crate) fn blast_target(&self, entity: &Entity, id: usize) -> Vec3 {
        if let Some(window) = self.breakable_surfs.get(id) {
            return window.center();
        }
        let chest = if entity.class().starts_with("npc_") {
            Vec3::Z * 36.
        } else {
            Vec3::ZERO
        };
        self.states[id].origin + chest
    }
    fn live_window(&self, id: usize) -> bool {
        self.states.get(id).is_some_and(|s| !s.killed) && self.breakable_surfs.get(id).is_some()
    }
    /// Applies the queued window events: outputs, sounds, collider removal.
    fn apply_breakable_surf_events(&mut self) {
        for event in std::mem::take(&mut self.breakable_surfs.events) {
            match event {
                Event::Cracked(id) => self.states[id].not_solid = true,
                Event::BreakSound(id, at) => {
                    let name = self
                        .breakable_surfs
                        .get(id)
                        .and_then(|w| w.break_sound.clone());
                    self.sounds
                        .extend(name.map(|name| crate::sounds::SoundRequest {
                            origin: Some(at),
                            ..name.as_str().into()
                        }));
                }
                Event::PaneSound(name, at) => self.sounds.push(crate::sounds::SoundRequest {
                    origin: Some(at),
                    ..name.into()
                }),
                Event::Output(id, name, activator) => self.fire(id, name, activator),
                Event::Remove(id) => self.remove_entity(id),
                Event::Shatter { .. } | Event::Drop { .. } => {
                    let windows = &mut self.breakable_surfs;
                    windows.serial += 1;
                    if let Event::Drop { id, pane, position } = event {
                        windows.drop_piece(id, pane, position, self.time);
                    }
                    windows.breaks.push((windows.serial, self.time, event));
                }
            }
        }
    }
    /// Shatter (x y radius) and Break (CBreakable::Break -> CBreakable::Die: its sound,
    /// OnBreak and removal; the brush gibs are not modeled).
    pub(crate) fn breakable_surf_input(
        &mut self,
        id: usize,
        input: &str,
        parameter: &str,
        activator: usize,
    ) -> bool {
        let time = self.time;
        let handled = match input {
            "shatter" => {
                let value = parse_vec3(parameter).unwrap_or_default();
                let rule = |w: &mut Window, ctx: &mut Ctx| w.shatter_input(ctx, value);
                self.breakable_surfs.run((id, None, time), rule)
            }
            "break" => self
                .breakable_surfs
                .run((id, Some(activator), time), |w, ctx| {
                    if w.breakable() {
                        let at = w.center();
                        ctx.events
                            .extend(w.break_input_sound().map(|s| Event::PaneSound(s, at)));
                        ctx.events.push(Event::Output(ctx.id, "OnBreak", activator));
                        ctx.events.push(Event::Remove(ctx.id));
                    }
                }),
            _ => false,
        };
        self.apply_breakable_surf_events();
        handled
    }
    /// Takes the damage aimed at windows out of `damage` and applies it: bullets, clubs,
    /// blasts and sonic damage as TraceAttack at the damage position, the rest as
    /// OnTakeDamage.
    pub fn breakable_surf_damage(&mut self, damage: &mut Vec<Damage>) {
        if self.breakable_surfs.windows.is_empty() || damage.is_empty() {
            return;
        }
        let mut taken = Vec::new();
        damage.retain(|d| match d.target {
            DamageTarget::Entity(id) if self.breakable_surfs.get(id).is_some() => {
                taken.push(*d);
                false
            }
            _ => true,
        });
        for d in taken {
            let DamageTarget::Entity(id) = d.target else {
                continue;
            };
            if !d.amount.is_finite() || d.amount < 0. || !self.live_window(id) {
                continue;
            }
            let key = (id, activator(d.attacker), self.time);
            self.breakable_surfs.run(key, |w, ctx| {
                if d.kind & (DMG_BULLET | DMG_CLUB | DMG_BLAST | DMG_SONIC) != 0 {
                    w.trace_attack(ctx, d.kind, (d.origin, d.direction));
                } else {
                    w.take_damage(ctx, d.kind);
                }
            });
        }
        self.apply_breakable_surf_events();
    }
    /// TraceAttackToTriggers for a shot or swing from `start` to `end`: every cracked window
    /// the segment crosses takes the trace attack where it crosses.
    pub fn attack_breakable_surfs(&mut self, (start, end): (Vec3, Vec3), kind: u32, by: usize) {
        if !self.breakable_surfs.any_cracked() {
            return;
        }
        let dir = (end - start).normalize_or_zero();
        let crossed: Vec<(usize, Vec3)> = (self.breakable_surfs.windows.iter())
            .filter(|(id, _)| self.states.get(**id).is_some_and(|s| !s.killed))
            .filter_map(|(&id, w)| Some((id, crossing(w.grid.as_ref()?, start, end)?)))
            .collect();
        for (id, point) in crossed {
            let key = (id, Some(by), self.time);
            self.breakable_surfs
                .run(key, |w, ctx| w.trace_attack(ctx, kind, (point, dir)));
        }
        self.apply_breakable_surf_events();
    }
    /// A bullet's TraceAttackToTriggers from the muzzle to what the shot hit, by `shooter`.
    pub fn shot_breakable_surfs(&mut self, segment: (Vec3, Vec3), shooter: usize) {
        self.attack_breakable_surfs(segment, DMG_BULLET, shooter);
    }
    /// The player's FireBullets trace (`Physics::bullet_ray`), then its TraceAttackToTriggers
    /// through the cracked windows on the way.
    pub fn player_bullet_ray(
        &mut self,
        physics: &Physics,
        origin: Vec3,
        direction: Vec3,
        distance: f32,
    ) -> Option<RayHit> {
        let hit = physics.bullet_ray(origin, direction, distance, &[]);
        let end = hit.map_or(origin + direction * distance, |h| h.position);
        self.shot_breakable_surfs((origin, end), usize::MAX);
        hit
    }
    /// SurfaceTouch: a box (and its velocity) touching cracked windows breaks their panes.
    pub fn touch_breakable_surfs(&mut self, bounds: (Vec3, Vec3), velocity: Vec3) {
        let mut from = 0;
        let mut touched = false;
        while let Some((&id, window)) = self.breakable_surfs.windows.range(from..).next() {
            from = id + 1;
            let alive = self.states.get(id).is_some_and(|s| !s.killed);
            if !alive || !window.touched_by(bounds) {
                continue;
            }
            touched = true;
            let key = (id, None, self.time);
            let rule = |w: &mut Window, ctx: &mut Ctx| w.touch(ctx, bounds, velocity);
            self.breakable_surfs.run(key, rule);
        }
        if touched {
            self.apply_breakable_surf_events();
        }
    }
}
