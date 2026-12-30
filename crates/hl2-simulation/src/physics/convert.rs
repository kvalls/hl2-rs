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
        for collider in self.entity_colliders.remove(&id).unwrap_or_default() {
            self.colliders.remove(
                collider,
                &mut self.islands,
                &mut self.bodies,
                &mut self.soft,
                true,
            );
        }
        self.changed_entity_colliders
            .retain(|c| self.colliders.contains(*c));
        self.followers.remove(&id);
        let object = ModelInstance {
            kind: "prop_physics".into(),
            solid: true,
            origin,
            ..instance.clone()
        };
        self.add_spawned_instance(world, &object);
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
            let props = body.mass_properties().local_mprops;
            let scale = how.mass / props.mass().max(1e-6);
            let heavier = rapier3d::prelude::MassProperties::with_principal_inertia_frame(
                props.local_com,
                how.mass,
                props.principal_inertia() * scale,
                props.principal_inertia_local_frame,
            );
            body.set_additional_mass_properties(heavier, true);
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

    /// d2_coast_05's power pole: it stands until the map converts it, then it falls from where the
    /// scene has it.
    #[test]
    fn a_converted_prop_falls_from_where_it_stands() {
        let mut world = native_prop_world();
        world.model_instances[0].kind = "prop_dynamic".into();
        world.model_instances[0].entity = Some(0);
        world.entities.push(modkit_core::Entity {
            properties: vec![("classname".into(), "prop_dynamic".into())],
        });
        let key = world.model_instances[0].asset_key();
        let solid = modkit_core::PhysicsSolid {
            mass: 20.,
            ..Default::default()
        };
        world.model_physics.insert(key, solid);
        let mut physics = Physics::new(&world);
        assert!(physics.dynamic.is_empty());
        let at = (Vec3::new(100., 200., 300.), Quat::from_rotation_z(1.));
        let how = Convert {
            asleep: false,
            debris: false,
            mass: 50.,
        };
        assert!(physics.convert(&world, 0, at, how));
        assert!(!physics.convert(&world, 0, at, how), "only once");
        assert!((physics.entity_mass(0).unwrap() - 50.).abs() < 0.01);
        let (start, turned) = physics.entity_pose(0).unwrap();
        assert!(start.distance(at.0) < 0.01 && turned.angle_between(at.1) < 0.01);
        for _ in 0..20 {
            physics.tick(0.015);
        }
        assert!(physics.entity_pose(0).unwrap().0.z < 290.);
    }
}
