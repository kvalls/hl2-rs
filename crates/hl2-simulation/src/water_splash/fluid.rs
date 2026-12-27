//! Physics objects entering and leaving water: Source SDK `game/server/physics.cpp`
//! CCollisionEvent::FluidStartTouch / FluidEndTouch and `game/server/physics_fx.cpp`
//! PhysicsSplash.
//!
//! An object splashes where it crosses the surface, sized by the fluid pressure on its
//! cross-section (speed squared times area times mass); a weak hit only ripples and a very
//! weak one does nothing. An object's first touch is remembered for FLUID_TIME_MAX and any
//! touch within FLUID_GUARD of it stays silent. An object's state when first seen awake
//! is only recorded, so objects that start in water make no splash. Ragdoll parts never splash (PhysicsSplash
//! returns for FVPHYSICS_PART_OF_RAGDOLL; their guard is kept per ragdoll, as retail keeps
//! it per entity). Touching is the body's world bounds overlapping a water brush (the
//! body's own box placed at its pose). An entry that passes the guard also gets
//! FluidStartTouch's damping, and the bodies touching water feed the next step's
//! buoyancy (`physics::fluid`).
use super::{Splash, SplashWorld, Water, SOUND};
use crate::physics::fluid::{BodyShape, Immersed};
use crate::physics::{Physics, SCALE};
use glam::{Mat3, Vec3};
use rapier3d::parry::bounding_volume::Aabb;
use rapier3d::prelude::{RigidBody, RigidBodyHandle};
use std::collections::HashMap;
use std::sync::Arc;

/// FLUID_TIME_MAX: how long an object's first fluid touch is remembered.
const FLUID_TIME_MAX: f64 = 2.;
/// FluidStartTouch / FluidEndTouch: a touch this soon after the remembered one is silent.
const FLUID_GUARD: f64 = 0.5;
/// How far above and below its bounds an object's water surface is searched.
const SURFACE_REACH: f32 = 64.;

/// The touch state of physics objects with water.
#[derive(Clone, Debug, Default)]
pub struct FluidTouches {
    /// Every awake object seen so far.
    bodies: HashMap<RigidBodyHandle, Tracked>,
    /// m_fluidEvents: each object's first remembered touch time.
    events: HashMap<FluidKey, f64>,
    /// The bodies touching water after the last step, for the next step's buoyancy.
    pub immersed: Vec<Immersed>,
    /// Entries this step that FluidStartTouch damps.
    entering: Vec<RigidBodyHandle>,
    /// `watersplash` and `waterripple` effects dispatched, for reports.
    pub splashes: usize,
    pub ripples: usize,
}

/// What is known of one awake object.
#[derive(Clone, Debug, Default)]
struct Tracked {
    /// Whether it touches water; the first sight only records it, so objects that start
    /// in water (spawned there, or woken there) do not splash.
    inside: Option<bool>,
    /// Where its bounds were centred when last traced against the water: an awake body
    /// that has not moved a unit since keeps its answer.
    tested: Option<Vec3>,
    /// The water surface height (and whether slime) under it while in water, traced when
    /// it enters: a water volume's surface is flat.
    surface: Option<(f32, bool)>,
    /// Its shape, worked out once.
    shape: Option<Option<Arc<BodyShape>>>,
}

/// What the guard remembers a touch by: the entity, so one key for a whole ragdoll.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FluidKey {
    Body(RigidBodyHandle),
    Ragdoll(u64),
}

impl FluidTouches {
    /// DeltaTimeSinceLastFluid: the time since the remembered touch, remembering this one
    /// (and answering FLUID_TIME_MAX) when there is none. The time is never refreshed.
    fn delta(&mut self, key: FluidKey, time: f64) -> f64 {
        match self.events.get(&key) {
            Some(first) => time - first,
            None => {
                self.events.insert(key, time);
                FLUID_TIME_MAX
            }
        }
    }
    /// UpdateFluidEvents: forgets touches older than FLUID_TIME_MAX.
    fn update(&mut self, time: f64) {
        self.events
            .retain(|_, first| time - *first <= FLUID_TIME_MAX);
    }
    /// Records whether `body` touches water now; Some(entering) when that changed and the
    /// change splashes.
    fn touch(
        &mut self,
        body: RigidBodyHandle,
        key: FluidKey,
        inside: bool,
        time: f64,
    ) -> Option<bool> {
        let was = self
            .bodies
            .entry(body)
            .or_default()
            .inside
            .replace(inside)?;
        if was == inside {
            return None;
        }
        // Start: silent under the guard; end: splashes past it (the same test).
        (self.delta(key, time) >= FLUID_GUARD).then_some(inside)
    }
}

/// What PhysicsSplash reads of an object, in game units.
#[derive(Clone, Copy, Debug)]
pub struct FluidBody {
    pub min: Vec3,
    pub max: Vec3,
    pub velocity: Vec3,
    pub mass: f32,
    /// Horizontal axes of the object's best-fitting box and its half extents along them.
    pub axes: [Vec3; 2],
    pub extents: [f32; 2],
}

impl FluidBody {
    /// The body's world bounds, velocity, mass and the box BestAxisMatchingNormal picks:
    /// the local axis nearest the surface normal is dropped, the next one projected
    /// onto the surface becomes the tangent.
    pub fn of(body: &RigidBody, local: &Aabb) -> Self {
        let world = local.transform_by(body.position());
        let rotation = Mat3::from_quat(*body.rotation());
        let best = (0..3)
            .max_by(|a, b| {
                let up = |i: usize| rotation.col(i).z.abs();
                up(*a).total_cmp(&up(*b))
            })
            .unwrap_or(2);
        let next = (best + 1) % 3;
        let binormal = Vec3::Z.cross(rotation.col(next)).normalize_or(Vec3::Y);
        let tangent = binormal.cross(Vec3::Z).normalize_or(Vec3::X);
        let half = local.half_extents() / SCALE;
        Self {
            min: world.mins / SCALE,
            max: world.maxs / SCALE,
            velocity: body.linvel() / SCALE,
            mass: body.mass(),
            axes: [tangent, binormal],
            extents: [half[next], half[(next + 1) % 3]],
        }
    }
}

/// One dispatched effect: where, its scale and whether it only ripples.
type Effect = (Vec3, f32, bool);

/// PhysicsSplash's speed: fluid pressure on the cross-section, 0..50.
pub fn splash_speed(body: &FluidBody) -> f32 {
    let raw = -body.velocity.z;
    let [a, b] = body.extents;
    (raw * raw * a * b / 2_500_000. * body.mass * 0.01).clamp(0., 50.)
}

impl super::EnvSplashes {
    /// PhysicsSplash at `surface` (the bounds' horizontal center on the water); the
    /// effects it dispatches.
    fn physics_splash(&mut self, body: &FluidBody, surface: Vec3) -> Vec<Effect> {
        let speed = splash_speed(body);
        if speed <= 0.1 {
            return Vec::new();
        }
        let ripple_only = speed <= 0.35;
        let size = 8. + (speed - 0.35) * (18. - 8.) / (50. - 0.35);
        let mut effects = vec![(surface, size + self.random(0., 2.), ripple_only)];
        let [a, b] = body.extents;
        if a * b > 500. {
            let [t, n] = [body.axes[0] * a, body.axes[1] * b];
            let corners = [
                surface - t - n,
                surface + t - n,
                surface + t + n,
                surface - t + n,
            ];
            let count = (self.random(1., 5.) as usize).clamp(1, 4);
            for corner in &corners[..count] {
                let jitter = Vec3::new(self.random(-4., 4.), self.random(-4., 4.), 0.);
                effects.push((*corner + jitter, size + self.random(-3., 1.), ripple_only));
            }
        }
        effects
    }
}

impl crate::entities::Scene {
    /// FluidStartTouch and FluidEndTouch for this step's awake physics objects, after the
    /// rigid step, and the bodies in water for the next step's buoyancy. Nothing runs on
    /// maps without water.
    pub fn fluid_splashes(&mut self, physics: &mut Physics) {
        let touches = &mut self.env_splashes.fluid;
        touches.immersed.clear();
        if self.trains.water.brushes().is_empty() && !physics.has_moving_water() {
            return;
        }
        let time = self.time;
        touches.update(time);
        touches.bodies.retain(|h, _| physics.bodies.contains(*h));
        for (handle, body) in physics.bodies.iter() {
            if !body.is_dynamic() || body.is_sleeping() || body.gravity_scale() <= 0. {
                continue;
            }
            let ragdoll = physics.world_sides.ragdoll_bodies.get(&handle).map(|r| r.0);
            self.fluid_touch(handle, body, physics, physics.body_density(handle), ragdoll);
        }
        for handle in std::mem::take(&mut self.env_splashes.fluid.entering) {
            physics.fluid_entry_damping(handle, modkit_core::movement::TICK);
        }
    }

    /// One body's touch test: records it in water, and splashes on a guarded change.
    fn fluid_touch(
        &mut self,
        handle: RigidBodyHandle,
        body: &RigidBody,
        physics: &Physics,
        density: Option<f32>,
        ragdoll: Option<u64>,
    ) {
        let touches = &mut self.env_splashes.fluid;
        let tracked = touches.bodies.entry(handle).or_default();
        let Some(shape) = tracked
            .shape
            .get_or_insert_with(|| BodyShape::of(body, &physics.colliders, density).map(Arc::new))
            .clone()
        else {
            return;
        };
        let fluid = FluidBody::of(body, &shape.local);
        let water = Water {
            water: &self.trains.water,
            brush_hit: &|_, _| None,
        };
        let center = (fluid.min + fluid.max) * 0.5;
        let still = tracked
            .tested
            .is_some_and(|c| c.distance_squared(center) < 1.);
        let rising = physics.moving_surface(Vec3::new(center.x, center.y, fluid.min.z));
        let inside = match tracked.inside {
            _ if rising.is_some() => {
                // Its surface moves on its own: nothing about it is kept.
                (tracked.tested, tracked.surface) = (None, rising.map(|z| (z, false)));
                true
            }
            Some(inside) if still => inside,
            _ => {
                tracked.tested = Some(center);
                water.in_box(center, fluid.min - center, fluid.max - center)
            }
        };
        let top = Vec3::new(center.x, center.y, fluid.max.z + SURFACE_REACH);
        let bottom = Vec3::new(center.x, center.y, fluid.min.z - SURFACE_REACH);
        let traced = || water.water_hit(top, bottom).map(|(s, slime)| (s.z, slime));
        tracked.surface = if inside {
            tracked.surface.or_else(traced)
        } else {
            None
        };
        // The height kept, the point moved with the body.
        let hit = tracked
            .surface
            .map(|(z, slime)| (Vec3::new(center.x, center.y, z), slime));
        if let Some((surface, _)) = hit {
            touches.immersed.push(Immersed {
                body: handle,
                surface: surface.z,
                shape,
            });
        }
        let key = ragdoll.map_or(FluidKey::Body(handle), FluidKey::Ragdoll);
        let time = self.time;
        let Some(entering) = touches.touch(handle, key, inside, time) else {
            return;
        };
        if entering {
            touches.entering.push(handle);
        }
        let surface = hit.or_else(|| water.water_hit(top, bottom));
        let (Some((surface, slime)), None) = (surface, ragdoll) else {
            return;
        };
        for (position, scale, ripple_only) in self.env_splashes.physics_splash(&fluid, surface) {
            let splash = self.env_splashes.add(Splash {
                serial: 0,
                time,
                position,
                scale,
                slime: slime && !ripple_only,
                ripple: Some(position),
                ripple_only,
            });
            if splash.ripple_only {
                self.env_splashes.fluid.ripples += 1;
                continue;
            }
            self.env_splashes.fluid.splashes += 1;
            self.sounds.push(crate::sounds::SoundRequest {
                origin: Some(position),
                ..SOUND.into()
            });
        }
    }
}

#[cfg(test)]
mod tests;
