//! func_physbox: a brush entity simulated as one VPhysics object.

use super::{
    authored_solid, brush_shape, motion, piece_shape, restitution, solid_masses, surface_material,
    Physics, DEBRIS_GROUPS, MASK_SOLID, SCALE, VPHYSICS_CONTACT_MARGIN,
};
use modkit_core::{BrushModel, Entity, World};
use rapier3d::parry::bounding_volume::BoundingVolume;
use rapier3d::prelude::{ActiveHooks, CoefficientCombineRule, ColliderBuilder, Pose, SharedShape};

/// SDK physobj.h spawnflags.
const ASLEEP: u32 = 0x1000;
const DEBRIS: u32 = 0x4000;
const NEVER_PICK_UP: u32 = 0x20_0000;

/// ShouldDampRotation (physobj.cpp): a solid whose longest bounding-box side is more
/// than 9 times the length of the other two sides taken as a vector is long and thin;
/// CreateVPhysics raises its rotdamping to 1 so it does not roll endlessly.
fn long_and_thin(shapes: &[SharedShape]) -> bool {
    let Some(aabb) = shapes
        .iter()
        .map(|s| s.compute_local_aabb())
        .reduce(|a, b| a.merged(&b))
    else {
        return false;
    };
    let mut size = [0usize, 1, 2].map(|i| aabb.maxs[i] - aabb.mins[i]);
    let largest = (0..3).fold(0, |best, i| if size[i] > size[best] { i } else { best });
    let long = size[largest];
    size[largest] = 0.;
    let rest = (size[0] * size[0] + size[1] * size[1] + size[2] * size[2]).sqrt();
    rest > 0. && long / rest > 9.
}

/// The model's solid pieces with their contents and the margin contacts keep around them.
/// VBSP compiles a brush model's solid from its brushes shrunk by 0.5 (utils/vbsp/ivp.cpp
/// VPHYSICS_SHRINK), so that the margin puts its surface back at the brush faces while a
/// player's hull still gets half a unit closer. Without a compiled solid the brushes stand
/// in, with no margin.
fn solid_pieces(world: &World, model: &BrushModel) -> (Vec<(SharedShape, u32)>, f32) {
    let compiled = world.brush_model_collision.get(&model.id);
    let pieces: Vec<_> = compiled
        .into_iter()
        .flatten()
        .filter(|(_, contents)| contents & MASK_SOLID != 0)
        .filter_map(|(piece, contents)| Some((piece_shape(piece)?, *contents)))
        .collect();
    if !pieces.is_empty() {
        return (pieces, VPHYSICS_CONTACT_MARGIN * SCALE);
    }
    let brushes = model
        .brushes
        .iter()
        .filter(|b| b.contents & MASK_SOLID != 0)
        .filter_map(|b| Some((brush_shape(b)?, b.contents)));
    (brushes.collect(), 0.)
}

impl Physics {
    /// func_physbox (SDK physobj.cpp CPhysBox::Spawn and CreateVPhysics): one body at the
    /// entity's pose made from its brush model's compiled solid, with that solid's
    /// parameters from the map's PHYSCOLLIDE text (mass times massScale, damping,
    /// surfaceprop) and its inertia, awake unless SF_PHYSBOX_ASLEEP, in the debris group
    /// under SF_PHYSBOX_DEBRIS; [`motion`] holds one whose motion starts disabled. Returns
    /// false, leaving the brushes static, when the map has no solid for the model. Not
    /// modeled: the mass center override, overridescript, FVPHYSICS_DMG_SLICE.
    pub(super) fn add_physbox(
        &mut self,
        world: &World,
        id: usize,
        e: &Entity,
        model: &BrushModel,
        position: Pose,
    ) -> bool {
        let flags = e
            .get("spawnflags")
            .and_then(|f| f.trim().parse::<u32>().ok())
            .unwrap_or(0);
        let Some(compiled) = world.brush_model_physics.get(&model.id) else {
            return false;
        };
        if !matches!(e.class(), "func_physbox" | "func_physbox_multiplayer") {
            return false;
        }
        let (pieces, margin) = solid_pieces(world, model);
        if pieces.is_empty() {
            return false;
        }
        let shapes: Vec<_> = pieces.iter().map(|(s, _)| s.clone()).collect();
        let mut solid = authored_solid(compiled, |key| {
            e.get(key).and_then(|v| v.trim().parse::<f32>().ok())
        });
        if solid.rotdamping < 1. && long_and_thin(&shapes) {
            solid.rotdamping = 1.;
        }
        let hold = motion::Hold::of(e);
        let body = self.bodies.insert(
            motion::builder(hold)
                .additional_mass_properties(solid_masses(
                    solid.compact_inertia,
                    &shapes,
                    solid.mass,
                    solid.inertia,
                ))
                .pose(position)
                .sleeping(flags & ASLEEP != 0)
                .linear_damping(solid.damping)
                .angular_damping(solid.rotdamping),
        );
        let material = surface_material(world, &solid.surfaceprop);
        self.record_body_density(body, material);
        for (shape, contents) in pieces {
            let builder = match material {
                Some(m) => ColliderBuilder::new(shape)
                    .friction(m.friction)
                    .restitution(restitution(m))
                    .friction_combine_rule(CoefficientCombineRule::Multiply)
                    .restitution_combine_rule(CoefficientCombineRule::Multiply),
                None => ColliderBuilder::new(shape).friction(0.8),
            }
            .user_data(id as u128 + 1)
            .contact_skin(margin)
            .density(0.)
            .active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS);
            let c = self
                .colliders
                .insert_with_parent(builder, body, &mut self.bodies);
            if flags & DEBRIS != 0 {
                self.colliders[c].set_collision_groups(DEBRIS_GROUPS);
            }
            self.entity_colliders.entry(id).or_default().push(c);
            self.npc_collider_contents.insert(c, contents);
            self.collider_materials.insert(c, solid.surfaceprop.clone());
        }
        // The compiled solid's stored drag fractions (zeros from vbsp: no air drag).
        if let Some(fractions) = solid.drag_fractions {
            self.drag_fractions.insert(body, fractions);
        }
        self.prop_materials.insert(id, solid.surfaceprop);
        self.add_object(id, body, hold);
        if flags & NEVER_PICK_UP != 0 {
            self.no_pickup.insert(id);
        } else if flags & super::ALWAYS_PICK_UP != 0 {
            self.always_pickup.insert(id);
        }
        true
    }
    /// Reposition a dynamic VPhysics body (e.g. for `trigger_teleport`), preserving velocity.
    pub fn teleport_body(
        &mut self,
        id: usize,
        origin: glam::Vec3,
        rotation: Option<glam::Quat>,
    ) -> bool {
        let Some(body) = self.dynamic.get(&id).and_then(|h| self.bodies.get_mut(*h)) else {
            return false;
        };
        if let Some(rot) = rotation {
            body.set_position(super::pose(origin, rot), true);
        } else {
            body.set_translation(super::pose(origin, glam::Quat::IDENTITY).translation, true);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, Vec3};

    #[test]
    fn only_a_long_thin_solid_damps_rotation() {
        let bar = SharedShape::cuboid(10., 0.5, 0.5);
        let cube = SharedShape::cuboid(1., 1., 1.);
        assert!(long_and_thin(&[bar]));
        assert!(!long_and_thin(std::slice::from_ref(&cube)));
        assert!(!long_and_thin(&[]));
        assert!(!long_and_thin(&[cube]));
    }

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    /// A turnstile-like physbox: one bar from the vertical hinge axis at x = 0 to x = 30,
    /// 35 kg of metal (synthetic values shaped like d1_trainstation_01's turnstyle_1).
    fn turnstile(spawnflags: &str, lump: bool) -> World {
        use glam::Vec3;
        let mut world = World {
            entities: vec![
                entity(&[
                    ("classname", "func_physbox"),
                    ("targetname", "turn"),
                    ("model", "*1"),
                    ("origin", "0 0 50"),
                    ("spawnflags", spawnflags),
                ]),
                entity(&[
                    ("classname", "phys_hinge"),
                    ("attach1", "turn"),
                    ("origin", "0 0 60"),
                    ("hingeaxis", "0 0 20"),
                    ("spawnflags", "9"),
                ]),
            ],
            brush_models: vec![BrushModel {
                id: 1,
                surfaces: Vec::new(),
                brushes: vec![super::super::tests::bounds_brush(
                    Vec3::new(-2., -2., -10.),
                    Vec3::new(30., 2., 10.),
                )],
                mins: Vec3::new(-2., -2., -10.),
                maxs: Vec3::new(30., 2., 10.),
            }],
            ..Default::default()
        };
        if lump {
            world.brush_model_physics.insert(
                1,
                modkit_core::PhysicsSolid {
                    mass: 35.188103,
                    surfaceprop: "metal".into(),
                    ..Default::default()
                },
            );
        }
        world
    }

    #[test]
    /// A map's func_physbox is a dynamic body, not fixed brush colliders: removing brush
    /// entity colliders leaves it whole for the kill to disable, as any killed prop.
    fn removing_a_retail_physbox_keeps_its_body_for_the_kill() {
        use glam::{Quat, Vec3};
        let mut physics = Physics::new(&turnstile("0", true));
        let body = physics.dynamic[&0];
        let colliders = physics.entity_colliders[&0].clone();
        physics.remove_brush_entity(0);
        assert_eq!(physics.dynamic[&0], body);
        assert_eq!(physics.entity_colliders[&0], colliders);
        assert_eq!(physics.bodies[body].colliders(), colliders.as_slice());
        physics.set_entity(0, Vec3::new(0., 0., 50.), Quat::IDENTITY, false);
        assert!(!physics.bodies[body].is_enabled());
    }

    #[test]
    fn a_hinged_physbox_turns_about_its_axis_when_pushed() {
        use glam::Vec3;
        let mut physics = Physics::new(&turnstile("0", true));
        assert_eq!(
            (physics.constraints, physics.constraint_errors.len()),
            (1, 0)
        );
        let body = physics.dynamic[&0];
        assert!((physics.bodies[body].mass() - 35.188103).abs() < 0.01);
        // A push at the bar's end, across it.
        physics.impulse_at(0, Vec3::new(0., 4., 0.), Vec3::new(28., 0., 50.));
        for _ in 0..30 {
            physics.tick(1. / 66.);
        }
        let (origin, rotation) = physics.entity_pose(0).unwrap();
        let bar = rotation * Vec3::X;
        let yaw = bar.y.atan2(bar.x).to_degrees();
        assert!((20. ..90.).contains(&yaw), "turned {yaw} degrees");
        assert!(bar.z.abs() < 0.02, "tilted: {bar}");
        assert!(origin.distance(Vec3::new(0., 0., 50.)) < 0.5, "{origin}");
    }

    #[test]
    fn a_physbox_without_motion_is_fixed_until_enabled_and_missing_solid_stays_static() {
        let mut fixed = Physics::new(&turnstile("32768", true));
        let body = fixed.object_body(0).unwrap();
        assert!(fixed.is_motion_disabled(0) && fixed.dynamic.is_empty());
        assert!(!fixed.bodies[body].is_dynamic());
        assert_eq!(fixed.entity_colliders[&0].len(), 1);
        assert!(fixed.enable_motion(0));
        assert!(!fixed.is_motion_disabled(0));
        assert!(fixed.bodies[body].is_dynamic());

        let static_only = Physics::new(&turnstile("0", false));
        assert!(!static_only.dynamic.contains_key(&0));
        assert_eq!(static_only.entity_colliders[&0].len(), 1);
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_turnstile_spins_freely_inside_its_frame() {
        // d1_trainstation_01: the frame (func_lod lod_turnstyle_frame) has hub pieces 3.0
        // units from the hinge axis between the arm levels; the compiled 3x3 post's corners
        // reach 2.12 and its margin 2.62.
        let game = source_assets::install::discover().unwrap();
        let data = std::fs::read(game.join("hl2/maps/d1_trainstation_01.bsp")).unwrap();
        let world = source_assets::bsp::Bsp::parse(&data)
            .unwrap()
            .world("d1_trainstation_01")
            .unwrap();
        let mut physics = Physics::new(&world);
        let id = world
            .entities
            .iter()
            .position(|e| e.get("targetname") == Some("turnstyle_1"))
            .unwrap();
        let body = physics.dynamic[&id];
        assert!((physics.bodies[body].mass() - 35.188103).abs() < 0.01);
        // The compiled inertia about the axis, not the 7.7 kg m^2 of the brushes.
        let turning = physics.bodies[body].mass_properties().local_mprops;
        let inertia = turning.principal_inertia().z;
        assert!((inertia - 3.646).abs() < 0.01, "{inertia}");
        physics.bodies[body].set_angvel(Vec3::new(0., 0., 2.), true);
        for _ in 0..100 {
            physics.tick(1. / 66.);
        }
        let b = &physics.bodies[body];
        // Only the hinge and rotdamping 0.1 act on it (no air drag: its stored drag
        // fractions are zero): about 1.5 s at nearly 2 rad/s.
        assert!(b.angvel().z > 1.5, "{:?}", b.angvel());
        let at = b.translation() / super::super::SCALE;
        assert!(
            (at - Vec3::new(-4086., -1452., 12.)).length() < 0.5,
            "{at:?}"
        );
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_turnstile_turns_as_fast_as_the_citizen_who_walks_through() {
        // The way d1_trainstation_01's train passengers take, at their walking speed.
        let game = source_assets::install::discover().unwrap();
        let data = std::fs::read(game.join("hl2/maps/d1_trainstation_01.bsp")).unwrap();
        let world = source_assets::bsp::Bsp::parse(&data)
            .unwrap()
            .world("d1_trainstation_01")
            .unwrap();
        let named = |world: &World, name: &str| {
            (world.entities.iter()).position(|e| e.get("targetname") == Some(name))
        };
        let (turn, citizen) = (
            named(&world, "turnstyle_1").unwrap(),
            named(&world, "citizen_train_1").unwrap(),
        );
        let (from, to) = (
            Vec3::new(-4086., -1540., -31.),
            Vec3::new(-4117., -1396., -31.),
        );
        let mut physics = Physics::new(&world);
        let hull = super::super::npc_hull("npc_citizen").unwrap();
        physics.add_npc_shadow(citizen, "npc_citizen", from, hull);
        let body = physics.dynamic[&turn];
        let (mut fastest, mut turned) = (0f32, 0f32);
        for tick in 0..700 {
            // 79 units a second, then it stands past the turnstile.
            let along = (tick as f32 / 124.).min(1.);
            physics.set_entity(citizen, from.lerp(to, along), Quat::IDENTITY, true);
            physics.refresh_entity_queries();
            physics.tick(0.015);
            let speed = physics.bodies[body].angvel().z.to_degrees().abs();
            fastest = fastest.max(speed);
            turned += speed * 0.015;
        }
        // Natively a citizen turns it by 640 to 740 degrees in ten seconds.
        eprintln!("fastest {fastest:.0} deg/s, turned {turned:.0} degrees");
        assert!((300. ..2000.).contains(&fastest), "{fastest}");
        assert!((200. ..1500.).contains(&turned), "{turned}");
    }

    #[test]
    fn a_box_whose_motion_is_off_stands_until_it_is_turned_on() {
        let mut physics = Physics::new(&turnstile("32768", true));
        assert!(physics.dynamic.is_empty());
        // The hinge holds the fixed body too, and is there once the box moves.
        assert_eq!(physics.constraints, 1);
        physics.impulse_at(0, Vec3::new(0., 4., 0.), Vec3::new(28., 0., 50.));
        physics.tick(1. / 66.);
        assert!(physics.enable_motion(0));
        assert_eq!(physics.take_started(), [0]);
        let body = &physics.bodies[physics.dynamic[&0]];
        assert!((body.mass() - 35.188103).abs() < 0.01);
        physics.impulse_at(0, Vec3::new(0., 4., 0.), Vec3::new(28., 0., 50.));
        for _ in 0..30 {
            physics.tick(1. / 66.);
        }
        let (origin, rotation) = physics.entity_pose(0).unwrap();
        let bar = rotation * Vec3::X;
        let yaw = bar.y.atan2(bar.x).to_degrees();
        assert!((20. ..90.).contains(&yaw), "turned {yaw} degrees");
        assert!(origin.distance(Vec3::new(0., 0., 50.)) < 0.5, "{origin}");
        // DisableMotion stops it where it is.
        physics.disable_motion(0, motion::Hold::default());
        let turned = |physics: &Physics| {
            let body = physics.object_body(0).unwrap();
            physics.bodies[body].position().rotation
        };
        let stopped = turned(&physics);
        for _ in 0..10 {
            physics.tick(1. / 66.);
        }
        assert!(physics.dynamic.is_empty());
        assert!(stopped.angle_between(turned(&physics)) < 1e-3);
    }
}
