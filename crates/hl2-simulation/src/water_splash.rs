//! Water splashes: `env_splash` (Source SDK `game/server/effects.cpp` CEnvSplash) and the
//! client's `watersplash` effect (`game/client/fx_water.cpp` FX_GunshotSplash), which the
//! host draws through [`particles::SplashParticles`].
//!
//! The Splash input finds its point (with SF_ENVSPLASH_FINDWATERSURFACE, the first water or
//! solid brush below the entity, or nothing when the entity is itself in water), shrinks with
//! the water's depth under SF_ENVSPLASH_DIMINISH (none past 90% of 120 units) and dispatches
//! the effect, whose `Physics.WaterSplash` sound plays at the point.
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

pub mod fluid;
pub mod particles;

/// The sound FX_GunshotSplash plays.
pub const SOUND: &str = "Physics.WaterSplash";
/// The drop and gout material, and the ripple's.
pub const SPLASH_MATERIAL: &str = "effects/splash2";
pub const RIPPLE_MATERIAL: &str = "effects/splashwake1";
pub const MATERIALS: [&str; 2] = [SPLASH_MATERIAL, RIPPLE_MATERIAL];
/// FX_GunshotSlimeSplash's particle system (particles/water_impact.pcf) for a scale.
pub fn slime_system(scale: f32) -> &'static str {
    if scale < 2. {
        "slime_splash_01"
    } else if scale < 4. {
        "slime_splash_02"
    } else {
        "slime_splash_03"
    }
}
/// SF_ENVSPLASH_FINDWATERSURFACE, SF_ENVSPLASH_DIMINISH.
const FIND_WATER_SURFACE: u32 = 1;
const DIMINISH: u32 = 2;
/// SPLASH_MAX_DEPTH.
const MAX_DEPTH: f32 = 120.;
/// How far the input's traces reach down.
const TRACE_DOWN: f32 = 4096.;
/// HandleShotImpactingWater's `gunshotsplash` scale range: every HL2 ammo type keeps the
/// AmmoDef default splash sizes (Source SDK `game/shared/ammodef.h`).
const SHOT_SCALE: (f32, f32) = (4., 8.);
/// How far back along a shot its water surface is searched.
const SHOT_REACH: f32 = 8192.;
/// How long a dispatched splash stays listed for the host (it draws each once).
const KEEP: f64 = 1.;

/// One dispatched `watersplash` effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    pub serial: u64,
    pub time: f64,
    pub position: Vec3,
    pub scale: f32,
    /// FX_WATER_IN_SLIME: the surface found was slime.
    pub slime: bool,
    /// FX_WaterRipple's water surface under the splash (MASK_WATER from 8 above to 64 below).
    pub ripple: Option<Vec3>,
    /// The `waterripple` effect: the ripple alone, without drops, sound or slime.
    pub ripple_only: bool,
}

/// What resolving a splash needs of the world.
pub trait SplashWorld {
    /// UTIL_PointContents(point) & MASK_WATER.
    fn in_water(&self, point: Vec3) -> bool;
    /// The first water surface (and whether it is slime) on the segment `from..to`.
    fn water_hit(&self, from: Vec3, to: Vec3) -> Option<(Vec3, bool)>;
    /// The first MASK_SOLID_BRUSHONLY hit on the segment `from..to`.
    fn brush_hit(&self, from: Vec3, to: Vec3) -> Option<Vec3>;
}

#[derive(Clone, Copy, Debug)]
struct Settings {
    scale: f32,
    flags: u32,
}

#[derive(Clone, Debug, Default)]
pub struct EnvSplashes {
    settings: BTreeMap<usize, Settings>,
    /// Splash inputs waiting for this tick's traces.
    pending: Vec<usize>,
    serial: u64,
    /// The shot and fluid splashes' random draws.
    rng: u32,
    pub splashes: Vec<Splash>,
    /// Physics objects touching water and their splash guard.
    pub fluid: fluid::FluidTouches,
}

impl EnvSplashes {
    pub fn spawn(&mut self, world: &World) {
        self.settings.clear();
        self.pending.clear();
        self.splashes.clear();
        self.serial = 0;
        self.fluid = fluid::FluidTouches::default();
        for (id, e) in world.entities.iter().enumerate() {
            if e.class() != "env_splash" {
                continue;
            }
            let number = |key: &str| e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
            let settings = Settings {
                scale: number("scale").unwrap_or(0.),
                flags: number("spawnflags").unwrap_or(0.) as u32,
            };
            self.settings.insert(id, settings);
        }
    }

    /// Whether the map has env_splash entities.
    pub fn any(&self) -> bool {
        !self.settings.is_empty()
    }

    /// The Splash input; resolved by [`EnvSplashes::resolve`] with the world.
    pub fn input(&mut self, id: usize, input: &str) -> bool {
        if input != "splash" || !self.settings.contains_key(&id) {
            return false;
        }
        self.pending.push(id);
        true
    }

    /// CEnvSplash::InputSplash for each pending input, at the entity's `origin`; returns the
    /// splashes dispatched now.
    pub fn resolve(
        &mut self,
        time: f64,
        origin: &dyn Fn(usize) -> Option<Vec3>,
        world: &dyn SplashWorld,
    ) -> Vec<Splash> {
        self.splashes.retain(|s| time - s.time < KEEP);
        let mut dispatched = Vec::new();
        for id in std::mem::take(&mut self.pending) {
            let (Some(settings), Some(at)) = (self.settings.get(&id).copied(), origin(id)) else {
                continue;
            };
            let Some((position, scale, slime)) = splash_point(settings, at, world) else {
                continue;
            };
            let ripple = world
                .water_hit(position + Vec3::Z * 8., position - Vec3::Z * 64.)
                .map(|(surface, _)| surface);
            dispatched.push(self.add(Splash {
                serial: 0,
                time,
                position,
                scale,
                slime,
                ripple,
                ripple_only: false,
            }));
        }
        dispatched
    }
    /// Lists `splash` under the next serial.
    fn add(&mut self, splash: Splash) -> Splash {
        self.serial += 1;
        let splash = Splash {
            serial: self.serial,
            ..splash
        };
        self.splashes.push(splash);
        splash
    }
    /// RandomFloat(lo, hi) (xorshift; replays stay deterministic).
    fn random(&mut self, lo: f32, hi: f32) -> f32 {
        let mut x = self.rng.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        let f = (x >> 8) as f32 / (1u32 << 24) as f32;
        lo + (hi - lo) * f
    }
}

/// The effect's point, scale and slime flag; None when the input makes no splash.
fn splash_point(
    settings: Settings,
    at: Vec3,
    world: &dyn SplashWorld,
) -> Option<(Vec3, f32, bool)> {
    let (mut position, mut slime) = (at, false);
    if settings.flags & FIND_WATER_SURFACE != 0 {
        if world.in_water(at) {
            return None;
        }
        let down = at - Vec3::Z * TRACE_DOWN;
        let water = world.water_hit(at, down);
        let brush = world.brush_hit(at, down);
        let nearer = |p: Vec3| (at.z - p.z).abs();
        (position, slime) = match (water, brush) {
            (Some(w), Some(b)) if nearer(b) < nearer(w.0) => (b, false),
            (Some(w), _) => w,
            (None, Some(b)) => (b, false),
            (None, None) => (down, false),
        };
    }
    let mut scale = settings.scale;
    if settings.flags & DIMINISH != 0 {
        let floor = world
            .brush_hit(position, position - Vec3::Z * TRACE_DOWN)
            .unwrap_or(position - Vec3::Z * TRACE_DOWN);
        let factor = 1. - (position.z - floor.z).abs() / MAX_DEPTH;
        if factor < 0.1 {
            return None;
        }
        scale *= factor;
    }
    Some((position, scale, slime))
}

impl crate::entities::Scene {
    /// Resolves this tick's Splash inputs and plays their sound; `brush_hit` is the world's
    /// MASK_SOLID_BRUSHONLY trace.
    pub fn resolve_splashes(&mut self, brush_hit: &dyn Fn(Vec3, Vec3) -> Option<Vec3>) {
        if self.env_splashes.pending.is_empty() {
            self.env_splashes
                .splashes
                .retain(|s| self.time - s.time < KEEP);
            return;
        }
        let states = &self.states;
        let origin = |id: usize| states.get(id).filter(|s| !s.killed).map(|s| s.origin);
        let world = Water {
            water: &self.trains.water,
            brush_hit,
        };
        let dispatched = self.env_splashes.resolve(self.time, &origin, &world);
        for splash in dispatched {
            self.sounds.push(crate::sounds::SoundRequest {
                origin: Some(splash.position),
                ..SOUND.into()
            });
        }
    }
}

impl crate::entities::Scene {
    /// CBaseEntity::HandleShotImpactingWater: a bullet whose trace ended in water or slime
    /// splashes (`gunshotsplash`) where it crossed the surface, unless it started under
    /// water. `end` is where the shot stopped and `direction` its travel.
    pub fn shot_splash(&mut self, end: Vec3, direction: Vec3) {
        let world = Water {
            water: &self.trains.water,
            brush_hit: &|_, _| None,
        };
        let Some((surface, slime)) = shot_surface(&world, end, direction) else {
            return;
        };
        let scale = self.env_splashes.random(SHOT_SCALE.0, SHOT_SCALE.1);
        self.weapon_splash(surface, slime, scale);
    }

    /// CBaseHLBludgeonWeapon::ImpactWater tests the actual swing segment.
    /// Crossing into liquid consumes the impact even if no plane was resolved.
    pub(crate) fn crowbar_splash(&mut self, start: Vec3, end: Vec3) -> bool {
        if self.trains.water.brushes().is_empty() {
            return false;
        }
        let world = Water {
            water: &self.trains.water,
            brush_hit: &|_, _| None,
        };
        if world.in_water(start) || !world.in_water(end) {
            return false;
        }
        if let Some((surface, slime)) = world.water_hit(start, end) {
            self.weapon_splash(surface, slime, 8.);
        }
        true
    }

    fn weapon_splash(&mut self, surface: Vec3, slime: bool, scale: f32) {
        self.env_splashes.add(Splash {
            serial: 0,
            time: self.time,
            position: surface,
            scale,
            slime,
            ripple: Some(surface),
            ripple_only: false,
        });
        self.sounds.push(crate::sounds::SoundRequest {
            origin: Some(surface),
            ..SOUND.into()
        });
    }

    /// CHL2_Player::Splash: transitions between dry and wet states dispatch a
    /// `waterripple` below 300 u/s and a full `watersplash` (with sound / slime) at or
    /// above 300 u/s at the crossed water surface.
    pub fn player_splash(&mut self, feet: Vec3, speed: f32) {
        if self.trains.water.brushes().is_empty() {
            return;
        }
        let world = Water {
            water: &self.trains.water,
            brush_hit: &|_, _| None,
        };
        let Some((surface, slime)) = world.water_hit(feet + Vec3::Z * 72., feet - Vec3::Z * 64.)
        else {
            return;
        };
        let ripple_only = speed < 300.;
        let scale = if ripple_only {
            self.env_splashes.random(10., 12.)
        } else {
            self.env_splashes.random(6., 8.)
        };
        self.env_splashes.add(Splash {
            serial: 0,
            time: self.time,
            position: surface,
            scale,
            slime: slime && !ripple_only,
            ripple: Some(surface),
            ripple_only,
        });
        if !ripple_only {
            self.sounds.push(crate::sounds::SoundRequest {
                origin: Some(surface),
                ..SOUND.into()
            });
        }
    }
}

/// Where a shot that stopped at `end` entered water or slime (and whether slime): None
/// when it stopped dry or started under water.
fn shot_surface(world: &dyn SplashWorld, end: Vec3, direction: Vec3) -> Option<(Vec3, bool)> {
    if !world.in_water(end) {
        return None;
    }
    let back = end - direction.normalize_or_zero() * SHOT_REACH;
    if world.in_water(back) {
        return None;
    }
    world.water_hit(back, end)
}

/// The map's water brushes and solid brush trace.
struct Water<'a> {
    water: &'a modkit_core::BrushSet,
    brush_hit: &'a dyn Fn(Vec3, Vec3) -> Option<Vec3>,
}

/// CONTENTS_SLIME and CONTENTS_WATER.
pub(crate) const CONTENTS_SLIME: u32 = 0x10;
pub(crate) const CONTENTS_WATER: u32 = 0x20;

impl Water<'_> {
    /// Whether the box `mins..maxs` around `center` overlaps water or slime.
    fn in_box(&self, center: Vec3, mins: Vec3, maxs: Vec3) -> bool {
        let liquid = modkit_core::CONTENTS_LIQUID;
        self.water
            .trace(center, center, mins, maxs, liquid)
            .start_solid
    }
}

impl SplashWorld for Water<'_> {
    fn in_water(&self, point: Vec3) -> bool {
        self.in_box(point, Vec3::ZERO, Vec3::ZERO)
    }
    fn water_hit(&self, from: Vec3, to: Vec3) -> Option<(Vec3, bool)> {
        let hit = |mask| {
            let trace = self.water.trace(from, to, Vec3::ZERO, Vec3::ZERO, mask);
            (trace.fraction < 1. && !trace.start_solid).then_some(trace.fraction)
        };
        let (water, slime) = (hit(CONTENTS_WATER), hit(CONTENTS_SLIME));
        let (fraction, is_slime) = match (water, slime) {
            (Some(w), Some(s)) if s < w => (s, true),
            (Some(w), _) => (w, false),
            (None, Some(s)) => (s, true),
            (None, None) => return None,
        };
        Some((from.lerp(to, fraction), is_slime))
    }
    fn brush_hit(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        (self.brush_hit)(from, to)
    }
}

#[cfg(test)]
mod tests;
