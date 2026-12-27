//! CBreakableSurface's rules (Source SDK `game/server/func_breakablesurf.cpp`) for one
//! window: Die, TraceAttack, OnTakeDamage, InputShatter, SurfaceTouch and BreakThink, with
//! the random draws taken from the caller.
use super::grid::{Grid, BREAK_SUPPORT, MAX_SUPPORT};
use super::Event;
use crate::player_damage::{DMG_BLAST, DMG_BULLET, DMG_CLUB, DMG_CRUSH, DMG_SLASH, DMG_SONIC};
use glam::Vec3;

/// CBreakable m_Material values a window can have (func_break.h Materials).
const MAT_GLASS: i32 = 0;
const MAT_WOOD: i32 = 1;
const MAT_METAL: i32 = 2;
const MAT_CINDER_BLOCK: i32 = 4;
const MAT_COMPUTER: i32 = 6;
const MAT_UNBREAKABLE_GLASS: i32 = 7;
const MAT_ROCKS: i32 = 8;
/// The most support passes one break runs (a 16 x 16 window settles in far fewer).
const MAX_PASSES: usize = 64;

/// One func_breakable_surf.
#[derive(Clone, Debug)]
pub struct Window {
    /// lowerleft, lowerright, upperleft, upperright.
    pub corners: [Vec3; 4],
    /// m_nFragility.
    pub fragility: f32,
    /// CBreakable m_Material (`material` keyvalue).
    pub material: i32,
    /// m_nSurfaceType SHATTERSURFACE_TILE (1); glass otherwise. Tile only skips the glass rules.
    pub tile: bool,
    /// The brush model's world bounds: what touches it once it is a trigger.
    pub bounds: (Vec3, Vec3),
    /// The first-break sound (PhysBreakSound: the face's surfaceprop break sound).
    pub break_sound: Option<String>,
    /// Built by the first break (m_bIsBroken).
    pub grid: Option<Grid>,
    /// A pane broke since the last support pass (BreakPane's SetThink).
    think: bool,
}

/// What a rule needs from the caller: the entity, its event list and a uniform [0, 1) source.
pub struct Ctx<'a> {
    pub id: usize,
    /// The damage's attacker (None: no breaker), for OnBreak.
    pub activator: Option<usize>,
    pub events: &'a mut Vec<Event>,
    pub random: &'a mut dyn FnMut() -> f32,
}

impl Ctx<'_> {
    /// random->RandomInt(0, 1) != 0.
    fn coin(&mut self) -> bool {
        (self.random)() >= 0.5
    }
}

impl Window {
    pub fn new(corners: [Vec3; 4], fragility: f32, material: i32, bounds: (Vec3, Vec3)) -> Self {
        Self {
            corners,
            fragility,
            material,
            tile: false,
            bounds,
            break_sound: None,
            grid: None,
            think: false,
        }
    }
    pub fn cracked(&self) -> bool {
        self.grid.is_some()
    }
    pub fn center(&self) -> Vec3 {
        (self.bounds.0 + self.bounds.1) / 2.
    }
    /// The grid Die would build.
    pub fn frame(&self) -> Grid {
        let [ll, lr, ul, ur] = self.corners;
        Grid::new(ll, lr, ul, ur)
    }
    /// CBreakable::DamageSound's sound for the material (pitch and volume draws not modeled).
    pub(super) fn damage_sound(&self) -> Option<&'static str> {
        match self.material {
            MAT_GLASS | MAT_UNBREAKABLE_GLASS => Some("Breakable.MatGlass"),
            MAT_WOOD => Some("Breakable.MatWood"),
            MAT_METAL => Some("Breakable.MatMetal"),
            MAT_ROCKS | MAT_CINDER_BLOCK => Some("Breakable.MatConcrete"),
            MAT_COMPUTER => Some("Breakable.Computer"),
            _ => None,
        }
    }
    /// Die: build the grid, play the break sound, fire OnBreak (the breaker, else itself as
    /// activator) and stop being solid. `activator` None is a NULL breaker.
    pub fn die(&mut self, ctx: &mut Ctx, activator: Option<usize>) {
        if self.cracked() {
            return;
        }
        self.grid = Some(self.frame());
        ctx.events.push(Event::Cracked(ctx.id));
        // PhysBreakSound at GetAbsOrigin; brush windows have no origin, so the sound is placed
        // at the window instead of the map origin.
        ctx.events.push(Event::BreakSound(ctx.id, self.center()));
        let activator = activator.unwrap_or(ctx.id);
        ctx.events.push(Event::Output(ctx.id, "OnBreak", activator));
    }
    /// ShatterPane: false outside the grid or when already broken.
    fn shatter_pane(&mut self, ctx: &mut Ctx, (w, h): (i32, i32), force: Vec3) -> bool {
        let Some(grid) = self.grid.as_mut() else {
            return false;
        };
        if grid.is_broken(w, h) {
            return false;
        }
        grid.break_pane(w, h);
        self.think = true;
        let position = grid.pane_origin(w, h);
        let pane = (w as usize, h as usize);
        ctx.events.push(Event::Shatter {
            id: ctx.id,
            pane,
            position,
            force,
        });
        if let Some(name) = self.damage_sound() {
            ctx.events.push(Event::PaneSound(name, self.center()));
        }
        true
    }
    /// DropPane: a whole pane falls as a `window_pane` piece (its shards and sound too).
    fn drop_pane(&mut self, ctx: &mut Ctx, (w, h): (i32, i32)) {
        let Some(grid) = self.grid.as_mut() else {
            return;
        };
        if grid.is_broken(w, h) {
            return;
        }
        grid.break_pane(w, h);
        self.think = true;
        let position = grid.pane_origin(w, h);
        let pane = (w as usize, h as usize);
        ctx.events.push(Event::Drop {
            id: ctx.id,
            pane,
            position,
        });
        if let Some(name) = self.damage_sound() {
            ctx.events.push(Event::PaneSound(name, self.center()));
        }
    }
    /// TraceAttack: any hit breaks the window; a bullet or club shatters the pane at `point`,
    /// the neighbour across a near side (within 0.2 of it) and half the time the pane above
    /// (and half of those times the next); blast or sonic damage clears every pane.
    pub fn trace_attack(&mut self, ctx: &mut Ctx, kind: u32, (point, dir): (Vec3, Vec3)) {
        self.die(ctx, ctx.activator);
        if kind & (DMG_BULLET | DMG_CLUB) != 0 {
            self.shot(ctx, point, dir);
        } else if kind & (DMG_SONIC | DMG_BLAST) != 0 && !self.tile {
            self.blast(ctx, dir);
        }
        self.settle(ctx);
    }
    fn shot(&mut self, ctx: &mut Ctx, point: Vec3, dir: Vec3) {
        let Some(grid) = self.grid.as_ref() else {
            return;
        };
        let (fw, fh) = grid.pane_pos(point);
        let (w, h) = (fw as i32, fh as i32);
        let (wide, high) = (grid.wide as i32, grid.high as i32);
        self.shatter_pane(ctx, (w, h), dir * 500.);
        if self.tile {
            return;
        }
        let (w_rem, h_rem) = (fw - w as f32, fh - h as f32);
        if w_rem > 0.8 && w != wide - 1 {
            self.shatter_pane(ctx, (w + 1, h), dir * 500.);
        } else if w_rem < 0.2 && w != 0 {
            self.shatter_pane(ctx, (w - 1, h), dir * 500.);
        }
        if h_rem > 0.8 && h != high - 1 {
            self.shatter_pane(ctx, (w, h + 1), dir * 500.);
        } else if h_rem < 0.2 && h != 0 {
            self.shatter_pane(ctx, (w, h - 1), dir * 500.);
        }
        // Occasionally the pane above, and occasionally the one above that.
        if !ctx.coin() {
            self.shatter_pane(ctx, (w, h + 1), dir * 1000.);
            if !ctx.coin() {
                self.shatter_pane(ctx, (w, h + 2), dir * 1000.);
            }
        }
    }
    /// The glass branch of TraceAttack's DMG_SONIC | DMG_BLAST: shards blown 3000 u/s along
    /// the normal away from the blast, then BreakAllPanes (no pane sounds).
    fn blast(&mut self, ctx: &mut Ctx, dir: Vec3) {
        let Some(grid) = self.grid.as_mut() else {
            return;
        };
        if grid.broken_count() >= grid.panes() {
            return;
        }
        let sign = if grid.normal.dot(dir) > 0. { 1. } else { -1. };
        let force = grid.normal * (3000. * sign);
        for h in 0..grid.high as i32 {
            for w in 0..grid.wide as i32 {
                if !grid.is_broken(w, h) {
                    ctx.events.push(Event::Shatter {
                        id: ctx.id,
                        pane: (w as usize, h as usize),
                        position: grid.pane_origin(w, h),
                        force,
                    });
                }
                grid.break_pane(w, h);
            }
        }
    }
    /// OnTakeDamage: crush breaks a whole window (physics), blast and slash (manhacks) break
    /// a glass one; nothing else is taken here (TraceAttack does the panes).
    pub fn take_damage(&mut self, ctx: &mut Ctx, kind: u32) {
        let crack = !self.cracked() && kind == DMG_CRUSH
            || !self.tile && kind & (DMG_BLAST | DMG_SLASH) != 0;
        if crack {
            self.die(ctx, ctx.activator);
        }
    }
    /// InputShatter: `x y` in 0..1 of the surface and a radius in units; the pane test uses
    /// the pane width for both axes, as retail does.
    pub fn shatter_input(&mut self, ctx: &mut Ctx, value: Vec3) {
        self.die(ctx, None);
        let Some(grid) = self.grid.as_ref() else {
            return;
        };
        let (pw, ph) = (grid.panel_width, grid.panel_height);
        let (cx, cy) = (value.x * grid.wide as f32, value.y * grid.high as f32);
        let r = value.z;
        let min_x = ((cx - r / pw) as i32).max(0);
        let max_x = (((cx + r / pw) as i32) + 1).min(grid.wide as i32);
        let min_y = ((cy - r / ph) as i32).max(0);
        let max_y = (((cy + r / ph) as i32) + 1).min(grid.high as i32);
        let center = glam::Vec2::new(cx * pw, cy * ph);
        let force = grid.normal * 500.;
        for w in min_x..max_x {
            for h in min_y..max_y {
                let point = glam::Vec2::new((w as f32 + 0.5) * pw, (h as f32 + 0.5) * pw);
                if point.distance_squared(center) <= r * r {
                    self.shatter_pane(ctx, (w, h), force);
                }
            }
        }
        self.settle(ctx);
    }
    /// Whether a box touches the cracked window (a trigger): inside its brush bounds and
    /// across its plane within 2 units of the brush's thickness, as a tilted window's bounds
    /// are far larger than its glass.
    pub fn touched_by(&self, (min, max): (Vec3, Vec3)) -> bool {
        let Some(grid) = self.grid.as_ref() else {
            return false;
        };
        let (b0, b1) = self.bounds;
        if !(min.cmple(b1).all() && b0.cmple(max).all()) {
            return false;
        }
        let (center, half) = ((min + max) / 2., (max - min) / 2.);
        grid.normal.dot(center - grid.corner).abs() <= half.dot(grid.normal.abs()) + 2.
    }
    /// SurfaceTouch (glass): the panes under the toucher's box projected on the plane, half
    /// the time also the one before and the one after each row (the SDK's `max + 1`).
    pub fn touch(&mut self, ctx: &mut Ctx, (min, max): (Vec3, Vec3), velocity: Vec3) {
        let Some(grid) = self.grid.as_ref() else {
            return;
        };
        // The SDK first moves each corner along the normal, which PanePos ignores.
        let (a, b) = (grid.pane_pos(max), grid.pane_pos(min));
        let min_w = a.0.min(b.0).max(0.).floor() as i32;
        let max_w = a.0.max(b.0).min(grid.wide as f32).ceil() as i32;
        let min_h = a.1.min(b.1).max(0.).floor() as i32;
        let max_h = a.1.max(b.1).min(grid.high as f32).ceil() as i32;
        let force = velocity * 5.;
        // Tile only breaks under a fast toucher.
        if self.tile && velocity.length() < 500. {
            return;
        }
        for h in min_h..max_h {
            if ctx.coin() {
                self.shatter_pane(ctx, (min_w - 1, h), force);
            }
            for w in min_w..max_w {
                self.shatter_pane(ctx, (w, h), force);
            }
            if ctx.coin() {
                self.shatter_pane(ctx, (max_w + 1, h), force);
            }
        }
        self.settle(ctx);
    }
    /// BreakThink, repeated in the same tick until a pass breaks nothing: support from the
    /// previous values for every whole pane, then each takes its share of WINDOW_MAX_SUPPORT
    /// and goes below WINDOW_BREAK_SUPPORT x fragility / 100, half dropped, half shattered.
    pub fn settle(&mut self, ctx: &mut Ctx) {
        let limit = BREAK_SUPPORT * (self.fragility / 100.);
        // BreakPane schedules the think; tile has none.
        for _ in 0..MAX_PASSES {
            if !std::mem::take(&mut self.think) || self.tile {
                return;
            }
            let Some(grid) = self.grid.as_ref() else {
                return;
            };
            let (wide, high) = (grid.wide as i32, grid.high as i32);
            let snapshot: Vec<(i32, i32, f32)> = (0..wide)
                .flat_map(|w| (0..high).map(move |h| (w, h)))
                .filter(|&(w, h)| !grid.is_broken(w, h))
                .map(|(w, h)| (w, h, grid.recalc_support(w, h)))
                .collect();
            for (w, h, support) in snapshot {
                let Some(grid) = self.grid.as_mut().filter(|g| !g.is_broken(w, h)) else {
                    continue;
                };
                let share = support / MAX_SUPPORT;
                grid.set_support(w, h, share);
                if share < limit {
                    if ctx.coin() {
                        self.drop_pane(ctx, (w, h));
                    } else {
                        self.shatter_pane(ctx, (w, h), Vec3::ZERO);
                    }
                }
            }
        }
        self.think = false;
    }
    /// CBreakable::IsBreakable: unbreakable glass never takes the Break input.
    pub fn breakable(&self) -> bool {
        self.material != MAT_UNBREAKABLE_GLASS
    }
    /// CBreakable::Die's sound for the Break input.
    pub fn break_input_sound(&self) -> Option<&'static str> {
        match self.material {
            MAT_GLASS => Some("Breakable.Glass"),
            MAT_WOOD => Some("Breakable.Crate"),
            MAT_COMPUTER => Some("Breakable.Computer"),
            MAT_METAL => Some("Breakable.Metal"),
            MAT_ROCKS | MAT_CINDER_BLOCK => Some("Breakable.Concrete"),
            _ => None,
        }
    }
}
