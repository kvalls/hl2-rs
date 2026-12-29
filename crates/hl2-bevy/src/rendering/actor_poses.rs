//! One composed skeleton per actor, rig and pose. The renderer and the eyes share it instead of
//! composing the same skeleton twice in a frame, or again in a later frame whose pose has not
//! changed (backlog O6).
use bevy::prelude::Resource;
use glam::Mat4;
use modkit_core::animation::Rig;
use std::{collections::HashMap, sync::Arc};

/// What decides an entity's pose: its clip, the sampled animation time and its gesture layers
/// (`Scene::pose_signature`, which also changes with every ragdoll frame). Equal stamps give
/// equal poses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoseStamp {
    pub clip: String,
    pub key: u32,
    pub layers: u64,
    /// The base sequence time drawn (`f32` bits): between the last two ticks when blended.
    pub time: u32,
}

/// The stamp of entity `id`'s pose on `rig` as drawn this frame (its sequence time blended
/// across the tick with `blend`); `None` when it is not posed: hidden or killed without a
/// ragdoll, or a clip the rig lacks.
pub fn entity_stamp(
    game: &crate::gameplay::Gameplay,
    rig: &Rig,
    id: usize,
    blend: Option<&crate::tick_blend::TickBlend>,
) -> Option<PoseStamp> {
    let state = game.scene.states.get(id)?;
    let ragdoll = game.scene.ragdoll_matrices.contains_key(&id);
    if (!state.visible || state.killed) && !ragdoll {
        return None;
    }
    let clip = state.animation.as_str();
    let (key, time) = if ragdoll {
        // A body's pose comes from its solids: a new one per ragdoll frame (`pose_signature`),
        // and in every drawn frame while it moves.
        (blend.map_or(0, |b| b.body_key(&game.scene, id)), 0.)
    } else {
        let time = crate::tick_blend::drawn_sequence_time(game, blend, id);
        (super::sample_key(rig.clips.get(clip)?, time), time)
    };
    Some(PoseStamp {
        clip: clip.to_owned(),
        key,
        layers: game.scene.pose_signature(id),
        time: time.to_bits(),
    })
}

/// One actor's composed skeleton on one rig, with the stamp it was composed for.
struct HeldPose {
    rig: String,
    stamp: PoseStamp,
    matrices: Arc<Vec<Mat4>>,
}

/// The latest composed skeleton per actor and rig, cleared when the map changes.
#[derive(Resource, Default)]
pub struct ActorPoses {
    map: String,
    poses: HashMap<usize, Vec<HeldPose>>,
    /// Skeletons composed and reused since the start (report and tests).
    pub composed: u64,
    pub reused: u64,
}

impl ActorPoses {
    pub(crate) fn held(&self, map: &str, id: usize, key: &str) -> Option<Arc<Vec<Mat4>>> {
        self.holding(map, id, key).map(|p| p.matrices.clone())
    }
    /// `held` when it is the pose of `stamp`: the one drawn this frame.
    pub(super) fn held_at(
        &self,
        map: &str,
        id: usize,
        key: &str,
        stamp: &PoseStamp,
    ) -> Option<Arc<Vec<Mat4>>> {
        let held = self.holding(map, id, key)?;
        (held.stamp == *stamp).then(|| held.matrices.clone())
    }
    fn holding(&self, map: &str, id: usize, key: &str) -> Option<&HeldPose> {
        if self.map != map {
            return None;
        }
        self.poses.get(&id)?.iter().find(|p| p.rig == key)
    }
    /// Entity `id`'s skeleton on the rig named `rig_key` for `stamp`, composed only when no
    /// skeleton with this stamp is held.
    pub fn pose(
        &mut self,
        (game, blend): (
            &crate::gameplay::Gameplay,
            Option<&crate::tick_blend::TickBlend>,
        ),
        (rig_key, rig): (&str, &Rig),
        id: usize,
        stamp: &PoseStamp,
    ) -> Arc<Vec<Mat4>> {
        if self.map != game.world.name {
            self.poses.clear();
            self.map.clone_from(&game.world.name);
        }
        let entries = self.poses.entry(id).or_default();
        if let Some(held) = entries.iter().find(|held| held.rig == rig_key)
            && held.stamp == *stamp
        {
            self.reused += 1;
            return held.matrices.clone();
        }
        self.composed += 1;
        let time = f32::from_bits(stamp.time);
        let matrices = blend
            .and_then(|b| b.body(&game.scene, id))
            .unwrap_or_else(|| game.scene.actor_matrices_at(rig, id, time));
        let matrices = Arc::new(matrices);
        match entries.iter_mut().find(|held| held.rig == rig_key) {
            Some(held) => (held.stamp, held.matrices) = (stamp.clone(), matrices.clone()),
            None => entries.push(HeldPose {
                rig: rig_key.to_owned(),
                stamp: stamp.clone(),
                matrices: matrices.clone(),
            }),
        }
        matrices
    }
}

#[cfg(test)]
mod tests {
    use super::{ActorPoses, PoseStamp};
    use modkit_core::{World, animation::Rig};

    fn stamp(key: u32) -> PoseStamp {
        PoseStamp {
            clip: "idle".into(),
            key,
            layers: 0,
            time: 0,
        }
    }

    #[test]
    fn a_pose_is_composed_once_per_stamp_rig_and_map() {
        let world = World {
            name: "d1_trainstation_02".into(),
            ..Default::default()
        };
        let mut game = crate::gameplay::Gameplay::synthetic(world);
        let rig = Rig::default();
        let mut poses = ActorPoses::default();
        let first = poses.pose((&game, None), ("citizen", &rig), 7, &stamp(1));
        let again = poses.pose((&game, None), ("citizen", &rig), 7, &stamp(1));
        assert!(std::sync::Arc::ptr_eq(&first, &again));
        assert_eq!((poses.composed, poses.reused), (1, 1));
        poses.pose((&game, None), ("citizen", &rig), 7, &stamp(2));
        poses.pose((&game, None), ("citizen_head", &rig), 7, &stamp(2));
        poses.pose((&game, None), ("citizen", &rig), 8, &stamp(2));
        assert_eq!((poses.composed, poses.reused), (4, 1));
        std::sync::Arc::make_mut(&mut game.world).name = "d1_trainstation_03".into();
        poses.pose((&game, None), ("citizen", &rig), 7, &stamp(2));
        assert_eq!(
            (poses.composed, poses.reused),
            (5, 1),
            "a map change clears"
        );
    }
}
