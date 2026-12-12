//! Physics objects entering and leaving water: Source SDK `game/server/physics.cpp`
//! CCollisionEvent::FluidStartTouch / FluidEndTouch and `game/server/physics_fx.cpp`
//! PhysicsSplash.
//!
//! An object splashes where it crosses the surface, sized by the fluid pressure on its
//! cross-section (speed squared times area times mass); a weak hit only ripples and a very
//! weak one does nothing. An object's first touch is remembered for FLUID_TIME_MAX and any
//! touch within FLUID_GUARD of it stays silent. An object's state when first seen awake
//! is only recorded, so objects that start in water make no splash. Ragdoll parts never splash (PhysicsSplash
//! returns for FVPHYSICS_PART_OF_RAGDOLL). Touching is the body's world bounds overlapping
//! a water brush (the body's own box placed at its pose). The entry drag FluidStartTouch also applies is not modelled: bodies do
//! not float.
use super::{Splash, SplashWorld, Water, SOUND};
use crate::physics::{body_bounds, Physics, SCALE};
use glam::{Mat3, Vec3};
use rapier3d::prelude::{ColliderSet, RigidBody, RigidBodyHandle};
use std::collections::HashMap;

/// FLUID_TIME_MAX: how long an object's first fluid touch is remembered.
const FLUID_TIME_MAX: f64 = 2.;
/// FluidStartTouch / FluidEndTouch: a touch this soon after the remembered one is silent.
const FLUID_GUARD: f64 = 0.5;
/// How far above and below its bounds an object's water surface is searched.
const SURFACE_REACH: f32 = 64.;

/// The touch state of physics objects with water.
#[derive(Clone, Debug, Default)]
pub struct FluidTouches {
    /// Whether each awake object seen so far touches water. The first sight only records
    /// it: objects that start in water (spawned there, or woken there) do not splash.
    touching: HashMap<RigidBodyHandle, bool>,
    /// m_fluidEvents: each object's first remembered touch time.
    events: HashMap<RigidBodyHandle, f64>,
    /// `watersplash` and `waterripple` effects dispatched, for reports.
    pub splashes: usize,
    pub ripples: usize,
}

impl FluidTouches {
    /// DeltaTimeSinceLastFluid: the time since the remembered touch, remembering this one
    /// (and answering FLUID_TIME_MAX) when there is none. The time is never refreshed.
    fn delta(&mut self, body: RigidBodyHandle, time: f64) -> f64 {
        match self.events.get(&body) {
            Some(first) => time - first,
            None => {
                self.events.insert(body, time);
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
    fn touch(&mut self, body: RigidBodyHandle, inside: bool, time: f64) -> Option<bool> {
        let was = self.touching.insert(body, inside)?;
        if was == inside {
            return None;
        }
        // Start: silent under the guard; end: splashes past it (the same test).
        (self.delta(body, time) >= FLUID_GUARD).then_some(inside)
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
    pub fn of(body: &RigidBody, colliders: &ColliderSet) -> Option<Self> {
        let local = body_bounds::local_bounds(body, colliders)?;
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
        Some(Self {
            min: world.mins / SCALE,
            max: world.maxs / SCALE,
            velocity: body.linvel() / SCALE,
            mass: body.mass(),
            axes: [tangent, binormal],
            extents: [half[next], half[(next + 1) % 3]],
        })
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
    /// rigid step. Nothing runs on maps without water.
    pub fn fluid_splashes(&mut self, physics: &Physics) {
        if self.trains.water.brushes().is_empty() {
            return;
        }
        let time = self.time;
        let water = Water {
            water: &self.trains.water,
            brush_hit: &|_, _| None,
        };
        let touches = &mut self.env_splashes.fluid;
        touches.update(time);
        touches.touching.retain(|h, _| physics.bodies.contains(*h));
        for (handle, body) in physics.bodies.iter() {
            let splashing = body.is_dynamic() && !body.is_sleeping() && body.gravity_scale() > 0.;
            if !splashing || physics.world_sides.ragdoll_bodies.contains_key(&handle) {
                continue;
            }
            let Some(fluid) = FluidBody::of(body, &physics.colliders) else {
                continue;
            };
            let center = (fluid.min + fluid.max) * 0.5;
            let inside = water.in_box(center, fluid.min - center, fluid.max - center);
            if self
                .env_splashes
                .fluid
                .touch(handle, inside, time)
                .is_none()
            {
                continue;
            }
            let top = Vec3::new(center.x, center.y, fluid.max.z + SURFACE_REACH);
            let bottom = Vec3::new(center.x, center.y, fluid.min.z - SURFACE_REACH);
            let Some((surface, slime)) = water.water_hit(top, bottom) else {
                continue;
            };
            for (position, scale, ripple_only) in self.env_splashes.physics_splash(&fluid, surface)
            {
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
}

#[cfg(test)]
mod tests;
