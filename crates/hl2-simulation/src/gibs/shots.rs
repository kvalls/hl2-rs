//! env_shooter's physics gibs (CGibShooter::SpawnGib GIB_SIMULATE_PHYSICS): the shot model's
//! .phy as a debris body at the shooter, turned to `gibangles`, moving at the shot velocity
//! and spin, with the shooter's skin and gravity scale. Point gibs (GIB_SIMULATE_POINT) need
//! no .phy: they move as MOVETYPE_FLYGRAVITY boxes (`point`).
use super::{local_center, Gibs};
use crate::env_shooter::GibShot;
use crate::physics::Physics;
use modkit_core::World;

impl Gibs {
    pub fn spawn_shots(
        &mut self,
        shots: Vec<GibShot>,
        world: &World,
        physics: &mut Physics,
        time: f64,
    ) {
        for shot in shots {
            let key = format!("{}#0", shot.model);
            if shot.point {
                self.spawn_point(&shot, world, time, physics);
                continue;
            }
            if !world.model_physics.contains_key(&key) {
                if !self.skipped.contains(&shot.model) {
                    self.skipped.push(shot.model.clone());
                }
                continue;
            }
            let rotation = crate::physics::angles(shot.angles);
            let body = physics.add_prop_body(
                world,
                &key,
                glam::Vec3::splat(2.),
                shot.origin,
                rotation,
                shot.velocity,
                shot.angular_degrees,
            );
            physics.set_body_debris(body);
            if let Some(rb) = physics.bodies.get_mut(body) {
                rb.set_gravity_scale(shot.gravity_scale, true);
            }
            self.push(
                body,
                &shot.model,
                shot.skin,
                shot.shooter,
                (shot.origin, rotation),
                local_center(world, &key),
                time,
                shot.fade_time,
                physics,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use modkit_core::PhysicsSolid;

    fn shot(model: &str, fade_time: f32) -> GibShot {
        GibShot {
            shooter: 7,
            model: model.into(),
            skin: 1,
            origin: Vec3::new(0., 0., 50.),
            angles: Vec3::ZERO,
            velocity: Vec3::new(200., 0., 0.),
            angular_degrees: Vec3::ZERO,
            gravity_scale: 0.5,
            fade_time,
            point: false,
        }
    }

    #[test]
    fn shots_become_debris_gibs_with_the_shooter_skin_and_fade_rule() {
        let mut world = World::default();
        world
            .model_physics
            .insert("models/chunk.mdl#0".into(), PhysicsSolid::default());
        let mut physics = Physics::new(&world);
        let mut gibs = Gibs::default();
        let shots = vec![
            shot("models/chunk.mdl", 0.),
            shot("models/chunk.mdl", 25.),
            shot("models/none.mdl", 0.),
        ];
        gibs.spawn_shots(shots, &world, &mut physics, 1.);
        assert_eq!(gibs.active.len(), 2);
        assert_eq!(gibs.skipped, vec!["models/none.mdl".to_string()]);
        let gib = &gibs.active[0];
        assert_eq!((gib.skin, gib.parent, gib.fade_at), (1, 7, f64::INFINITY));
        assert_eq!(gibs.active[1].fade_at, 26.);
        let state = physics.body_state(gib.body).unwrap();
        assert!(state.velocity.distance(Vec3::new(200., 0., 0.)) < 1e-3);
        assert_eq!(physics.bodies[gib.body].gravity_scale(), 0.5);
    }
}
