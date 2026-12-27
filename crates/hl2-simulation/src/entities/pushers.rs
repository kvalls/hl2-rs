//! Doors and the other movers that push what stands in their way, or stop (SDK physics_main.cpp
//! PerformPush: Blocked, StartBlocked, EndBlocked). Before the scene's tick each mover's next
//! step is tried in the physics world: the player and the NPCs in its way are moved along, and
//! when one has no room nobody moves and the mover keeps its place for this tick. What a
//! blocked mover then does is its class's own rule. A mover at rest costs nothing.

use super::{number, Scene, State, PLAYER};
use crate::{
    npc_probe::{ActorHull, Hull},
    physics::Physics,
    player_damage::{DamageInfo, DMG_CRUSH},
    projectiles::{Attacker, Damage, DamageTarget},
    trains::Push,
};
use glam::{Quat, Vec3};
use modkit_core::{movement::Player, World};
use std::collections::{BTreeMap, BTreeSet};

pub(super) mod door_use;
#[cfg(test)]
mod tests;

/// How long EntityPhysics_CreateSolver lets a prop pass a door that has to close.
const SPARED_SECONDS: f64 = 4.;
/// SF_DOOR_PASSABLE.
const PASSABLE: u32 = 8;
/// SF_DOOR_NONSOLID_TO_PLAYER.
const NONSOLID_TO_PLAYER: u32 = 4;

/// What a pusher's move does to a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shove {
    Untouched,
    /// Where it ends up, and the yaw it turned by in degrees.
    Moved(Vec3, f32),
    /// It cannot get out of the way.
    Blocked,
}

/// Who stands in a mover's way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocker {
    Player,
    Entity(usize),
}

impl Blocker {
    fn activator(self) -> usize {
        match self {
            Self::Player => PLAYER,
            Self::Entity(id) => id,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Met {
    Itself,
    /// Another leaf of the same door met the blocker.
    ByLeaf,
    /// A door of its name turned it round this tick: it sets off with the next.
    Turned,
}

#[derive(Clone, Copy)]
struct Held {
    by: Blocker,
    met: Met,
}

/// The local player's push of this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerPush {
    pub moved: Vec3,
    /// Degrees the view turns by.
    pub yaw: f32,
}

#[derive(Default)]
pub struct Pushers {
    /// The movers that keep their place this tick.
    held: BTreeMap<usize, Held>,
    /// m_pBlocker: who blocked a mover when it last tried to move.
    blocked: BTreeMap<usize, Blocker>,
    /// Props that pass a door until a time.
    spared: Vec<(usize, usize, f64)>,
    /// `spared` the physics world does not know yet.
    to_spare: Vec<(usize, usize)>,
    /// Doors whose handle was turned.
    uses: BTreeMap<usize, door_use::DoorUse>,
    /// Door leaves that open toward the player, whose far side is not clear.
    toward: BTreeSet<usize>,
    pub player: Option<PlayerPush>,
}

/// SF_DOOR_PASSABLE brush doors are not solid.
pub(super) fn passable(e: &modkit_core::Entity) -> bool {
    is_brush_door(e.class()) && number(e, "spawnflags", 0.) as u32 & PASSABLE != 0
}

/// SF_DOOR_NONSOLID_TO_PLAYER brush doors stop everybody else.
pub(crate) fn passes_player(e: &modkit_core::Entity) -> bool {
    is_brush_door(e.class()) && number(e, "spawnflags", 0.) as u32 & NONSOLID_TO_PLAYER != 0
}

fn is_brush_door(class: &str) -> bool {
    matches!(class, "func_door" | "func_door_rotating")
}

/// The share of its way a door or linear mover is at after this tick, `None` at rest.
pub(super) fn next_fraction(s: &State, dt: f32) -> Option<f32> {
    let left = s.target - s.fraction;
    (left.abs() > 0.00001).then(|| s.fraction + left.clamp(-s.rate * dt, s.rate * dt))
}

/// Where a mover is with its closed pose where it is now (its parent may have moved it).
fn pose_at(s: &State, fraction: f32) -> (Vec3, Quat) {
    let turn = |fraction: f32| Quat::from_axis_angle(s.axis, s.angle * fraction);
    let closed = s.rotation * turn(s.fraction).inverse();
    let way = closed * (s.base_rotation.inverse() * s.translation);
    (
        s.origin + way * (fraction - s.fraction),
        closed * turn(fraction),
    )
}

/// The player's hull.
fn player_hull(player: &Player) -> ActorHull {
    let height = if player.crouched { 36. } else { 72. };
    ActorHull {
        entity: None,
        feet: player.feet,
        hull: Hull {
            mins: Vec3::new(-16., -16., 0.),
            maxs: Vec3::new(16., 16., height),
        },
    }
}

impl Scene {
    /// Tries this tick's moves of the doors, buttons and linear movers: moves the NPCs, notes
    /// the player's push for the host, and holds the movers that have no way. Comes before
    /// `tick`, which moves them.
    pub fn clear_the_way(
        &mut self,
        world: &World,
        physics: &mut Physics,
        player: &Player,
        dt: f32,
    ) {
        self.pushers.held.clear();
        self.pushers.player = None;
        self.spare_props(physics);
        let time = self.time + f64::from(dt);
        self.check_doorways(world, physics, player, time);
        let moves = self.mover_steps(world, dt);
        if moves.is_empty() {
            return;
        }
        let mut bodies = self.pushable_bodies(physics, player);
        let mut gone = Vec::new();
        for push in moves {
            // Another leaf of this door already met somebody.
            if self.pushers.held.contains_key(&push.entity) {
                continue;
            }
            let parts = self.solid_parts(push.entity);
            match self.push_bodies(physics, (&parts, &push), &gone, &mut bodies) {
                Some(by) => self.hold(world, push.entity, by),
                None => {
                    physics.strike_props(&parts, &push, dt);
                    gone.push((parts, push));
                }
            }
        }
    }

    /// The movers on their way, and the step each takes.
    fn mover_steps(&self, world: &World, dt: f32) -> Vec<Push> {
        let time = self.time + f64::from(dt);
        let step = |(id, s): (usize, &State)| {
            if s.killed || !s.tick_flags.mover() {
                return None;
            }
            let to = match world.entities[id].class() {
                "func_tracktrain" => return None,
                "func_rotating" => {
                    let mut next = self.trains.rotating.get(&id)?.clone();
                    let before = next.angles;
                    next.advance(time, dt);
                    let turns = next.angles != before && s.parent.is_none();
                    turns.then(|| (s.origin, crate::physics::angles(next.angles)))?
                }
                class if super::buttons::is_button(class) => {
                    pose_at(s, self.buttons.next_fraction(id, s.fraction, dt)?)
                }
                _ => pose_at(s, next_fraction(s, dt)?),
            };
            Some(Push {
                entity: id,
                time,
                from: (s.origin, s.rotation),
                to,
            })
        };
        self.states.iter().enumerate().filter_map(step).collect()
    }

    /// A mover and what is attached to it, as far as it is solid.
    fn solid_parts(&self, root: usize) -> Vec<usize> {
        let attached = |mut id: usize| {
            // `depth` ends a loop of parents.
            for _ in 0..16 {
                if id == root {
                    return true;
                }
                match self.states[id].parent.as_ref() {
                    Some(parent) => id = parent.entity,
                    None => return false,
                }
            }
            false
        };
        (0..self.states.len())
            .filter(|&id| self.states[id].collides() && attached(id))
            .collect()
    }

    /// The player and the NPCs, who are moved out of the way; who is attached to something
    /// goes with it.
    fn pushable_bodies(&self, physics: &Physics, player: &Player) -> Vec<ActorHull> {
        let walks = !self.player_noclip && !player.dead && !self.in_vehicle();
        let npcs = self.states.iter().enumerate().filter_map(|(id, s)| {
            let hull = physics.npc_hull_box(id)?;
            (s.collides() && s.parent.is_none()).then_some(ActorHull {
                entity: Some(id),
                feet: s.origin,
                hull,
            })
        });
        walks
            .then(|| player_hull(player))
            .into_iter()
            .chain(npcs)
            .collect()
    }

    /// PerformRotatingPush and PerformLinearPush: everybody in the way moves, or nobody does and
    /// the one without room is returned. `gone` are the movers that already went this tick: the
    /// physics world has them where they were.
    fn push_bodies(
        &mut self,
        physics: &mut Physics,
        (parts, push): (&[usize], &Push),
        gone: &[(Vec<usize>, Push)],
        bodies: &mut [ActorHull],
    ) -> Option<Blocker> {
        let (low, high) = physics.pusher_bounds(parts, push)?;
        let near = |body: &ActorHull| {
            let margin = Vec3::splat(2.);
            (body.feet + body.hull.mins - margin).cmple(high).all()
                && (body.feet + body.hull.maxs + margin).cmpge(low).all()
        };
        let mut moved = Vec::new();
        for index in 0..bodies.len() {
            let body = bodies[index];
            if !near(&body) {
                continue;
            }
            let others: Vec<_> = (bodies.iter())
                .filter(|other| other.entity != body.entity)
                .copied()
                .collect();
            match physics.shove(parts, push, &body, &others) {
                Shove::Untouched => {}
                Shove::Moved(feet, yaw)
                    if !(gone.iter()).any(|(parts, push)| {
                        physics.meets_after(parts, push, &ActorHull { feet, ..body })
                    }) =>
                {
                    moved.push((index, feet, yaw));
                }
                _ => return Some(body.entity.map_or(Blocker::Player, Blocker::Entity)),
            }
        }
        if let Some(prop) = physics.jammed_prop(parts, push) {
            return Some(Blocker::Entity(prop));
        }
        for (index, feet, yaw) in moved {
            self.move_body(&mut bodies[index], feet, yaw);
        }
        None
    }

    fn move_body(&mut self, body: &mut ActorHull, feet: Vec3, yaw: f32) {
        let moved = feet - body.feet;
        body.feet = feet;
        match body.entity {
            Some(npc) => {
                let state = &mut self.states[npc];
                state.origin = feet;
                state.rotation = Quat::from_rotation_z(yaw.to_radians()) * state.rotation;
            }
            None => {
                let push = self.pushers.player.get_or_insert_default();
                push.moved += moved;
                push.yaw += yaw;
            }
        }
    }

    /// Keeps a mover where it is this tick. All leaves of a door stop together
    /// (CBasePropDoor::MasterStartBlocked).
    fn hold(&mut self, world: &World, id: usize, by: Blocker) {
        let met = Met::Itself;
        self.pushers.held.insert(id, Held { by, met });
        if world.entities[id].class() == "prop_door_rotating" {
            for leaf in self.door_leaves(world, id) {
                let met = Met::ByLeaf;
                self.pushers.held.entry(leaf).or_insert(Held { by, met });
            }
        }
    }

    /// Whether a mover keeps its place this tick; runs what its class does about it.
    pub(super) fn held_back(&mut self, world: &World, id: usize) -> bool {
        let held = self.pushers.held.remove(&id);
        if held.is_some_and(|h| h.met == Met::Turned) {
            return true;
        }
        let before = self.pushers.blocked.get(&id).copied();
        if before.is_some() && before != held.map(|h| h.by) {
            self.pushers.blocked.remove(&id);
            self.end_blocked(world, id);
        }
        let Some(Held { by, met }) = held else {
            return false;
        };
        if before != Some(by) {
            self.pushers.blocked.insert(id, by);
            self.start_blocked(world, id, by);
        }
        if met == Met::Itself {
            self.blocked(world, id, by);
        }
        true
    }

    fn start_blocked(&mut self, world: &World, id: usize, by: Blocker) {
        let class = world.entities[id].class();
        if !is_brush_door(class) && class != "prop_door_rotating" {
            return;
        }
        let closing = self.states[id].target <= 0.;
        // CBasePropDoor::OnStartBlocked: a door that meets an NPC turns back; for the player it
        // waits.
        let npc = match by {
            Blocker::Entity(npc) if class == "prop_door_rotating" => Some(npc),
            _ => None,
        };
        if let Some(npc) = npc.filter(|npc| world.entities[*npc].class().starts_with("npc_")) {
            if closing {
                let from = self.states[npc].origin;
                self.open_leaf_away(world, id, Some(from));
            }
            let target = if closing { 1. } else { 0. };
            self.send_door(id, target, PLAYER);
        }
        let output = if closing {
            "OnBlockedClosing"
        } else {
            "OnBlockedOpening"
        };
        self.fire(id, output, by.activator());
    }

    fn end_blocked(&mut self, world: &World, id: usize) {
        let class = world.entities[id].class();
        let master = class == "prop_door_rotating" && self.door_master(world, id) == id;
        if is_brush_door(class) || master {
            let output = if self.states[id].target <= 0. {
                "OnUnblockedClosing"
            } else {
                "OnUnblockedOpening"
            };
            self.fire(id, output, PLAYER);
        }
    }

    /// Blocked, every tick that something is in the way.
    fn blocked(&mut self, world: &World, id: usize, by: Blocker) {
        let entity = &world.entities[id];
        let forced = number(entity, "forceclosed", 0.) != 0.;
        match entity.class() {
            // CFuncMoveLinear::Blocked: it tries on.
            "func_movelinear" => self.crush(id, by, number(entity, "BlockDamage", 0.)),
            // CFuncRotating::Blocked.
            "func_rotating" => self.crush(id, by, number(entity, "dmg", 0.)),
            // CBasePropDoor::Blocked: only a door that has to close does something.
            "prop_door_rotating" if forced => match by {
                Blocker::Entity(prop) if self.is_prop(world, prop) => {
                    if self.unbreakable(world, prop) {
                        self.spare(id, prop);
                    } else {
                        self.crush(id, by, 1000.);
                    }
                }
                _ => {}
            },
            class if is_brush_door(class) => self.brush_door_blocked(world, id, by, forced),
            _ => {}
        }
    }

    /// CBaseDoor::Blocked: hurts, then turns back, unless it has to close or never returns.
    fn brush_door_blocked(&mut self, world: &World, id: usize, by: Blocker, forced: bool) {
        let entity = &world.entities[id];
        let presses = forced || self.states[id].wait < 0.;
        let damage = number(entity, "dmg", 0.);
        match by {
            Blocker::Entity(prop)
                if presses
                    && damage != 0.
                    && self.is_prop(world, prop)
                    && self.unbreakable(world, prop) =>
            {
                self.spare(id, prop);
            }
            _ => self.crush(id, by, damage),
        }
        if forced {
            return;
        }
        let name = entity.get("targetname").filter(|name| !name.is_empty());
        for other in 0..self.states.len() {
            let same = other == id
                || name.is_some_and(|name| {
                    let e = &world.entities[other];
                    is_brush_door(e.class())
                        && (e.get("targetname")).is_some_and(|n| n.eq_ignore_ascii_case(name))
                });
            let s = &self.states[other];
            let shut = s.target <= 0. && s.fraction.abs() < 0.00001;
            if same && !s.killed && s.wait >= 0. && !shut {
                let target = if s.target <= 0. { 1. } else { 0. };
                self.send_door(other, target, PLAYER);
                if other != id {
                    let met = Met::Turned;
                    self.pushers.held.insert(other, Held { by, met });
                }
            }
        }
    }

    /// A DMG_CRUSH hit for who is in the way.
    fn crush(&mut self, id: usize, by: Blocker, amount: f32) {
        if amount == 0. {
            return;
        }
        let origin = self.states[id].origin;
        match by {
            Blocker::Player => {
                (self.player_damage).push(DamageInfo::new(amount, DMG_CRUSH, origin));
            }
            Blocker::Entity(target) => {
                let direction = (self.states.get(target))
                    .map_or(Vec3::ZERO, |s| (s.origin - origin).normalize_or_zero());
                self.entity_damage.push(Damage {
                    target: DamageTarget::Entity(target),
                    amount,
                    kind: DMG_CRUSH,
                    dissolve: false,
                    direction,
                    origin,
                    attacker: Attacker::Entity(id),
                });
            }
        }
    }

    fn is_prop(&self, world: &World, id: usize) -> bool {
        let class = world.entities.get(id).map(|e| e.class());
        class.is_none_or(|class| !class.starts_with("npc_"))
    }

    /// DAMAGE_NO or DAMAGE_EVENTS_ONLY.
    fn unbreakable(&self, world: &World, id: usize) -> bool {
        crate::breakables::damageable_health(world, self, id).is_none()
    }

    /// Lets a prop pass a door that has to close.
    fn spare(&mut self, door: usize, prop: usize) {
        self.pushers
            .spared
            .push((door, prop, self.time + SPARED_SECONDS));
        self.pushers.to_spare.push((door, prop));
    }

    /// Tells the physics world about the props that pass a door, and the ones that no longer do.
    fn spare_props(&mut self, physics: &mut Physics) {
        for (door, prop) in std::mem::take(&mut self.pushers.to_spare) {
            if physics.pair_passes(door, prop) {
                // The map's own logic_collision_pair: it lasts.
                self.pushers.spared.retain(|s| (s.0, s.1) != (door, prop));
            } else {
                physics.set_pair_passes(door, prop, true);
            }
        }
        let time = self.time;
        self.pushers.spared.retain(|&(door, prop, until)| {
            if until <= time {
                physics.set_pair_passes(door, prop, false);
            }
            until > time
        });
    }
}
