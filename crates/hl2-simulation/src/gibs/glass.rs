//! Temporary glass models from CBreakable::Die. Unlike prop debris they have
//! no solid body, and the player can watch them fade away.
use super::{Gibs, Motion, PropBreak};
use crate::physics::{angles, Physics};
use crate::shells::{ANGLE_DAMPING, FADE_DURATION, GRAVITY, REST_NORMAL, REST_STEPS};
use glam::{Quat, Vec3};
use modkit_core::Entity;
use rapier3d::prelude::RigidBodyHandle;

const OPACITY: u8 = 128;
const SPREAD: f32 = 100.;
const BOUNCE: f32 = 0.3 * 0.5;

/// Random direction has zero base velocity. Directed breaks would need the
/// attack direction from the damage event.
pub(super) fn random_break(entity: &Entity) -> bool {
    entity.class() == "func_breakable"
        && source_assets::models::brush_material(entity) == 0
        && crate::entities::number(entity, "explosion", 0.) == 0.
}

pub(super) fn alpha(elapsed: f64) -> u8 {
    (f64::from(OPACITY) * (1. - elapsed / f64::from(FADE_DURATION)).clamp(0., 1.)) as u8
}

#[derive(Clone, Debug)]
pub(super) struct Shard {
    velocity: Vec3,
    orientation: Vec3,
    spin: Vec3,
    resting: bool,
}

impl Gibs {
    pub(super) fn spawn_glass(
        &mut self,
        parent: &PropBreak,
        (mins, size): (Vec3, Vec3),
        models: &[String],
        count: usize,
        physics: &mut Physics,
        time: f64,
    ) {
        if models.is_empty() {
            return;
        }
        for _ in 0..count {
            let model = self.pick_chunk(models);
            let fraction = Vec3::from_array(std::array::from_fn(|_| self.random(0., 1.)));
            let position = parent.origin + parent.rotation * (mins + fraction * size);
            let spin = if self.random(0., 256.) < 200. {
                Vec3::from_array(std::array::from_fn(|_| self.random(-256., 255.)))
            } else {
                Vec3::ZERO
            };
            let velocity = Vec3::new(
                self.random(-SPREAD, SPREAD),
                self.random(-SPREAD, SPREAD),
                self.random(0., SPREAD),
            );
            let lifetime = self.random(2.5, 3.5);
            self.push(
                RigidBodyHandle::invalid(),
                model,
                0,
                parent.entity,
                (position, Quat::IDENTITY),
                Vec3::ZERO,
                time,
                lifetime,
                physics,
            );
            let gib = self.active.last_mut().expect("just added a glass piece");
            gib.alpha = OPACITY;
            gib.motion = Motion::Glass(Shard {
                velocity,
                orientation: Vec3::ZERO,
                spin,
                resting: false,
            });
        }
    }
}

impl Shard {
    pub(super) fn step(&mut self, pos: &mut Vec3, rotation: &mut Quat, physics: &Physics, dt: f32) {
        if self.resting || dt <= 0. {
            return;
        }
        self.orientation += self.spin * dt;
        let end = *pos + self.velocity * dt;
        if let Some(hit) = physics.filtered_ray(*pos, end, &|id| id == usize::MAX) {
            // Keep the next trace on the free side of the contact plane.
            *pos = hit.position + hit.normal * 0.03125;
            self.contact(hit.normal, dt);
        } else {
            *pos = end;
            self.velocity.z -= 0.5 * GRAVITY * dt;
        }
        *rotation = angles(self.orientation);
    }

    fn contact(&mut self, normal: Vec3, dt: f32) {
        if normal.z > REST_NORMAL && (-REST_STEPS * GRAVITY * dt..=0.).contains(&self.velocity.z) {
            self.resting = true;
            self.velocity = Vec3::ZERO;
            self.spin = Vec3::ZERO;
            self.orientation *= Vec3::Y;
        } else {
            self.velocity = (self.velocity - 2. * self.velocity.dot(normal) * normal) * BOUNCE;
            self.orientation.y = -self.orientation.y;
        }
        self.orientation *= ANGLE_DAMPING;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::Scene;
    use crate::gameplay::hits::record_prop_break;
    use crate::projectiles::detonation::tests::box_brush;
    use modkit_core::{BrushModel, World};

    fn window(size: Vec3, performance: i32) -> World {
        let mut world = World::default();
        world.entities.push(Entity {
            properties: vec![
                ("classname".into(), "func_breakable".into()),
                ("model".into(), "*1".into()),
                ("origin".into(), "100 0 128".into()),
                ("angles".into(), "0 90 0".into()),
                ("material".into(), "0".into()),
                ("PerformanceMode".into(), performance.to_string()),
            ],
        });
        world.brush_models.push(BrushModel {
            id: 1,
            surfaces: Vec::new(),
            brushes: Vec::new(),
            mins: -size * 0.5,
            maxs: size * 0.5,
        });
        let models = (0..6).map(|i| format!("models/glass{i}.mdl")).collect();
        world.breakable_chunks.push(("GlassChunks".into(), models));
        world
    }

    fn pieces(world: &World, id: usize) -> (Gibs, Physics) {
        let mut scene = Scene::new(world);
        let mut physics = Physics::new(world);
        record_prop_break(world, &mut scene, &physics, id);
        let mut gibs = Gibs::default();
        gibs.spawn(scene.prop_breaks, world, &mut physics, 0.);
        (gibs, physics)
    }

    #[test]
    fn random_glass_uses_brush_area_and_performance_mode() {
        let pane = Vec3::new(38., 1., 72.);
        for (size, mode, expected) in [
            (Vec3::splat(1.), 0, 0),
            (pane, 0, 6),
            (pane, 1, 0),
            (pane, 3, 3),
            (Vec3::new(100., 1., 100.), 0, 15),
        ] {
            let (gibs, _) = pieces(&window(size, mode), 0);
            assert_eq!(gibs.active.len(), expected, "{size:?} mode {mode}");
        }
    }

    #[test]
    fn glass_uses_all_shapes_without_physics_and_fades_while_watched() {
        let world = window(Vec3::new(38., 1., 72.), 0);
        let (mut gibs, mut physics) = pieces(&world, 0);
        let models = &world.breakable_chunks[0].1;
        // The size rule for prop chunks would restrict this pane to the first three.
        assert!(gibs.active.iter().any(|g| models[3..].contains(&g.model)));
        assert!(gibs.skipped.is_empty());
        for gib in &gibs.active {
            assert_eq!(gib.alpha, 128);
            assert!((2.5..=3.5).contains(&gib.fade_at));
            assert!(physics.entity_body(gib.entity()).is_none());
            assert!((gib.position.x - 100.).abs() <= 0.501, "turned brush");
            let Motion::Glass(shard) = &gib.motion else {
                panic!("expected temporary glass");
            };
            assert!(shard.velocity.abs().max_element() <= 100. && shard.velocity.z >= 0.);
        }
        let fade_at = gibs.active[0].fade_at;
        gibs.tick(
            &mut physics,
            fade_at + 1.,
            0.015,
            Vec3::ZERO,
            Vec3::X,
            |_| true,
        );
        assert_eq!(gibs.active[0].alpha, 64);
        gibs.tick(&mut physics, 5.5, 0.015, Vec3::ZERO, Vec3::X, |_| true);
        assert!(gibs.active.is_empty());
        assert_eq!((gibs.spawned, gibs.removed), (6, 6));
    }

    #[test]
    fn glass_spins_under_half_gravity_then_bounces_and_lies_flat() {
        let mut world = World::default();
        world
            .brushes
            .push(box_brush(Vec3::splat(-256.), Vec3::new(256., 256., 0.)));
        let physics = Physics::new(&world);
        let mut shard = Shard {
            velocity: Vec3::new(10., 0., -100.),
            orientation: Vec3::ZERO,
            spin: Vec3::new(10., 50., 30.),
            resting: false,
        };
        let mut pos = Vec3::Z * 2.;
        let mut rotation = Quat::IDENTITY;
        shard.step(&mut pos, &mut rotation, &physics, 0.015);
        assert_eq!(shard.velocity.z, -104.5);
        assert_ne!(rotation, Quat::IDENTITY);
        shard.step(&mut pos, &mut rotation, &physics, 0.015);
        assert!((shard.velocity.z - 104.5 * 0.15).abs() < 0.1);
        for _ in 0..40 {
            shard.step(&mut pos, &mut rotation, &physics, 0.015);
        }
        assert!(shard.resting && pos.z.abs() < 0.1);
        assert!((rotation * Vec3::Z).abs_diff_eq(Vec3::Z, 1e-5));
    }

    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn owned_apartment_tv_window_spawns_six_translucent_pieces() {
        let root = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
        let bytes = vfs.read("maps/d1_trainstation_03.bsp").unwrap().unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&bytes).unwrap();
        let mut world = bsp.world("d1_trainstation_03").unwrap();
        let data = vfs.read("scripts/propdata.txt").unwrap().unwrap();
        let table = source_assets::keyvalues::parse(&String::from_utf8_lossy(&data)).unwrap();
        world.breakable_chunks = source_assets::models::breakable_chunks(&table);
        let id = world
            .entities
            .iter()
            .position(|e| e.is_named("window_flr1rm3_2_breakable"))
            .unwrap();
        let (gibs, _) = pieces(&world, id);
        assert_eq!(gibs.active.len(), 6);
        for gib in &gibs.active {
            assert_eq!((gib.parent, gib.alpha), (id, 128));
            assert!(gib.model.starts_with("models/gibs/glass_shard"));
        }
    }
}
