//! Ragdoll pieces of breakable props (Source SDK `game/server/props.cpp`, BreakModelCreateSingle).
use super::{Ragdoll, Ragdolls, FADE_SPEED};
use crate::{
    entities::Scene,
    gibs::{burst, in_view, RagdollGib},
    physics::Physics,
};
use glam::Vec3;
use modkit_core::World;

/// SUB_PerformFadeOut: int(256 * 0.015) = 3 alpha per 15 ms tick.
const GIB_FADE_SPEED: f32 = 200.;

impl Ragdoll {
    /// The alpha it loses per second while fading; none for a piece that was seen again.
    pub(super) fn fade_speed(&self, now: f64) -> f32 {
        match self.gib_fade_at {
            Some(at) if now < at => 0.,
            Some(_) => GIB_FADE_SPEED,
            None => FADE_SPEED,
        }
    }
}

impl Ragdolls {
    /// SUB_FadeOut: a piece whose time has come fades while the player looks away; in view
    /// it stays whole and asks again a second later (SUB_AllowedToFade).
    pub(super) fn fade_prop_gibs(&mut self, scene: &Scene, eye: Vec3, forward: Vec3) {
        for (&id, ragdoll) in &mut self.active {
            let Some(at) = ragdoll.gib_fade_at.filter(|at| scene.time >= *at) else {
                continue;
            };
            if in_view(scene.states[id].origin - eye, forward) {
                ragdoll.gib_fade_at = Some(at.max(scene.time) + 1.);
                ragdoll.fade = ragdoll.fade.map(|_| 255.);
            } else {
                ragdoll.fade.get_or_insert(255.);
            }
        }
    }
    /// CreateServerRagdollSubmodel for entity `id` (a copy of the piece's template): posed at the
    /// piece's place, every solid with the piece's velocity. False without a ragdoll.
    pub fn spawn_prop_gib(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        id: usize,
        gib: &RagdollGib,
    ) -> bool {
        scene.states[id].origin = gib.origin;
        scene.states[id].rotation = gib.rotation;
        if !self.spawn_gib(world, scene, physics, id, Vec3::ZERO) {
            return false;
        }
        let ragdoll = self.active.get_mut(&id).expect("just created");
        ragdoll.gib_fade_at = Some(if gib.fade_time > 0. {
            scene.time + f64::from(gib.fade_time)
        } else {
            f64::INFINITY
        });
        for body in &ragdoll.bodies {
            physics.launch_body(*body, gib.velocity, gib.angular_velocity);
        }
        // ApplyAbsVelocityImpulse pushes the ragdoll's first solid alone; the others hang on it.
        if let Some((low, high)) = self.bounds(id, physics) {
            let (speed, parent) = gib.burst;
            let burst = burst(speed, parent, gib.origin, (low + high) * 0.5);
            let first = self.active[&id].bodies[0];
            physics.launch_body(first, gib.velocity + burst, gib.angular_velocity);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::spawn;
    use glam::Quat;

    /// A cardboard box's one `break` piece is a flattened box of several hinged panels.
    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn owned_cardboard_box_breaks_into_a_moving_ragdoll_that_fades_out_of_view() {
        let root = source_assets::install::discover().expect("owned HL2 installation");
        let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
        let mut world = World::default();
        world.entities.push(modkit_core::Entity {
            properties: vec![
                ("classname".into(), "prop_physics".into()),
                (
                    "model".into(),
                    "models/props_junk/cardboard_box001a.mdl".into(),
                ),
                ("skin".into(), "2".into()),
            ],
        });
        let gibs = source_assets::models::ragdoll_gibs(&world, &vfs);
        let (model, skin) = gibs.first().expect("a ragdoll piece").clone();
        assert_eq!(skin, 2);
        spawn::append_gib_templates(&mut world, gibs);
        source_assets::models::append_models(&mut world, &vfs);
        let id = spawn::templates(&world, &spawn::gib_label(&format!("{model}#2")))[0];
        let drawn = world.model_instances.iter().find(|i| i.entity == Some(id));
        assert_eq!(drawn.map(|i| i.skin as i32), Some(2));

        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        let mut ragdolls = Ragdolls::default();
        let gib = RagdollGib {
            model,
            skin,
            origin: Vec3::new(0., 0., 5000.),
            rotation: Quat::from_rotation_z(1.),
            velocity: Vec3::new(200., 0., 0.),
            angular_velocity: Vec3::ZERO,
            burst: (100., Vec3::new(0., 0., 5000.)),
            fade_time: 2.,
        };
        assert!(ragdolls.spawn_prop_gib(&world, &mut scene, &mut physics, id, &gib));
        let bodies = ragdolls.active[&id].bodies.clone();
        assert!(bodies.len() > 1, "{} solids", bodies.len());
        // Every panel moves with the box; the first one also bursts away from it.
        for (index, body) in bodies.into_iter().enumerate() {
            let state = physics.body_state(body).unwrap();
            let burst = if index == 0 { 100. } else { 0. };
            assert!((state.velocity.distance(gib.velocity) - burst).abs() < 1e-2);
            assert!(state.position.distance(gib.origin) < 60.);
        }
        let eye = scene.states[id].origin - Vec3::X * 100.;
        let mut look = |scene: &mut Scene, time: f64, forward: Vec3| {
            scene.time = time;
            ragdolls.retire(scene, &mut physics, eye, forward, 0.015);
            ragdolls.active.get(&id).map(|r| r.fade)
        };
        assert_eq!(look(&mut scene, 1., -Vec3::X), Some(None));
        // In view it stays, and asks again a second later.
        assert_eq!(look(&mut scene, 2.1, Vec3::X), Some(None));
        assert_eq!(look(&mut scene, 2.5, -Vec3::X), Some(None));
        assert_eq!(look(&mut scene, 3.2, -Vec3::X), Some(Some(252.)));
        // Seen again halfway, it is whole again for another second.
        assert_eq!(look(&mut scene, 3.3, Vec3::X), Some(Some(255.)));
        assert_eq!(look(&mut scene, 3.4, -Vec3::X), Some(Some(255.)));
        for _ in 0..84 {
            assert!(look(&mut scene, 4.4, -Vec3::X).is_some());
        }
        assert_eq!(look(&mut scene, 4.4, -Vec3::X), None);
    }
}
