//! Point gibs (CGibShooter::InitPointGib): CGib::Spawn's MOVETYPE_FLYGRAVITY with
//! MOVECOLLIDE_FLY_BOUNCE, a SOLID_BBOX of the model's bounds in COLLISION_GROUP_DEBRIS
//! (Source SDK `game/server/gib.cpp`, `game/shared/physics_main_shared.cpp` PhysicsToss and
//! ResolveFlyCollisionBounce). Each tick: gravity over the move (PhysicsAddGravityMove), the
//! angles turn at the spin rates (SimulateAngles), the box sweeps against the world and
//! brush entities; a hit reflects the velocity scaled by the elasticity (gib 1 × surface,
//! at most 0.9). On a floor (normal z > 0.7) a velocity left under 30 u/s stops the gib and
//! its spin where it lies: retail gibs do not roll. Not modeled: per-side surface
//! elasticity (the "default" surfaceprop is used), BounceGibTouch's impact sounds and blood.
use super::{Gib, Gibs, Motion};
use crate::env_shooter::GibShot;
use crate::physics::{Physics, ProjectileHull};
use glam::Vec3;
use modkit_core::World;

/// sv_gravity.
const GRAVITY: f32 = 600.;
/// ResolveFlyCollisionBounce: slower than this after a bounce, a gib stops.
const REST_SPEED: f32 = 30.;
const MAX_ELASTICITY: f32 = 0.9;
/// The box of a model without collision pieces.
const DEFAULT_HALF: f32 = 1.;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PointMotion {
    velocity: Vec3,
    /// Source angles (pitch, yaw, roll degrees) and their rates.
    angles: Vec3,
    spin: Vec3,
    half: Vec3,
    elasticity: f32,
    resting: bool,
}

impl PointMotion {
    /// One PhysicsToss tick of the gib whose origin is `position` and box center
    /// `position + center`; `solid` says which entities the debris box hits.
    fn step(
        &mut self,
        (position, center): (&mut Vec3, Vec3),
        physics: &Physics,
        solid: &dyn Fn(usize) -> bool,
        dt: f32,
    ) {
        if self.resting {
            return;
        }
        let v = self.velocity;
        let motion = Vec3::new(v.x * dt, v.y * dt, v.z * dt - 0.5 * GRAVITY * dt * dt);
        self.velocity.z -= GRAVITY * dt;
        self.angles += self.spin * dt;
        let start = *position + center;
        let hit = physics
            .projectile_sweep(start, start + motion, ProjectileHull::Box(self.half), &[])
            .filter(|hit| solid(hit.entity));
        let Some(hit) = hit else {
            *position += motion;
            return;
        };
        let normal = hit.normal.normalize_or_zero();
        *position = hit.position - center + normal * 0.03125;
        if hit.fraction <= 0. {
            // allsolid: trapped, the gib stops.
            (self.velocity, self.spin) = (Vec3::ZERO, Vec3::ZERO);
            return;
        }
        self.bounce(normal, dt);
    }
    /// ResolveFlyCollisionBounce.
    fn bounce(&mut self, normal: Vec3, dt: f32) {
        let into = self.velocity.dot(normal);
        let mut velocity =
            (self.velocity - normal * into * 2.) * self.elasticity.clamp(0., MAX_ELASTICITY);
        let floor = normal.z > 0.7;
        if floor && velocity.z < GRAVITY * dt {
            velocity.z = 0.;
        }
        if velocity.length_squared() < REST_SPEED * REST_SPEED {
            (velocity, self.spin) = (Vec3::ZERO, Vec3::ZERO);
            self.resting = floor;
        }
        self.velocity = velocity;
    }
}

impl Gibs {
    /// A point gib of `shot`: its model's collision bounds as the box when it has them.
    pub(super) fn spawn_point(
        &mut self,
        shot: &GibShot,
        world: &World,
        time: f64,
        physics: &mut Physics,
    ) {
        let key = format!("{}#0", shot.model);
        let (center, half) = super::local_bounds(world, &key)
            .map_or((Vec3::ZERO, Vec3::splat(DEFAULT_HALF)), |(min, max)| {
                ((min + max) * 0.5, ((max - min) * 0.5).max(Vec3::splat(0.5)))
            });
        let elasticity = world
            .surface_materials
            .get("default")
            .map_or(0., |m| m.elasticity);
        let rotation = crate::physics::angles(shot.angles);
        let invalid = rapier3d::prelude::RigidBodyHandle::invalid();
        let pose = (shot.origin, rotation);
        let model = (shot.model.as_str(), shot.skin, shot.shooter);
        self.push(
            invalid,
            model.0,
            model.1,
            model.2,
            pose,
            center,
            time,
            shot.fade_time,
            physics,
        );
        let a = shot.angular_degrees;
        if let Some(gib) = self.active.last_mut() {
            gib.motion = Motion::Point(PointMotion {
                velocity: shot.velocity,
                angles: shot.angles,
                // InitPointGib's QAngle(pitch, yaw, roll) rates (the shot's x, y, z axes).
                spin: Vec3::new(a.y, a.z, a.x),
                half,
                elasticity,
                resting: false,
            });
        }
    }
    /// One tick of every point gib; debris boxes hit only the world and brush entities.
    pub fn move_points(&mut self, world: &World, physics: &Physics, dt: f32) {
        let solid = |entity: usize| {
            entity == usize::MAX
                || world
                    .entities
                    .get(entity)
                    .and_then(|e| e.get("model"))
                    .is_some_and(|m| m.starts_with('*'))
        };
        for gib in &mut self.active {
            let Gib {
                position,
                rotation,
                center,
                motion: Motion::Point(motion),
                ..
            } = gib
            else {
                continue;
            };
            motion.step((position, *center), physics, &solid, dt);
            *rotation = crate::physics::angles(motion.angles);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectiles::detonation::tests::box_brush;
    use modkit_core::SurfaceMaterial;

    /// A 512-unit floor slab whose top is z 0, with the "default" elasticity 0.25 (the
    /// shipped scripts' value).
    fn world() -> World {
        let mut world = World::default();
        let floor = box_brush(Vec3::new(-256., -256., -64.), Vec3::new(256., 256., 0.));
        world.brushes.push(floor);
        world.surface_materials.insert(
            "default".into(),
            SurfaceMaterial {
                elasticity: 0.25,
                ..Default::default()
            },
        );
        world
    }

    fn shot() -> GibShot {
        GibShot {
            shooter: 3,
            model: "models/gibs/metal_gib4.mdl".into(),
            skin: 0,
            origin: Vec3::new(0., 0., 40.),
            angles: Vec3::ZERO,
            velocity: Vec3::new(150., 0., 0.),
            angular_degrees: Vec3::new(0., 150., 200.),
            gravity_scale: 1.,
            fade_time: 0.,
            point: true,
        }
    }

    fn point_motion(gib: &Gib) -> &PointMotion {
        let Motion::Point(motion) = &gib.motion else {
            panic!("expected point gib")
        };
        motion
    }

    #[test]
    fn point_gibs_fall_bounce_and_stop_where_they_land_without_a_body() {
        let world = world();
        let mut physics = Physics::new(&world);
        let mut gibs = Gibs::default();
        gibs.spawn_shots(vec![shot()], &world, &mut physics, 0.);
        assert_eq!(gibs.active.len(), 1, "no .phy needed");
        assert!(gibs.skipped.is_empty());
        let mut lowest = f32::MAX;
        let mut bounced = false;
        for _ in 0..200 {
            let before = point_motion(&gibs.active[0]).velocity;
            gibs.move_points(&world, &physics, 0.015);
            let after = point_motion(&gibs.active[0]).velocity;
            bounced |= before.z < 0. && after.z > 0.;
            lowest = lowest.min(gibs.active[0].position.z);
        }
        let gib = &gibs.active[0];
        let motion = point_motion(gib);
        assert!(bounced, "one bounce off the floor");
        assert!(motion.resting && motion.spin == Vec3::ZERO, "{motion:?}");
        assert!(
            lowest > -1.5 && gib.position.z < 3.,
            "on the floor: {}",
            gib.position.z
        );
        assert!(gib.position.x > 40., "carried forward: {}", gib.position.x);
        let resting = gib.clone();
        gibs.move_points(&world, &physics, 0.015);
        assert_eq!(gibs.active[0].position, resting.position, "no rolling");
        assert_eq!(gibs.active[0].rotation, resting.rotation);
    }

    #[test]
    fn a_bounce_reflects_scaled_by_the_capped_elasticity() {
        let mut motion = PointMotion {
            velocity: Vec3::new(400., 0., -300.),
            angles: Vec3::ZERO,
            spin: Vec3::ONE,
            half: Vec3::ONE,
            elasticity: 2.,
            resting: false,
        };
        motion.bounce(Vec3::Z, 0.015);
        assert!(motion.velocity.abs_diff_eq(Vec3::new(360., 0., 270.), 1e-3));
        motion.velocity = Vec3::new(0., 20., -10.);
        motion.bounce(Vec3::X, 0.015);
        assert_eq!(
            (motion.velocity, motion.spin, motion.resting),
            (Vec3::ZERO, Vec3::ZERO, false),
            "a wall stop is not rest"
        );
    }
}
