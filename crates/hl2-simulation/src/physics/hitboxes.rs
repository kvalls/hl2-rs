//! NPC trace colliders: the studio hitboxes of an NPC, posed from its animated skeleton every
//! tick (DESIGN 14b), or a hull-box NPC's model-shaped colliders when its model has none. Only
//! traces see them (CBaseAnimating::TestHitboxes; the NPC's hull box moves and touches): the
//! broad phase never holds them, so they form no contact pairs and cost nothing when they move.
use super::{angles, mat4_pose, npc_shadow::named_hull, Physics, SCALE, TRACE_ONLY_NPC_GROUPS};
use crate::npc_probe::CONTENTS_MONSTER;
use glam::{Mat4, Quat, Vec3};
use modkit_core::{animation::Rig, ModelInstance, World};
use rapier3d::prelude::{
    ActiveCollisionTypes, ActiveHooks, ColliderBuilder, ColliderHandle, ColliderSet,
};

/// An NPC's studio hitboxes (hitbox set 0) as trace colliders.
#[derive(Clone, Debug)]
pub(super) struct StudioHitboxSet {
    /// (collider, bone, box center in bone space, bind-pose bone model matrix)
    pub(super) boxes: Vec<(ColliderHandle, usize, Vec3, Mat4)>,
    pub(super) asset_key: String,
    pub(super) hitbox_bones: Vec<bool>,
    /// None after an external override. Disabled colliders never reuse a stale pose.
    pose: Option<HitboxPose>,
}

#[derive(Clone, Debug)]
enum HitboxPose {
    Disabled,
    Enabled {
        bucket: i64,
        frame: Mat4,
        /// The sampled pose's identity (sequence and start time): a restart
        /// or switch inside the bucket must resample even at the same frame.
        token: u64,
        skin: Vec<Mat4>,
    },
}

/// One of an NPC's studio hitboxes, as traces meet it now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcHitbox {
    pub center: Vec3,
    pub rotation: Quat,
    /// Half its size along its own axes.
    pub half: Vec3,
    pub bone: usize,
    pub hitgroup: i32,
}

/// An NPC's collision shapes: the box it moves and touches with, and what bullets hit.
#[derive(Clone, Debug, PartialEq)]
pub struct NpcBoxes {
    pub entity: usize,
    pub mins: Vec3,
    pub maxs: Vec3,
    /// Empty when bullets hit the model itself.
    pub hitboxes: Vec<NpcHitbox>,
}

impl Physics {
    /// The collision shapes of every NPC that has them enabled, for debug views.
    pub fn npc_boxes(&self) -> Vec<NpcBoxes> {
        let place = |handle: ColliderHandle| {
            let c = self.colliders.get(handle).filter(|c| c.is_enabled())?;
            let at = c.position();
            let half = c.shape().as_cuboid()?.half_extents;
            let point = |v: rapier3d::prelude::Vector| Vec3::new(v.x, v.y, v.z) / SCALE;
            Some((point(at.translation), at.rotation, point(half)))
        };
        let hulls = self.npc_hulls.iter().filter_map(|(&entity, shadow)| {
            let (center, _, half) = place(shadow.collider)?;
            let set = self.studio_hitboxes.get(&entity);
            let boxes = set.into_iter().flat_map(|set| &set.boxes);
            let hitboxes = boxes.filter_map(|&(handle, bone, ..)| {
                let (center, rotation, half) = place(handle)?;
                Some(NpcHitbox {
                    center,
                    rotation,
                    half,
                    bone,
                    hitgroup: self.collider_hitgroups.get(&handle).copied().unwrap_or(0),
                })
            });
            Some(NpcBoxes {
                entity,
                mins: center - half,
                maxs: center + half,
                hitboxes: hitboxes.collect(),
            })
        });
        hulls.collect()
    }
    /// Makes a collider inserted since the last step a trace collider: traces still hit it,
    /// while `TRACE_ONLY_NPC_GROUPS` keeps `BroadPhaseBvh` from forming contact pairs with it.
    pub(super) fn trace_only(&mut self, collider: ColliderHandle) {
        if let Some(c) = self.colliders.get_mut(collider) {
            c.set_collision_groups(TRACE_ONLY_NPC_GROUPS);
            c.set_active_collision_types(ActiveCollisionTypes::empty());
            c.set_active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS);
        }
        self.world_sides.hitboxes.insert(collider);
    }
    /// Colliders the player's movement passes: hitboxes, doors that are not solid to him, and
    /// a pusher while it moves him.
    pub(super) fn is_trace_only(&self, collider: ColliderHandle) -> bool {
        self.world_sides.hitboxes.contains(&collider)
            || self.hidden.passed.contains(&collider)
            || self.hidden_from_pushed(collider)
    }
    /// An NPC whose model has studio hitboxes traces against them alone: its hull and hitboxes
    /// are added directly, without the render-mesh trimesh that `use_studio_hitboxes` would
    /// remove at once (building it cost a merged-vertex BVH per spawned NPC on the spawn tick).
    /// `false` for every other instance. A model without triangles or a scaled instance stays
    /// without colliders, as before.
    pub(super) fn add_studio_npc(
        &mut self,
        world: &World,
        instance: &ModelInstance,
        asset: &[modkit_core::Surface],
        query_start: Option<usize>,
    ) -> bool {
        let studio = named_hull(world, instance).is_some()
            && world
                .rigs
                .get(&instance.asset_key())
                .is_some_and(|rig| !rig.hitboxes.is_empty());
        if !studio {
            return false;
        }
        if !asset.iter().any(|s| s.indices.len() >= 3) || (instance.scale - 1.).abs() > 0.001 {
            self.skipped += 1;
            return true;
        }
        self.add_npc_model_colliders(world, instance, None, query_start);
        true
    }
    /// Movement and contacts use the unchanged class hull, while traces use model
    /// geometry or studio hitboxes when the model supplies them.
    pub(super) fn add_npc_model_colliders(
        &mut self,
        world: &World,
        instance: &ModelInstance,
        surfaceprop: Option<&str>,
        query_start: Option<usize>,
    ) {
        let (Some(id), Some((mins, maxs))) = (instance.entity, named_hull(world, instance)) else {
            return;
        };
        for c in self.entity_colliders.get(&id).cloned().unwrap_or_default() {
            self.trace_only(c);
            self.npc_hitboxes.insert(c);
        }
        let hull = self.add_npc_shadow(id, &instance.kind, instance.origin, (mins, maxs));
        if let Some(surfaceprop) = surfaceprop {
            self.collider_materials.insert(hull, surfaceprop.to_owned());
        }
        if let Some(rig) = world
            .rigs
            .get(&instance.asset_key())
            .filter(|rig| !rig.hitboxes.is_empty())
        {
            if let Some(start) = query_start {
                // These pending model shapes are replaced before reaching the query tree.
                self.changed_entity_colliders.truncate(start);
            }
            self.use_studio_hitboxes(id, instance, rig, query_start.is_some());
        }
        if query_start.is_some() {
            self.changed_entity_colliders.push(hull);
        }
    }
    /// Replace an NPC's render-mesh trace collider with its studio hitboxes at the bind
    /// pose (the hull box stays for movement and contacts).
    fn use_studio_hitboxes(
        &mut self,
        id: usize,
        instance: &ModelInstance,
        rig: &Rig,
        publish_queries: bool,
    ) {
        for c in self.entity_colliders.remove(&id).unwrap_or_default() {
            self.colliders.remove(
                c,
                &mut self.islands,
                &mut self.bodies,
                &mut self.soft,
                false,
            );
            self.world_sides.hitboxes.remove(&c);
            self.npc_collider_contents.remove(&c);
            self.collider_materials.remove(&c);
        }
        let base = Mat4::from_rotation_translation(angles(instance.angles), instance.origin);
        let mut boxes = Vec::new();
        for hitbox in &rig.hitboxes {
            let Some(bone) = rig.bones.get(hitbox.bone) else {
                continue;
            };
            let half = ((hitbox.maxs - hitbox.mins) * 0.5).max(Vec3::splat(0.05));
            let center = (hitbox.maxs + hitbox.mins) * 0.5;
            let bind = bone.inverse_bind.inverse();
            let collider = ColliderBuilder::cuboid(half.x * SCALE, half.y * SCALE, half.z * SCALE)
                .position(mat4_pose(base * bind * Mat4::from_translation(center)))
                .user_data(id as u128 + 1)
                .collision_groups(TRACE_ONLY_NPC_GROUPS);
            let c = self.colliders.insert(collider);
            self.trace_only(c);
            self.npc_collider_contents.insert(c, CONTENTS_MONSTER);
            self.collider_hitgroups.insert(c, hitbox.group);
            self.collider_hitbox_bones.insert(c, hitbox.bone);
            if publish_queries {
                self.changed_entity_colliders.push(c);
            }
            boxes.push((c, hitbox.bone, center, bind));
        }
        self.studio_hitboxes.insert(
            id,
            StudioHitboxSet {
                boxes,
                asset_key: instance.asset_key(),
                hitbox_bones: rig.hitbox_bones(),
                pose: None,
            },
        );
    }
    /// Pose every NPC with studio hitboxes in place, skipping `skin_for` and collider writes
    /// once an NPC's hitboxes have been disabled until it re-enables or a helper overrides them.
    /// Sample the skeleton at 30 Hz, but move it with the current entity frame every tick.
    pub fn pose_studio_hitboxes(
        &mut self,
        bucket: i64,
        mut state_for: impl FnMut(usize) -> Option<(Mat4, bool, u64)>,
        mut skin_for: impl FnMut(usize, &str, &[bool]) -> Option<Vec<Mat4>>,
    ) {
        for (id, set) in &mut self.studio_hitboxes {
            let Some((frame, enabled, token)) = state_for(*id) else {
                continue;
            };
            let skin = match (&mut set.pose, enabled) {
                (Some(HitboxPose::Disabled), false) => continue,
                (_, false) => {
                    set.pose = Some(HitboxPose::Disabled);
                    &[][..]
                }
                (
                    Some(HitboxPose::Enabled {
                        bucket: last,
                        frame: previous,
                        token: sampled,
                        skin,
                    }),
                    true,
                ) if *last == bucket && *sampled == token => {
                    if *previous == frame {
                        continue;
                    }
                    *previous = frame;
                    skin.as_slice()
                }
                (_, true) => {
                    let skin = skin_for(*id, &set.asset_key, &set.hitbox_bones).unwrap_or_default();
                    let HitboxPose::Enabled { skin, .. } = set.pose.insert(HitboxPose::Enabled {
                        bucket,
                        frame,
                        token,
                        skin,
                    }) else {
                        unreachable!()
                    };
                    skin.as_slice()
                }
            };
            apply_npc_hitboxes(
                &set.boxes,
                &mut self.colliders,
                &mut self.changed_entity_colliders,
                frame,
                skin,
                enabled,
            );
        }
    }
    /// World position of an attachment covered by the last enabled studio hitbox pose.
    /// This reads only the collider sample. Other bones may have unspecified matrices.
    pub(crate) fn cached_studio_attachment(
        &self,
        world: &World,
        id: usize,
        name: &str,
    ) -> Option<Vec3> {
        let set = self.studio_hitboxes.get(&id)?;
        let HitboxPose::Enabled { frame, skin, .. } = set.pose.as_ref()? else {
            return None;
        };
        let rig = world.rigs.get(&set.asset_key)?;
        let attachment = rig.attachment(name)?;
        if !*set.hitbox_bones.get(attachment.bone)? {
            return None;
        }
        let local = rig.attachment_matrix(skin, attachment)?;
        let point = frame.transform_point3(local.w_axis.truncate());
        point.is_finite().then_some(point)
    }

    /// Pose an NPC's hitboxes from its skinning matrices (bone pose x inverse bind, model
    /// space) and entity frame; `enabled` follows the entity.
    pub fn set_npc_hitboxes(&mut self, id: usize, frame: Mat4, skin: &[Mat4], enabled: bool) {
        let Some(set) = self.studio_hitboxes.get_mut(&id) else {
            return;
        };
        set.pose = None;
        apply_npc_hitboxes(
            &set.boxes,
            &mut self.colliders,
            &mut self.changed_entity_colliders,
            frame,
            skin,
            enabled,
        );
    }
    /// Enables or disables an NPC's hitboxes with the entity, leaving their pose.
    pub(super) fn enable_hitboxes(&mut self, id: usize, enabled: bool) {
        let Some(set) = self.studio_hitboxes.get_mut(&id) else {
            return;
        };
        for (c, ..) in &set.boxes {
            if (self.colliders.get(*c)).is_some_and(|c| c.is_enabled() != enabled) {
                set.pose = None;
                let collider = self.colliders.get_mut(*c).expect("hitbox collider");
                collider.set_enabled(enabled);
                self.changed_entity_colliders.push(*c);
            }
        }
    }
}

/// Applies animated skinning poses and enabled state to an NPC's studio hitbox colliders.
fn apply_npc_hitboxes(
    boxes: &[(ColliderHandle, usize, Vec3, Mat4)],
    colliders: &mut ColliderSet,
    changed: &mut Vec<ColliderHandle>,
    frame: Mat4,
    skin: &[Mat4],
    enabled: bool,
) {
    for (c, bone, center, bind) in boxes {
        let Some(collider) = colliders.get(*c) else {
            continue;
        };
        let model = || skin.get(*bone).map_or(*bind, |m| *m * *bind);
        let at = enabled
            .then(|| mat4_pose(frame * model() * Mat4::from_translation(*center)))
            .filter(|at| collider.position() != at);
        let toggle = collider.is_enabled() != enabled;
        // A mutable borrow marks the collider modified for the next step: only for a change.
        if at.is_some() || toggle {
            let collider = colliders.get_mut(*c).expect("hitbox collider");
            at.into_iter().for_each(|at| collider.set_position(at));
            collider.set_enabled(enabled);
            changed.push(*c);
        }
    }
}
