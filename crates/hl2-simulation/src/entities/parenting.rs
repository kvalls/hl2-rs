//! Parenting: parent frames, attachments and children following their parents.

use super::{Scene, State};
use glam::Mat4;
use glam::Quat;
use glam::Vec3;
use modkit_core::{ModelInstance, World};

/// A child follows its parent's origin/rotation, or one of its animated attachments,
/// with a fixed local offset.
#[derive(Clone, Debug, PartialEq)]
pub struct Parent {
    pub entity: usize,
    pub attachment: Option<String>,
    pub origin: Vec3,
    pub rotation: Quat,
    /// The parent's pose the child stands on.
    followed: Option<Followed>,
}

impl Parent {
    pub(super) fn from_local(
        entity: usize,
        attachment: Option<String>,
        origin: Vec3,
        rotation: Quat,
    ) -> Self {
        Self {
            entity,
            attachment,
            origin,
            rotation,
            followed: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test(entity: usize, attachment: Option<String>) -> Self {
        Self::from_local(entity, attachment, Vec3::ZERO, Quat::IDENTITY)
    }
}

/// What an NPC's walk changes of its pose after the scene's tick.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Followed {
    origin: Vec3,
    rotation: Quat,
    walked: Option<f32>,
}

impl Followed {
    fn of(parent: &State) -> Self {
        Self {
            origin: parent.origin,
            rotation: parent.rotation,
            walked: parent.movement_animation.as_ref().map(|m| m.elapsed),
        }
    }
}

/// An attachment's matrix in its model as a frame without scale, on a model drawn at `scale`.
fn attachment_frame(local: Mat4, scale: f32) -> Mat4 {
    let (_, rotation, translation) = local.to_scale_rotation_translation();
    Mat4::from_rotation_translation(rotation.normalize(), translation * scale)
}

impl Scene {
    /// Removing a Source entity also removes any children still attached to it.
    pub(crate) fn remove_entity(&mut self, id: usize) {
        self.cleanup_hazard_trigger(id);
        self.spotlights.remove(id);
        self.beams.remove(id);
        let state = &mut self.states[id];
        state.killed = true;
        state.visible = false;
        state.enabled = false;
        for child in 0..self.states.len() {
            let state = &self.states[child];
            if !state.killed && state.parent.as_ref().is_some_and(|p| p.entity == id) {
                self.remove_entity(child);
            }
        }
    }

    /// Skinning matrices for an actor: current base clip plus scene gesture layers.
    /// Both hosts use this so presentation, eyes and impacts see one pose.
    /// World frame an attached child follows: the parent's origin/rotation, or the
    /// parent's animated attachment (model-scaled). `None` for unknown attachments.
    fn parent_frame(&self, world: &World, parent: usize, attachment: Option<&str>) -> Option<Mat4> {
        let state = self.states.get(parent)?;
        match attachment.filter(|n| !n.is_empty()) {
            None => Some(Mat4::from_rotation_translation(
                state.rotation,
                state.origin,
            )),
            Some(name) => self.attachment_frames(world, parent, &[name])[0],
        }
    }

    /// World frames of named animated attachments (one pose evaluation for all names).
    /// The entity's studio body (m_nBody): a runtime SetBodygroup value, else its model
    /// instance's spawn body.
    pub fn body(&self, world: &World, id: usize) -> Option<i32> {
        self.bodies.get(&id).copied().or_else(|| {
            world
                .model_instances
                .iter()
                .find(|i| i.entity == Some(id))
                .map(|i| i.body)
        })
    }
    /// CBaseAnimating::GetBodygroup for models with runtime bodygroups.
    pub fn bodygroup(&self, world: &World, id: usize, group: usize) -> Option<i32> {
        let part = *self.body_parts(world, id)?.get(group)?;
        Some(source_assets::models::body_value(
            part,
            self.body(world, id)?,
        ))
    }
    /// CBaseAnimating::SetBodygroup for models with runtime bodygroups
    /// (World::model_body_parts); false when the model has none or the group is unknown.
    pub fn set_bodygroup(&mut self, world: &World, id: usize, group: usize, value: i32) -> bool {
        let (Some(part), Some(body)) = (
            self.body_parts(world, id)
                .and_then(|p| p.get(group).copied()),
            self.body(world, id),
        ) else {
            return false;
        };
        self.bodies
            .insert(id, source_assets::models::set_body_value(part, body, value));
        true
    }
    fn body_parts<'a>(&self, world: &'a World, id: usize) -> Option<&'a Vec<(usize, i32)>> {
        let instance = world
            .model_instances
            .iter()
            .find(|i| i.entity == Some(id))?;
        world.model_body_parts.get(&instance.model.to_lowercase())
    }
    pub fn attachment_frames(&self, world: &World, id: usize, names: &[&str]) -> Vec<Option<Mat4>> {
        if self.states.get(id).is_none() {
            return vec![None; names.len()];
        }
        let Some(instance) = world.model_instances.iter().find(|i| i.entity == Some(id)) else {
            return vec![None; names.len()];
        };
        self.attachment_frames_for_instance(world, id, names, instance)
    }

    /// Shared attachment evaluation when a batched caller already resolved the instance.
    pub(crate) fn attachment_frames_for_instance(
        &self,
        world: &World,
        id: usize,
        names: &[&str],
        instance: &ModelInstance,
    ) -> Vec<Option<Mat4>> {
        let none = || vec![None; names.len()];
        let Some(state) = self.states.get(id) else {
            return none();
        };
        let Some(rig) = world.rigs.get(&instance.asset_key()) else {
            return none();
        };
        let found: Vec<_> = names.iter().map(|n| rig.attachment(n)).collect();
        if found.iter().all(Option::is_none) {
            return none();
        }
        let base = Mat4::from_rotation_translation(state.rotation, state.origin);
        // Only the attachments' bones and their parents: the same frames, less posing.
        let bones = rig.bone_chains(found.iter().flatten().map(|a| a.bone));
        let matrices = self.actor_matrices_of(rig, id, Some(&bones));
        found
            .into_iter()
            .map(|a| {
                let local = rig.attachment_matrix(&matrices, a?)?;
                Some(base * attachment_frame(local, instance.scale))
            })
            .collect()
    }

    /// The world frame of an attachment on a bone-merged weapon model (`weapon_key` in
    /// `World::rigs`) carried by NPC `id`: CBoneMergeCache gives the weapon bone its
    /// owner's same-named bone (or keeps its bind offset from the nearest merged
    /// ancestor). `index` is 1-based (GetAttachment) when `name` is None.
    pub fn merged_attachment_frame(
        &self,
        world: &World,
        id: usize,
        weapon_key: &str,
        name: Option<&str>,
        index: usize,
    ) -> Option<Mat4> {
        let state = self.states.get(id)?;
        let instance = world
            .model_instances
            .iter()
            .find(|i| i.entity == Some(id))?;
        let rig = world.rigs.get(&instance.asset_key())?;
        let weapon = world.rigs.get(weapon_key)?;
        let attachment = match name {
            Some(n) => weapon.attachment(n)?,
            None => weapon.attachments.get(index.checked_sub(1)?)?,
        };
        let mut bone = Some(attachment.bone);
        let (merged, owner) = loop {
            let b = bone?;
            if let Some(j) = rig
                .bones
                .iter()
                .position(|o| o.name.eq_ignore_ascii_case(&weapon.bones[b].name))
            {
                break (b, j);
            }
            bone = weapon.bones[b].parent;
        };
        let skin = self.actor_matrices_of(rig, id, Some(&rig.bone_chains([owner])));
        let owner_bone = *skin.get(owner)? * rig.bones[owner].inverse_bind.inverse();
        let model = owner_bone
            * weapon.bones[merged].inverse_bind
            * weapon.bones[attachment.bone].inverse_bind.inverse()
            * attachment.local;
        let (_, rotation, translation) = model.to_scale_rotation_translation();
        Some(
            Mat4::from_rotation_translation(state.rotation, state.origin)
                * Mat4::from_rotation_translation(
                    rotation.normalize(),
                    translation * instance.scale,
                ),
        )
    }

    /// The world frame of a bone-merged model on `id` (an NPC's weapon): its first bone
    /// that the owner also has (ValveBiped.Weapon_bone on HL2 weapons) sits on the owner's
    /// bone, like Weapon_Drop's Weapon_bone transform times the inverse root bone.
    pub fn merged_model_frame(&self, world: &World, id: usize, weapon_key: &str) -> Option<Mat4> {
        let state = self.states.get(id)?;
        let instance = world
            .model_instances
            .iter()
            .find(|i| i.entity == Some(id))?;
        let rig = world.rigs.get(&instance.asset_key())?;
        let weapon = world.rigs.get(weapon_key)?;
        let (merged, owner) = weapon.bones.iter().enumerate().find_map(|(b, bone)| {
            rig.bones
                .iter()
                .position(|o| o.name.eq_ignore_ascii_case(&bone.name))
                .map(|j| (b, j))
        })?;
        let skin = self.actor_matrices_of(rig, id, Some(&rig.bone_chains([owner])));
        let owner_bone = *skin.get(owner)? * rig.bones[owner].inverse_bind.inverse();
        let model = owner_bone * weapon.bones[merged].inverse_bind;
        let (_, rotation, translation) = model.to_scale_rotation_translation();
        Some(
            Mat4::from_rotation_translation(state.rotation, state.origin)
                * Mat4::from_rotation_translation(
                    rotation.normalize(),
                    translation * instance.scale,
                ),
        )
    }

    /// SetParent/SetParentAttachment: keep the current world pose as a local offset, or
    /// snap onto the parent frame.
    pub(crate) fn set_parent(
        &mut self,
        world: &World,
        id: usize,
        parent: usize,
        attachment: Option<String>,
        keep_offset: bool,
    ) {
        let Some(frame) = self.parent_frame(world, parent, attachment.as_deref()) else {
            self.unsupported_input(self.ent(world, id).class(), "SetParent:missing-attachment");
            return;
        };
        let (origin, rotation) = if keep_offset {
            let state = &self.states[id];
            // A door keeps its closed pose; its travel is added in follow_parent.
            let (rotation, origin) = if super::movers::travels(self.ent(world, id).class()) {
                (state.base_rotation, state.base_origin)
            } else {
                (state.rotation, state.origin)
            };
            let local = frame.inverse() * Mat4::from_rotation_translation(rotation, origin);
            let (_, rotation, origin) = local.to_scale_rotation_translation();
            (origin, rotation.normalize())
        } else {
            (Vec3::ZERO, Quat::IDENTITY)
        };
        self.states[id].parent = Some(Parent::from_local(parent, attachment, origin, rotation));
        self.follow_parent(world, id);
    }

    /// Parented children follow this tick's parent poses and animated attachments.
    pub(super) fn follow_parents(&mut self, world: &World) {
        for id in 0..self.states.len() {
            if self.states[id].parent.is_some() && !self.states[id].killed {
                self.follow_parent(world, id);
            }
        }
    }

    /// Children of what moved since `follow_parents` (NPCs walk after the scene's tick) follow
    /// again: Source places a child from its parent whenever it is asked for (CalcAbsolutePosition),
    /// so Barney's helmet is drawn on his head and not where that was a tick ago.
    pub(crate) fn follow_walkers(&mut self, world: &World) {
        for id in 0..self.states.len() {
            if self.states[id].parent.is_some() && !self.states[id].killed {
                self.follow_moved(world, id);
            }
        }
    }

    fn follow_moved(&mut self, world: &World, id: usize) {
        let Some(parent) = &self.states[id].parent else {
            return;
        };
        let (entity, followed) = (parent.entity, parent.followed);
        // A parent earlier in the list has already followed its own.
        if entity > id {
            self.follow_moved(world, entity);
        }
        if followed != Some(Followed::of(&self.states[entity])) {
            self.follow_parent(world, id);
        }
    }

    /// Move a parented child onto its parent frame and local offset.
    pub(super) fn follow_parent(&mut self, world: &World, id: usize) {
        let Some(parent) = self.states[id].parent.clone() else {
            return;
        };
        if self.states[parent.entity].killed {
            return;
        }
        // A parent later in the list moves first (train_door_2 on train_door_1 on the train).
        if parent.entity > id && self.states[parent.entity].parent.is_some() {
            self.follow_parent(world, parent.entity);
        }
        if let Some(frame) = self.parent_frame(world, parent.entity, parent.attachment.as_deref()) {
            let pose = frame
                * Mat4::from_rotation_translation(parent.rotation, parent.origin)
                * self.travel_offset(world, id);
            let (_, rotation, origin) = pose.to_scale_rotation_translation();
            let followed = Some(Followed::of(&self.states[parent.entity]));
            let state = &mut self.states[id];
            state.origin = origin;
            state.rotation = rotation.normalize();
            if let Some(parent) = &mut state.parent {
                parent.followed = followed;
            }
        }
    }

    /// Where `id` is when the model it hangs on (by `attachment`) stands at `root` posed as
    /// `matrices`: a host that draws the parent between two ticks places it on that skeleton, as
    /// Source's client does (CalcAbsolutePosition on the parent's bones of the frame).
    pub fn hung_pose(
        &self,
        id: usize,
        (rig, scale): (&modkit_core::animation::Rig, f32),
        root: (Vec3, Quat),
        matrices: &[Mat4],
    ) -> Option<(Vec3, Quat)> {
        let parent = self.states.get(id)?.parent.as_ref()?;
        let attachment = rig.attachment(parent.attachment.as_deref()?)?;
        let frame = attachment_frame(rig.attachment_matrix(matrices, attachment)?, scale);
        let pose = Mat4::from_rotation_translation(root.1, root.0)
            * frame
            * Mat4::from_rotation_translation(parent.rotation, parent.origin);
        let (_, rotation, origin) = pose.to_scale_rotation_translation();
        Some((origin, rotation.normalize()))
    }

    /// A door's or linear mover's travel from its closed pose, in its own frame.
    fn travel_offset(&self, world: &World, id: usize) -> Mat4 {
        if !super::movers::travels(self.ent(world, id).class()) {
            return Mat4::IDENTITY;
        }
        let s = &self.states[id];
        Mat4::from_rotation_translation(
            Quat::from_axis_angle(s.axis, s.angle * s.fraction),
            s.base_rotation.inverse() * s.translation * s.fraction,
        )
    }

    /// SetupParentsForSpawnList: `parentname` ("name" or "name,attachment") keeps the
    /// spawn world pose. Parents still held by a point_template do not exist yet.
    pub(super) fn setup_spawn_parents(&mut self, world: &World) {
        for id in 0..world.entities.len() {
            self.setup_parent_for(world, id);
        }
    }

    /// Resolves and attaches `id`'s `parentname` if neither child nor parent is pending.
    pub fn setup_parent_for(&mut self, world: &World, id: usize) {
        let Some(e) = world.entities.get(id) else {
            return;
        };
        let Some(spec) = e.get("parentname").filter(|n| !n.is_empty()) else {
            return;
        };
        let (name, attachment) = match spec.split_once(',') {
            Some((n, a)) => (n.trim(), Some(a.trim().to_owned())),
            None => (spec.trim(), None),
        };
        let named = |id: &usize| {
            let own = world.entities[*id].get("targetname");
            own.is_some_and(|t| t.eq_ignore_ascii_case(name))
        };
        // One that replaced a removed entity of its name comes after it.
        let alive = |id: &usize| self.states.get(*id).is_some_and(|s| !s.killed);
        let mut all = 0..world.entities.len();
        let parent = all.clone().find(|id| alive(id) && named(id));
        let Some(parent) = parent.or_else(|| all.find(named)) else {
            return;
        };
        // An NPC rides a train it is parented to (d1_trainstation_01's passengers on
        // intro_train_2); other NPCs and brushes position themselves.
        let rides =
            e.class().starts_with("npc_") && world.entities[parent].class() == "func_tracktrain";
        if (super::self_positioned(e.class()) && !rides)
            || self.template_pending(id)
            || self.makers.held(id)
        {
            return;
        }
        if parent != id && !self.template_pending(parent) && !self.makers.held(parent) {
            self.set_parent(world, id, parent, attachment, true);
            self.hang_on_closed_pose(world, id, parent);
        }
    }

    /// Source sets the parents before anything spawns, so a door that starts open takes along
    /// what the map hangs on its closed pose (CBaseDoor::Spawn moves it to m_vecPosition2).
    fn hang_on_closed_pose(&mut self, world: &World, id: usize, parent: usize) {
        let travel = self.travel_offset(world, parent);
        let Some(held) = &mut self.states[id].parent else {
            return;
        };
        if travel == Mat4::IDENTITY || held.attachment.is_some() {
            return;
        }
        let local = travel * Mat4::from_rotation_translation(held.rotation, held.origin);
        let (_, rotation, origin) = local.to_scale_rotation_translation();
        (held.rotation, held.origin) = (rotation.normalize(), origin);
        self.follow_parent(world, id);
    }
}
