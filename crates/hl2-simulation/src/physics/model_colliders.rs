//! Shared contact parameters for map and runtime model colliders.
use modkit_core::{ModelInstance, SurfaceMaterial, World};
use rapier3d::prelude::{
    CoefficientCombineRule, ColliderBuilder, Pose, RigidBodyHandle, SharedShape,
};

pub(super) fn prevent_prop_pickup(world: &World, id: usize) -> bool {
    world
        .entities
        .get(id)
        .and_then(|entity| entity.get("spawnflags"))
        .and_then(|value| value.trim().parse::<u32>().ok())
        .is_some_and(|flags| flags & 0x200 != 0)
}

/// A model instance's spawnflags, whether it is a physical pickup and whether it moves.
/// prop_physics spawnflags: 1 start asleep, 8 motion disabled (static until EnableMotion, which
/// is not implemented). CItem::Spawn and CBaseCombatWeapon::FallInit use bit 1 for a constrained
/// start.
pub(super) fn prop_motion(
    world: &World,
    instance: &modkit_core::ModelInstance,
) -> (u32, bool, bool) {
    let prop_flags = instance
        .entity
        .and_then(|id| world.entities.get(id))
        .and_then(|e| e.get("spawnflags"))
        .and_then(|f| f.parse::<u32>().ok())
        .unwrap_or(0);
    let pickup = source_assets::models::physical_pickup(&instance.kind);
    let dynamic = if pickup {
        prop_flags & 1 == 0
    } else {
        (instance.kind.starts_with("prop_physics") || instance.kind == "item_item_crate")
            && prop_flags & 8 == 0
    };
    (prop_flags, pickup, dynamic)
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
    let (instance, static_index, prop_flags, pickup, surfaceprop) = instance_meta;
    let entity = instance.entity;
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
        if instance.kind.starts_with("npc_") {
            physics.colliders[c].set_collision_groups(super::and_groups(
                super::NPC_GROUP,
                rapier3d::geometry::Group::ALL,
            ));
        } else if pickup {
            physics.colliders[c].set_collision_groups(super::WEAPON_GROUPS);
        } else if body.is_some() && prop_flags & 4 != 0 {
            physics.colliders[c].set_collision_groups(super::DEBRIS_GROUPS);
        }
        physics.npc_collider_contents.insert(
            c,
            if instance.kind.starts_with("npc_") {
                super::CONTENTS_MONSTER
            } else {
                1
            },
        );
    }
}
