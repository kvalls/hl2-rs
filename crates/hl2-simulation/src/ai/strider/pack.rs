//! The striders of a map, for the stage that walks them (`ai::runtime::striders`).

use super::{posture::Posture, Strider, CLASS};
use crate::ai::base_helicopter;
use modkit_core::animation::Rig;
use modkit_core::World;
use std::collections::BTreeMap;

/// What they take from the map.
pub const INPUTS: &[&str] = &[
    "crouch",
    "crouchinstantly",
    "stand",
    "setheight",
    "settargetpath",
    "cleartargetpath",
    "disableminigun",
    "enableminigun",
    "setminiguntime",
    "stopshootingminigunforseconds",
];
const POSES: [&str; 3] = ["body_height", "miniGunYaw", "miniGunPitch"];

#[derive(Clone, Debug, Default)]
pub struct Pack {
    pub walkers: BTreeMap<usize, Strider>,
    /// Reused across ticks while the animation pass reads poses from the restored pack.
    pub(in crate::ai) active: Vec<usize>,
    /// What the map told them since their last tick: (strider, input, parameter).
    pub inputs: Vec<(usize, String, String)>,
    /// How many of the world's entities it has looked at: more come at runtime.
    known: usize,
}

impl Pack {
    /// Takes in the world's striders it does not know yet; true when there were any.
    pub fn scan(&mut self, world: &World) -> bool {
        let strider = |_, e: &modkit_core::Entity| (e.class() == CLASS).then(|| Strider::new(0.));
        let found = base_helicopter::newcomers(&mut self.known, world, strider);
        let any = !found.is_empty();
        self.walkers.extend(found);
        any
    }

    /// ScheduledFollowPath: the striders of this targetname take the path that starts at the
    /// path_corner `path`. False when there is none of that name.
    pub fn follow(&mut self, world: &World, name: &str, path: &str) -> bool {
        let mut any = false;
        for (&id, strider) in &mut self.walkers {
            let targetname = world.entities[id].get("targetname");
            if targetname.is_some_and(|n| n.eq_ignore_ascii_case(name)) {
                (strider.path, strider.walk) = (Some(path.to_owned()), None);
                any = true;
            }
        }
        any
    }

    /// Writes how high its body hangs and where its gun points over the model's normalized pose
    /// parameters.
    pub fn pose(&self, id: usize, rig: &Rig, params: &mut [f32]) {
        for (name, value) in POSES
            .into_iter()
            .zip(self.pose_values(id).unwrap_or_default())
        {
            if self.walkers.contains_key(&id) {
                rig.set_pose(params, name, value);
            }
        }
    }

    /// What `pose` depends on; none for anything else.
    pub fn pose_values(&self, id: usize) -> Option<[f32; 3]> {
        let strider = self.walkers.get(&id)?;
        let Posture { height, .. } = strider.posture;
        let (yaw, pitch) = strider.gun.aim();
        Some([height, yaw, pitch])
    }
}
