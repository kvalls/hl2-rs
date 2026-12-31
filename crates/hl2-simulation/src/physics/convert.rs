//! phys_convert (Source SDK server/physobj.cpp CPhysConvert::InputConvertTarget): a prop that stood
//! still is a physics object from now on. Not modeled: `swapmodel` and brush entities, which no
//! map of the campaign converts.

use super::Physics;
use glam::{Quat, Vec3};
use modkit_core::{ModelInstance, World};

/// How the new object starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Convert {
    /// SF_CONVERT_ASLEEP.
    pub asleep: bool,
    /// SF_CONVERT_AS_DEBRIS.
    pub debris: bool,
    /// massoverride (kg); 0: the model's own mass.
    pub mass: f32,
}

impl Convert {
    pub fn of(e: &modkit_core::Entity) -> Self {
        let flags = crate::npc_makers::flags(e);
        Self {
            asleep: flags & 1 != 0,
            debris: flags & 2 != 0,
            mass: super::constraints::number(e, "massoverride"),
        }
    }
}

impl Physics {
    /// The prop loses the collision of a prop that stands still and gets a body made from its
    /// model's solid where it stands. False for what already is an object or has no model.
    pub fn convert(
        &mut self,
        world: &World,
        id: usize,
        (origin, rotation): (Vec3, Quat),
        how: Convert,
    ) -> bool {
        let instance = (world.model_instances.iter()).find(|i| i.entity == Some(id));
        let Some(instance) = instance.filter(|_| self.object_body(id).is_none()) else {
            return false;
        };
        let object = ModelInstance {
            kind: "prop_physics".into(),
            solid: true,
            origin,
            // Publish the current orientation with the new colliders. Updating the
            // body alone leaves rays at the authored angle until the next step.
            angles: crate::projectiles::quat_angles(rotation),
            ..instance.clone()
        };
        // A shadow owns its own body. A plain actor can still select the studio
        // hull path through its entity even after the instance changes class.
        if self.npc_hulls.contains_key(&id)
            || super::npc_shadow::named_hull(world, &object).is_some()
        {
            return false;
        }
        // A rigid prop either exits before inserting shapes or registers its
        // body first. Keep the old shapes live until that body is ready.
        let fixed = self.entity_colliders.remove(&id);
        let start = self.changed_entity_colliders.len();
        self.add_spawned_instance(world, &object);
        if !self.place_converted_prop(id, origin, rotation, how) {
            if let Some(fixed) = fixed {
                self.entity_colliders.insert(id, fixed);
            }
            return false;
        }
        // Weapons query these pieces before the regular pose refresh. Publish
        // just the new shapes while the previous pending entries are intact.
        self.refresh_queries_from(start);
        let followers = self.take_follower_colliders(id);
        for collider in fixed.into_iter().flatten().chain(followers) {
            self.remove_collider(collider, true);
        }
        self.changed_entity_colliders
            .retain(|c| self.colliders.contains(*c));
        true
    }

    fn place_converted_prop(
        &mut self,
        id: usize,
        origin: Vec3,
        rotation: Quat,
        how: Convert,
    ) -> bool {
        // The keys of a prop_dynamic do not say how an object starts.
        self.free(id);
        let Some(handle) = self.object_body(id) else {
            return false;
        };
        if how.debris {
            self.set_body_debris(handle);
        }
        let Some(body) = self.bodies.get_mut(handle) else {
            return false;
        };
        body.set_position(super::pose(origin, rotation), true);
        if how.mass > 0. {
            let changed =
                super::motion::rescaled_mass(body.mass_properties().local_mprops, how.mass);
            // The snapshot includes any fallback hull mass. Once the body owns
            // the override, the hull must not add its original mass again.
            for &piece in body.colliders() {
                if self.colliders[piece].density() > 0. {
                    self.colliders[piece].set_density(0.);
                }
            }
            body.set_additional_mass_properties(changed, true);
            body.recompute_mass_properties_from_colliders(&self.colliders);
        }
        if how.asleep {
            body.sleep();
            self.leave_asleep(handle);
        } else {
            body.wake_up(true);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::tests::native_prop_world;

    fn convertible_prop() -> World {
        let mut world = native_prop_world();
        world.model_instances[0].kind = "prop_dynamic".into();
        world.model_instances[0].entity = Some(0);
        world.entities.push(modkit_core::Entity {
            properties: vec![("classname".into(), "prop_dynamic".into())],
        });
        world
    }

    #[test]
    fn fallback_conversion_uses_the_requested_mass_for_pickup() {
        let mut world = convertible_prop();
        // Mesh-only fallback colliders have their own mass before an override.
        world.model_collision.clear();
        assert!(world.model_physics.is_empty());
        let mut physics = Physics::new(&world);
        let mass = crate::weapon_physcannon::MAX_MASS - 5.;
        let how = Convert {
            asleep: false,
            debris: false,
            mass,
        };
        assert!(physics.convert(&world, 0, (Vec3::ZERO, Quat::IDENTITY), how));
        let actual = physics.entity_mass(0).expect("replacement mass");
        let allowed = crate::weapon_physcannon::can_pickup(&physics, 0);
        assert!(
            (actual - mass).abs() < 0.01 && allowed,
            "requested {mass} kg, got {actual} kg, pickup {allowed}"
        );
    }

    /// d2_coast_05's power pole: it stands until the map converts it, then it falls from where the
    /// scene has it.
    #[test]
    fn a_converted_prop_falls_from_where_it_stands() {
        let mut world = convertible_prop();
        let key = world.model_instances[0].asset_key();
        let solid = modkit_core::PhysicsSolid {
            mass: 20.,
            ..Default::default()
        };
        world
            .model_surfaceprops
            .insert(key.clone(), "synthetic".into());
        world.model_physics.insert(key, solid);
        let mut physics = Physics::new(&world);
        assert!(physics.dynamic.is_empty());
        let fixed = physics.entity_colliders[&0].clone();
        assert_eq!(fixed.len(), 2);
        for c in &fixed {
            assert!(physics.npc_collider_contents.contains_key(c));
            assert!(physics.collider_materials.contains_key(c));
        }
        let at = (Vec3::new(100., 200., 300.), Quat::from_rotation_z(1.));
        let how = Convert {
            asleep: false,
            debris: false,
            mass: 50.,
        };
        assert!(physics.convert(&world, 0, at, how));
        for c in fixed {
            assert!(physics.colliders.get(c).is_none());
            assert!(!physics.npc_collider_contents.contains_key(&c));
            assert!(!physics.collider_materials.contains_key(&c));
        }
        assert!(!physics.convert(&world, 0, at, how), "only once");
        assert!((physics.entity_mass(0).unwrap() - 50.).abs() < 0.01);
        let (start, turned) = physics.entity_pose(0).unwrap();
        assert!(start.distance(at.0) < 0.01 && turned.angle_between(at.1) < 0.01);
        // A ray in this tick must see the current rotation before the ordinary refresh.
        let hits = |offset: Vec3| {
            physics
                .impact_ray(start + offset + Vec3::Z * 80., -Vec3::Z, 100.)
                .map(|hit| hit.entity)
        };
        assert_eq!(hits(Vec3::X * 16.), Some(0));
        assert_eq!(hits(turned * Vec3::Y * 14.), None);
        for _ in 0..20 {
            physics.tick(0.015);
        }
        assert!(physics.entity_pose(0).unwrap().0.z < 290.);
    }

    #[test]
    fn conversion_preserves_center_and_inertia_per_kg_through_release() {
        use crate::physics::drives::spin_by;

        for authored in [true, false] {
            let mut world = convertible_prop();
            let key = world.model_instances[0].asset_key();
            if authored {
                world.model_physics.insert(
                    key,
                    modkit_core::PhysicsSolid {
                        mass: 20.,
                        inertia: 1.5,
                        compact_inertia: Some((Vec3::new(3., -4., 12.), Vec3::new(0.1, 0.2, 0.25))),
                        ..Default::default()
                    },
                );
            } else {
                // Three distinct principal moments, with axes tilted in model space.
                let surface = &mut world.model_assets.get_mut(&key).unwrap()[0];
                for v in &mut surface.vertices {
                    v.position =
                        Quat::from_rotation_z(0.4) * (v.position * Vec3::new(0.5, 0.75, 1.));
                }
            }
            let convert = |mass| {
                let mut physics = Physics::new(&world);
                let at = (Vec3::Z * 300., Quat::from_rotation_y(0.6));
                let how = Convert {
                    asleep: false,
                    debris: false,
                    mass,
                };
                assert!(physics.convert(&world, 0, at, how));
                physics
            };
            let reference = convert(0.);
            let original = &reference.bodies[reference.dynamic[&0]];
            let initial = if authored { 20. } else { 10. };
            assert!((original.mass() - initial).abs() < 1e-3);
            let center = original.mass_properties().local_mprops.local_com;
            assert!(center.length() > 0.1);
            let mass = 3.;
            let mut physics = convert(mass);
            let check = |physics: &Physics| {
                let body = &physics.bodies[physics.dynamic[&0]];
                assert!((body.mass() - mass).abs() < 1e-3);
                let props = body.mass_properties().local_mprops;
                assert!(props.local_com.distance(center) < 1e-5);
                // Equal angular impulses per kg must produce the same spin in every direction.
                for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                    let expected = spin_by(original, axis * initial);
                    let actual = spin_by(body, axis * mass);
                    assert!(actual.distance(expected) < expected.length() * 1e-3);
                }
            };
            check(&physics);
            let grab =
                crate::grab::GrabController::attach(&mut physics, 0, Vec3::X, false, None).unwrap();
            physics.tick(modkit_core::movement::TICK);
            assert!(physics.entity_mass(0).unwrap() < mass);
            grab.detach(&mut physics, true);
            check(&physics);
        }
    }
}
