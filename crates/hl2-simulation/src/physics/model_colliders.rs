//! Shared contact parameters for map and runtime model colliders.
use super::motion::{self, Hold};
use modkit_core::{ModelInstance, PhysicsSolid, SurfaceMaterial, World};
use rapier3d::prelude::{
    CoefficientCombineRule, ColliderBuilder, MassProperties, Pose, RigidBodyHandle, SharedShape,
};

const SF_PHYSPROP_START_ASLEEP: u32 = 0x1;

pub(super) struct PropMotion {
    pub flags: u32,
    pub pickup: bool,
    pub has_body: bool,
    /// What holds it when its motion starts off.
    pub hold: Option<Hold>,
}

/// A vehicle the player moves through, but +USE and shots meet.
pub(super) fn passes_player(world: &World, instance: &ModelInstance) -> bool {
    let entity = instance.entity.and_then(|id| world.entities.get(id));
    entity.is_some_and(crate::entities::vehicles::passes_player)
}

pub(super) fn prevent_prop_pickup(world: &World, id: usize) -> bool {
    world
        .entities
        .get(id)
        .and_then(|entity| entity.get("spawnflags"))
        .and_then(|value| value.trim().parse::<u32>().ok())
        .is_some_and(|flags| flags & 0x200 != 0)
}

/// A model instance's spawnflags, pickup kind, body ownership, and initial motion state.
/// `prop_physics` spawnflags: 1 start asleep; [`Hold`] reads those about its motion.
/// `CItem::Spawn` and `CBaseCombatWeapon::FallInit` use bit 1 for a constrained start; an item
/// whose model has no physics stands still.
pub(super) fn prop_motion(world: &World, instance: &ModelInstance) -> PropMotion {
    let flags = instance
        .entity
        .and_then(|id| world.entities.get(id))
        .and_then(|e| e.get("spawnflags"))
        .and_then(|f| f.trim().parse::<u32>().ok())
        .unwrap_or(0);
    let pickup = source_assets::models::physical_pickup(&instance.kind);
    if pickup {
        return PropMotion {
            flags,
            pickup: true,
            has_body: flags & SF_PHYSPROP_START_ASLEEP == 0
                && !crate::item_floor::stands(world, instance),
            hold: None,
        };
    }
    let has_body = modkit_core::moves_by_physics(&instance.kind);
    if !has_body {
        return PropMotion {
            flags,
            pickup: false,
            has_body: false,
            hold: None,
        };
    }
    let entity = instance.entity.and_then(|id| world.entities.get(id));
    PropMotion {
        flags,
        pickup: false,
        has_body: true,
        hold: entity.and_then(Hold::of),
    }
}

/// Creates and registers a `prop_physics*` / `item_item_crate` / pickup rigid body.
pub(super) fn insert_prop_body(
    physics: &mut super::Physics,
    world: &World,
    entity: Option<usize>,
    motion: &PropMotion,
    solid: Option<&PhysicsSolid>,
    masses: Option<&MassProperties>,
    position: Pose,
) -> Option<RigidBodyHandle> {
    if !motion.has_body {
        return None;
    }
    let (linear_damping, angular_damping) =
        solid.map_or((0.05, 0.1), |s| (s.damping, s.rotdamping));
    let builder = motion::builder(motion.hold)
        .sleeping(!motion.pickup && motion.flags & SF_PHYSPROP_START_ASLEEP != 0)
        .additional_mass_properties(masses.copied().unwrap_or_default())
        .pose(position)
        .linear_damping(linear_damping)
        .angular_damping(angular_damping);
    let body = physics.bodies.insert(builder);
    if let Some(id) = entity {
        physics.add_object(id, body, motion.hold);
        if !motion.pickup && prevent_prop_pickup(world, id) {
            physics.no_pickup.insert(id);
        }
        if !motion.pickup && motion.flags & super::ALWAYS_PICK_UP != 0 {
            physics.always_pickup.insert(id);
        }
    }
    if let Some(solid) = solid {
        physics.note_drag(body, solid);
    }
    Some(body)
}

impl super::Physics {
    /// Publish only the last batch, preserving any earlier pending poses.
    pub(super) fn refresh_queries_from(&mut self, first: usize) {
        if first == self.changed_entity_colliders.len() {
            return;
        }
        let mut changed = std::mem::take(&mut self.changed_entity_colliders);
        self.set_query_bounds(&changed[first..]);
        self.world_sides.untouched.note_moved(&changed[first..]);
        changed.truncate(first);
        self.changed_entity_colliders = changed;
    }

    /// Puts the colliders of static prop `index` of `World::model_instances` in or takes them
    /// out, for a map whose static props changed while it runs. Queries see new ones after the
    /// next `refresh_entity_queries`.
    pub fn set_static_prop(&mut self, world: &modkit_core::World, index: usize, present: bool) {
        let own = self.static_prop_colliders.iter();
        let own: Vec<_> = own.filter(|(_, i)| **i == index).map(|(c, _)| *c).collect();
        let boxes = own.iter().filter_map(|&c| self.colliders.get(c));
        let boxes: Vec<_> = boxes.map(|c| c.compute_aabb()).collect();
        for collider in own {
            self.static_prop_colliders.remove(&collider);
            self.forget_fixed_collider(collider);
        }
        self.wake_bodies_at(&boxes);
        if present {
            let start = self.changed_entity_colliders.len();
            let instance = &world.model_instances[index];
            let key = (Some(start), Some(index));
            self.add_model_instance(world, instance, &mut Default::default(), key);
        }
    }
}

pub(super) fn apply_surface(
    builder: ColliderBuilder,
    material: Option<&SurfaceMaterial>,
) -> ColliderBuilder {
    match material {
        // VPhysics multiplies the materials' coefficients. Rapier restitution
        // applies the adapter's elasticity correction before combining.
        Some(material) => builder
            .friction(material.friction)
            .restitution(super::restitution(material))
            .friction_combine_rule(CoefficientCombineRule::Multiply)
            .restitution_combine_rule(CoefficientCombineRule::Multiply),
        None => builder,
    }
}

pub(super) fn prop_collider(
    shape: SharedShape,
    material: Option<&SurfaceMaterial>,
    entity: Option<usize>,
) -> ColliderBuilder {
    let base = ColliderBuilder::new(shape)
        .friction(0.7)
        .restitution(0.05)
        .user_data(entity.map_or(0, |id| id as u128 + 1));
    apply_surface(base, material)
}

#[allow(clippy::type_complexity)]
pub(super) fn insert_model_colliders(
    physics: &mut super::Physics,
    world: &World,
    instance_meta: (&ModelInstance, Option<usize>, u32, bool, Option<&str>),
    (shapes, material, masses, body, position, query_start): (
        &[SharedShape],
        Option<&SurfaceMaterial>,
        Option<&rapier3d::dynamics::MassProperties>,
        Option<RigidBodyHandle>,
        Pose,
        Option<usize>,
    ),
) {
    let (instance, static_index, prop_flags, passes_player, surfaceprop) = instance_meta;
    let entity = instance.entity;
    let contents = super::sight::contents(world, instance);
    if let Some(body) = body {
        physics.record_body_density(body, material);
    }
    for shape in shapes {
        let collider = prop_collider(shape.clone(), material, entity);
        let c = match body {
            Some(body) => {
                // Authored bodies carry their mass on the body; pieces add none.
                let collider = match masses {
                    Some(_) => collider.density(0.),
                    None => collider.mass(10.),
                }
                .contact_skin(super::VPHYSICS_CONTACT_MARGIN * super::SCALE)
                .active_hooks(rapier3d::pipeline::ActiveHooks::MODIFY_SOLVER_CONTACTS);
                physics
                    .colliders
                    .insert_with_parent(collider, body, &mut physics.bodies)
            }
            None => physics.colliders.insert(collider.position(position)),
        };
        if let Some(id) = entity {
            physics.entity_colliders.entry(id).or_default().push(c);
        }
        if let Some(prop_index) = static_index {
            physics.static_prop_colliders.insert(c, prop_index);
        }
        if query_start.is_some() {
            physics.changed_entity_colliders.push(c);
        }
        if let Some(name) = surfaceprop {
            physics.collider_materials.insert(c, name.to_owned());
        }
        if modkit_core::is_actor_class(&instance.kind) {
            physics.colliders[c].set_collision_groups(super::and_groups(
                super::NPC_GROUP,
                rapier3d::geometry::Group::ALL,
            ));
        } else if passes_player {
            physics.colliders[c].set_collision_groups(super::WEAPON_GROUPS);
        } else if body.is_some() && prop_flags & 4 != 0 {
            physics.colliders[c].set_collision_groups(super::DEBRIS_GROUPS);
        }
        physics.npc_collider_contents.insert(c, contents);
    }
    physics.note_sight(world, instance);
}
