//! Hammer `MotionDisabled` / `EnableMotion` / `DisableMotion` and `damagetoenablemotion` state.

use super::Physics;
use glam::Vec3;
use rapier3d::prelude::{MassProperties, RigidBodyHandle, RigidBodyType};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(in crate::physics) struct MotionState {
    disabled: BTreeSet<usize>,
    enable_on_physcannon: BTreeSet<usize>,
    damage_to_enable: BTreeMap<usize, f32>,
}

impl MotionState {
    pub(super) fn register(
        &mut self,
        id: usize,
        disabled: bool,
        enable_on_physcannon: bool,
        damage_to_enable: f32,
    ) {
        if disabled {
            self.disabled.insert(id);
        } else {
            self.disabled.remove(&id);
        }
        if enable_on_physcannon {
            self.enable_on_physcannon.insert(id);
        } else {
            self.enable_on_physcannon.remove(&id);
        }
        if disabled && damage_to_enable > 0. {
            self.damage_to_enable.insert(id, damage_to_enable);
        } else {
            self.damage_to_enable.remove(&id);
        }
    }

    pub(super) fn remove(&mut self, id: usize) {
        self.disabled.remove(&id);
        self.enable_on_physcannon.remove(&id);
        self.damage_to_enable.remove(&id);
    }
}

impl Physics {
    /// IPhysicsObject::SetVelocity: world units/s and rad/s; the body wakes.
    pub(crate) fn launch_body(&mut self, body: RigidBodyHandle, velocity: Vec3, spin: Vec3) {
        if let Some(b) = self.bodies.get_mut(body) {
            b.set_linvel(super::vector(velocity), true);
            b.set_angvel(spin, true);
        }
    }
    pub(crate) fn register_motion(
        &mut self,
        id: usize,
        disabled: bool,
        enable_on_physcannon: bool,
        damage_to_enable: f32,
    ) {
        self.motion
            .register(id, disabled, enable_on_physcannon, damage_to_enable);
    }

    /// Removes per-entity motion metadata when `handle`'s entity is cleaned up.
    pub(super) fn remove_motion_by_handle(&mut self, handle: RigidBodyHandle) {
        if let Some(id) = self
            .dynamic
            .iter()
            .find(|(_, &h)| h == handle)
            .map(|(&id, _)| id)
        {
            self.motion.remove(id);
        }
    }

    pub fn is_motion_disabled(&self, id: usize) -> bool {
        self.motion.disabled.contains(&id)
    }

    pub fn can_enable_on_physcannon(&self, id: usize) -> bool {
        self.motion.enable_on_physcannon.contains(&id)
    }

    pub fn has_damage_to_enable_motion(&self, id: usize) -> bool {
        self.is_motion_disabled(id) && self.motion.damage_to_enable.contains_key(&id)
    }

    /// Authored mass (kg) even while the body is temporarily `RigidBodyType::Fixed`
    /// (`body.mass()` returns 0 for Fixed bodies).
    pub fn authored_mass(&self, id: usize) -> Option<f32> {
        let body = self.bodies.get(*self.dynamic.get(&id)?)?;
        let local = body.mass_properties().local_mprops;
        if local.inv_mass > 0. {
            Some(local.mass())
        } else {
            let mass = body.mass();
            (mass > 0.).then_some(mass)
        }
    }

    /// IPhysicsObject::SetMass on an entity's body: the inertia goes with the mass. False when
    /// the entity has no body.
    pub(crate) fn set_entity_mass(&mut self, id: usize, mass: f32) -> bool {
        let Some(&handle) = self.dynamic.get(&id) else {
            return false;
        };
        let Some(body) = self.bodies.get_mut(handle) else {
            return false;
        };
        let props = body.mass_properties().local_mprops;
        let scale = mass / props.mass().max(1e-6);
        let changed = MassProperties::with_principal_inertia_frame(
            props.local_com,
            mass,
            props.principal_inertia() * scale,
            props.principal_inertia_local_frame,
        );
        // The colliders carry no density: their mass is the authored additional mass.
        body.set_additional_mass_properties(changed, true);
        body.recompute_mass_properties_from_colliders(&self.colliders);
        self.drag_geometry.remove(&handle);
        true
    }

    /// Moves a body's velocity toward `velocity` (units/s) by `share`.
    pub(crate) fn blend_velocity(&mut self, body: RigidBodyHandle, velocity: Vec3, share: f32) {
        if let Some(body) = self.bodies.get_mut(body).filter(|b| b.is_dynamic()) {
            let blended = (velocity * super::SCALE).lerp(body.linvel(), 1. - share);
            body.set_linvel(blended, true);
        }
    }

    /// Switches a motion-disabled body from `Fixed` to `Dynamic` and wakes it (`EnableMotion`).
    /// Returns `true` if the body transitioned from disabled to enabled.
    pub fn enable_motion(&mut self, id: usize) -> bool {
        if !self.motion.disabled.contains(&id) {
            return false;
        }
        let Some(&handle) = self.dynamic.get(&id) else {
            return false;
        };
        let Some(body) = self.bodies.get_mut(handle) else {
            return false;
        };
        self.motion.disabled.remove(&id);
        self.motion.damage_to_enable.remove(&id);
        body.set_body_type(RigidBodyType::Dynamic, true);
        body.recompute_mass_properties_from_colliders(&self.colliders);
        body.wake_up(true);
        true
    }

    /// Takes an entity's body out of the simulation (hidden, killed or non-solid) or puts it
    /// back, with its constraints: a joint works only while both its bodies are enabled.
    /// Rapier 0.36 tracks that per body: it re-enables a joint whenever either body is
    /// processed as enabled, even though the other is still disabled. A joint between the
    /// (fixed) world and a disabled prop then reaches the solver with nothing to move, which
    /// panics there.
    pub(super) fn set_body_enabled(&mut self, handle: RigidBodyHandle, enabled: bool) {
        if self
            .bodies
            .get(handle)
            .is_none_or(|body| body.is_enabled() == enabled)
        {
            return;
        }
        self.bodies[handle].set_enabled(enabled);
        let joints: Vec<_> = self
            .impulses
            .attached_joints(handle)
            .map(|(a, b, joint, _)| (joint, if a == handle { b } else { a }))
            .collect();
        for (joint, other) in joints {
            let both = enabled && self.bodies.get(other).is_some_and(|b| b.is_enabled());
            if let Some(joint) = self.impulses.get_mut(joint, false) {
                joint.data.set_enabled(both);
            }
        }
    }

    /// Freezes a dynamic body in place as `Fixed` (`DisableMotion`).
    pub fn disable_motion(&mut self, id: usize) -> bool {
        let Some(&handle) = self.dynamic.get(&id) else {
            return false;
        };
        let Some(body) = self.bodies.get_mut(handle) else {
            return false;
        };
        self.motion.disabled.insert(id);
        body.set_linvel(glam::Vec3::ZERO, false);
        body.set_angvel(glam::Vec3::ZERO, false);
        body.set_body_type(RigidBodyType::Fixed, false);
        true
    }

    /// Enables motion if `id` is motion-disabled with `damagetoenablemotion <= damage`.
    pub fn enable_motion_on_damage(&mut self, id: usize, damage: f32) -> bool {
        if !self.is_motion_disabled(id) {
            return false;
        }
        let Some(&threshold) = self.motion.damage_to_enable.get(&id) else {
            return false;
        };
        if threshold > 0. && damage >= threshold {
            self.enable_motion(id)
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::{BrushModel, Entity, ModelInstance, PhysicsSolid, Surface, Vertex, World};

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        }
    }

    fn vertex(p: [f32; 3]) -> Vertex {
        Vertex {
            position: glam::Vec3::from_array(p),
            uv: glam::Vec2::ZERO,
            color: [255; 4],
            light_uv: glam::Vec2::ZERO,
            skin: None,
            normal: glam::Vec3::Z,
        }
    }

    fn prop_world(spawnflags: &str, damage_to_enable: &str) -> World {
        let mut props = vec![
            ("classname", "prop_physics"),
            ("model", "models/box.mdl"),
            ("spawnflags", spawnflags),
        ];
        if !damage_to_enable.is_empty() {
            props.push(("damagetoenablemotion", damage_to_enable));
        }
        let mut world = World {
            entities: vec![entity(&props)],
            model_instances: vec![ModelInstance {
                background: false,
                entity: Some(0),
                kind: "prop_physics".into(),
                model: "models/box.mdl".into(),
                origin: glam::Vec3::new(0., 0., 100.),
                angles: glam::Vec3::ZERO,
                skin: 0,
                body: 0,
                scale: 1.,
                solid: true,
                solid_mode: None,
                look: String::new(),
            }],
            ..Default::default()
        };
        world.model_assets.insert(
            "models/box.mdl#0".into(),
            vec![Surface {
                background: false,
                material: "wood".into(),
                vertices: [
                    [-8., -8., -8.],
                    [8., -8., -8.],
                    [8., 8., -8.],
                    [-8., 8., -8.],
                    [-8., -8., 8.],
                    [8., -8., 8.],
                    [8., 8., 8.],
                    [-8., 8., 8.],
                ]
                .into_iter()
                .map(vertex)
                .collect(),
                indices: vec![
                    0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6, 0, 4, 5, 0, 5, 1, 2, 6, 7, 2, 7, 3,
                ],
                lightmap: None,
                flex_source: None,
            }],
        );
        world.model_physics.insert(
            "models/box.mdl#0".into(),
            PhysicsSolid {
                mass: 20.,
                surfaceprop: "wood".into(),
                ..Default::default()
            },
        );
        world
    }

    #[test]
    fn motion_disabled_prop_preserves_authored_mass_and_toggles_with_enable_disable() {
        let world = prop_world("72", "");
        let mut physics = Physics::new(&world);
        assert!(physics.is_motion_disabled(0));
        assert!(physics.can_enable_on_physcannon(0));
        assert_eq!(physics.authored_mass(0), Some(20.));
        assert!(!physics.bodies[physics.dynamic[&0]].is_dynamic());

        // Fixed body does not fall under gravity.
        for _ in 0..10 {
            physics.tick(0.015);
        }
        assert!((physics.entity_pose(0).unwrap().0.z - 100.).abs() < 0.01);

        assert!(physics.enable_motion(0));
        assert!(!physics.is_motion_disabled(0));
        assert!(physics.bodies[physics.dynamic[&0]].is_dynamic());
        for _ in 0..15 {
            physics.tick(0.015);
        }
        assert!(physics.entity_pose(0).unwrap().0.z < 95.);

        assert!(physics.disable_motion(0));
        assert!(physics.is_motion_disabled(0));
        assert!(!physics.bodies[physics.dynamic[&0]].is_dynamic());
    }

    #[test]
    fn damage_to_enable_motion_wakes_prop_only_when_threshold_met() {
        let world = prop_world("8", "5");
        let mut physics = Physics::new(&world);
        assert!(physics.is_motion_disabled(0));
        assert!(physics.has_damage_to_enable_motion(0));
        assert!(!physics.enable_motion_on_damage(0, 4.9));
        assert!(physics.is_motion_disabled(0));
        assert!(physics.enable_motion_on_damage(0, 5.));
        assert!(!physics.is_motion_disabled(0));
        assert!(!physics.has_damage_to_enable_motion(0));
        assert!(physics.bodies[physics.dynamic[&0]].is_dynamic());
    }

    #[test]
    fn physbox_motion_disabled_and_enable_on_physcannon_work() {
        let mut world = World {
            entities: vec![entity(&[
                ("classname", "func_physbox"),
                ("model", "*1"),
                ("origin", "0 0 80"),
                ("spawnflags", "163840"), // 0x8000 | 0x20000
            ])],
            brush_models: vec![BrushModel {
                id: 1,
                surfaces: Vec::new(),
                brushes: vec![super::super::tests::bounds_brush(
                    glam::Vec3::splat(-8.),
                    glam::Vec3::splat(8.),
                )],
                mins: glam::Vec3::splat(-8.),
                maxs: glam::Vec3::splat(8.),
            }],
            ..Default::default()
        };
        world.brush_model_physics.insert(
            1,
            PhysicsSolid {
                mass: 30.,
                surfaceprop: "wood".into(),
                ..Default::default()
            },
        );
        let mut physics = Physics::new(&world);
        assert!(physics.is_motion_disabled(0));
        assert!(physics.can_enable_on_physcannon(0));
        assert!((physics.authored_mass(0).unwrap() - 30.).abs() < 1e-4);
        assert!(physics.enable_motion(0));
        assert!(physics.bodies[physics.dynamic[&0]].is_dynamic());
    }
}
