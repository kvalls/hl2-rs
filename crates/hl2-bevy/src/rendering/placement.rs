//! Moves entity roots to their simulated poses and shows or hides them.
use super::{NpcWeaponDraw, SourceEntity, actor_poses, entity_transform};
use bevy::prelude::{Entity, Query, Transform, Visibility, Without};

/// The entity roots [`place_entities`] moves.
pub(super) type EntityPlacements<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static SourceEntity,
        &'static mut Transform,
        &'static mut Visibility,
        Option<&'static NpcWeaponDraw>,
    ),
    Without<crate::gpu_skinning::Joint>,
>;

/// Places every root; those shown that hang on an attachment go into `hung` for
/// [`place_on_skeletons`], once their parents are posed.
pub(super) fn place_entities(
    entities: &mut EntityPlacements,
    game: &crate::gameplay::Gameplay,
    sim: &crate::simulation::Simulation,
    blend: Option<&crate::tick_blend::TickBlend>,
    hung: &mut Vec<Entity>,
) {
    hung.clear();
    let time = crate::tick_blend::drawn_time(game, blend);
    for (entity, owner, mut transform, mut visibility, weapon) in entities {
        // Physics props and brush movers blend across the tick like retail's.
        let Some((origin, rotation)) = crate::tick_blend::drawn_pose(game, sim, blend, owner.0)
        else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let mut pose = entity_transform(origin, rotation);
        if let Some(scale) = game.scene.prop_scale(owner.0, time) {
            // Local axes as `source_to_bevy` names them.
            pose.scale = bevy::math::Vec3::new(scale.x, scale.z, scale.y);
        }
        if *transform != pose {
            *transform = pose;
        }
        let visible = if draw_hidden(game, owner.0, weapon) {
            Visibility::Hidden
        } else {
            let parent = &game.scene.states[owner.0].parent;
            if weapon.is_none() && parent.as_ref().is_some_and(|p| p.attachment.is_some()) {
                hung.push(entity);
            }
            Visibility::Inherited
        };
        if *visibility != visible {
            *visibility = visible;
        }
    }
}

/// What hangs on an attachment of a model (Barney's helmet on his head) moves onto the skeleton
/// that is drawn. Its own blend between two ticks drifts from it: the skeleton has the newest
/// gestures and turns of the head, and the height of a stair. A parent that is not drawn has no
/// skeleton of this frame, and the child stays where its entity is.
pub(super) fn place_on_skeletons(
    entities: &mut EntityPlacements,
    (game, sim): (&crate::gameplay::Gameplay, &crate::simulation::Simulation),
    blend: Option<&crate::tick_blend::TickBlend>,
    poses: &actor_poses::ActorPoses,
    hung: &[Entity],
) {
    for entity in hung {
        let Ok((_, owner, mut transform, ..)) = entities.get_mut(*entity) else {
            continue;
        };
        if let Some((origin, rotation)) = drawn_hung_pose((game, sim), blend, poses, owner.0) {
            let mut pose = entity_transform(origin, rotation);
            pose.scale = transform.scale;
            if *transform != pose {
                *transform = pose;
            }
        }
    }
}

fn drawn_hung_pose(
    (game, sim): (&crate::gameplay::Gameplay, &crate::simulation::Simulation),
    blend: Option<&crate::tick_blend::TickBlend>,
    poses: &actor_poses::ActorPoses,
    id: usize,
) -> Option<(glam::Vec3, glam::Quat)> {
    let parent = game.scene.states.get(id)?.parent.as_ref()?.entity;
    let instance = (game.world.model_instances.iter()).find(|i| i.entity == Some(parent))?;
    let key = instance.asset_key();
    let rig = game.world.rigs.get(&key)?;
    let stamp = actor_poses::entity_stamp(game, rig, parent, blend)?;
    let matrices = poses.held_at(&game.world.name, parent, &key, &stamp)?;
    let root = crate::tick_blend::drawn_pose(game, sim, blend, parent)?;
    (game.scene).hung_pose(id, (rig, instance.scale), root, &matrices)
}

/// Whether an entity's draw is hidden this frame: its entity is hidden or killed, or it
/// is an NPC weapon its owner does not hold now.
pub(crate) fn draw_hidden(
    game: &crate::gameplay::Gameplay,
    id: usize,
    weapon: Option<&NpcWeaponDraw>,
) -> bool {
    let Some(s) = game.scene.states.get(id) else {
        return true;
    };
    // A ragdolled NPC stays drawn (its bone-merged weapon does not).
    let ragdoll = game.scene.ragdoll_matrices.contains_key(&id);
    !s.is_visible() && !(ragdoll && weapon.is_none())
        || ragdoll && weapon.is_some()
        || weapon.is_some_and(|w| {
            game.ai
                .weapon_world_model(id)
                .is_none_or(|m| w.0.strip_suffix("#0") != Some(m.as_str()))
        })
}
