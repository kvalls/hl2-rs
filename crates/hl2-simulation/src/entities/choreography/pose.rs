//! Actor pose access and cache signatures.
use super::super::{SequenceFade, STUDIO_SNAP};
use super::{BTreeMap, Scene, World};
impl Scene {
    pub fn actor_flex_values(&self, id: usize) -> BTreeMap<String, f32> {
        let mut values = self.flex_controllers.get(&id).cloned().unwrap_or_default();
        for (name, add) in self.lipsync.visemes(id, self.time) {
            *values.entry(name).or_insert(0.) += add;
        }
        values
    }

    pub fn actor_matrices(&self, rig: &modkit_core::animation::Rig, id: usize) -> Vec<glam::Mat4> {
        self.compose_actor(rig, id, None, None)
    }
    /// `actor_matrices` with the base sequence sampled at `time` instead of
    /// [`Scene::animation_time`] (presentation between two ticks).
    pub fn actor_matrices_at(
        &self,
        rig: &modkit_core::animation::Rig,
        id: usize,
        time: f32,
    ) -> Vec<glam::Mat4> {
        self.compose_actor(rig, id, None, Some(time))
    }
    /// `actor_matrices` exact for `bones` (`Rig::hitbox_bones`), the others unspecified.
    pub fn actor_matrices_of(
        &self,
        rig: &modkit_core::animation::Rig,
        id: usize,
        bones: modkit_core::animation::Bones,
    ) -> Vec<glam::Mat4> {
        self.compose_actor(rig, id, bones, None)
    }
    /// `actor_matrices_of` with the base sequence sampled at `time` (hitbox
    /// posing quantizes to 30 Hz; the memo then hits across ticks).
    pub fn actor_matrices_of_at(
        &self,
        rig: &modkit_core::animation::Rig,
        id: usize,
        bones: modkit_core::animation::Bones,
        time: f32,
    ) -> Vec<glam::Mat4> {
        self.compose_actor(rig, id, bones, Some(time))
    }

    fn compose_actor(
        &self,
        rig: &modkit_core::animation::Rig,
        id: usize,
        bones: modkit_core::animation::Bones,
        time: Option<f32>,
    ) -> Vec<glam::Mat4> {
        if let Some(ragdoll) = self.ragdoll_matrices.get(&id) {
            return ragdoll.clone();
        }
        let Some(state) = self.states.get(id) else {
            return rig.matrices("", 0.);
        };
        let fades = self.sequence_fades(id);
        // A barnacle tongue reads and writes whole chains: every bone then.
        let bones = bones.filter(|_| !self.tongues.contains_key(&id));
        // Within a tick the same partial pose is asked for many times (hitboxes, eye and hand
        // attachments, merged weapons): composed once per set of inputs. Whole skeletons are
        // asked for once each (the host's presentation, after the tick) and skip the memo.
        let rig_key = std::ptr::from_ref(rig) as usize;
        let effective_time = time.unwrap_or_else(|| self.animation_time(id));
        let inputs = bones.map(|_| self.pose_inputs(id, &state.animation, &fades, effective_time));
        if let Some(matrices) =
            inputs.and_then(|inputs| self.pose_memo.get(id, rig_key, bones, inputs))
        {
            return matrices;
        }
        let _span = crate::profile_span!("actor_pose", id, partial = bones.is_some());
        let params = self.actor_pose_values(rig, id);
        let base = (
            state.animation.as_str(),
            time.unwrap_or_else(|| self.animation_time(id)),
        );
        let mut matrices = (self.gestures)
            .compose_blended_of(rig, id, base, &params, &fades, bones)
            .0;
        if let Some(tongue) = self.tongues.get(&id) {
            let to_model =
                glam::Mat4::from_rotation_translation(state.rotation, state.origin).inverse();
            crate::ai::barnacle::pose_tongue(rig, tongue, to_model, &mut matrices);
        }
        if let Some(inputs) = inputs {
            self.pose_memo.put(id, rig_key, bones, inputs, &matrices);
        }
        matrices
    }
    /// Advances the clock by one tick of `dt` seconds and forgets the previous tick's poses.
    pub(in crate::entities) fn begin_tick(&mut self, dt: f32) {
        self.time += f64::from(dt);
        self.tick_dt = dt;
        self.pose_memo.clear();
    }
    fn pose_inputs(
        &self,
        id: usize,
        animation: &str,
        fades: &[(&str, f32, f32)],
        time: f32,
    ) -> u64 {
        let mix = |hash: u64, v: u64| (hash ^ v).wrapping_mul(0x100000001b3).rotate_left(11);
        let text = |hash: u64, s: &str| {
            s.bytes()
                .fold(mix(hash, s.len() as u64), |h, b| mix(h, b.into()))
        };
        let mut hash = mix(self.pose_signature(id), time.to_bits().into());
        hash = text(hash, animation);
        for (sequence, time, weight) in fades {
            hash = mix(
                mix(text(hash, sequence), time.to_bits().into()),
                weight.to_bits().into(),
            );
        }
        hash
    }
    /// Previous base sequences to blend now, newest first: (sequence, time, weight).
    pub fn sequence_fades(&self, id: usize) -> Vec<(&str, f32, f32)> {
        self.sequence_transitions
            .get(&id)
            .map_or_else(Vec::new, |t| {
                t.fades
                    .iter()
                    .rev()
                    .map(|f| {
                        (
                            f.sequence.as_str(),
                            f.time_at(self.time),
                            f.weight(self.time),
                        )
                    })
                    .filter(|(_, _, w)| *w > 0.)
                    .collect()
            })
    }
    /// C_BaseAnimating::MaintainSequenceTransitions after the tick's AI: a changed or
    /// restarted base sequence of an NPC pushes the previous one, which keeps playing and
    /// fades out (CSequenceTransitioner::CheckForSequenceChange/UpdateCurrent); a
    /// STUDIO_SNAP sequence clears the queue. Killed or ragdolled actors drop theirs.
    pub fn update_sequence_transitions(&mut self, world: &World) {
        let now = self.time;
        for id in 0..self.states.len().min(world.entities.len()) {
            let state = &self.states[id];
            if state.killed
                || self.ragdoll_matrices.contains_key(&id)
                || !crate::attention::is_flex_actor(self.ent(world, id).class())
            {
                if !self.sequence_transitions.is_empty() {
                    self.sequence_transitions.remove(&id);
                }
                continue;
            }
            let time = self.animation_time(id);
            let sequence = &self.states[id].animation;
            let entry = self.sequence_transitions.entry(id).or_default();
            let changed = entry.seen.is_some()
                && (!entry.sequence.eq_ignore_ascii_case(sequence) || time + 1e-3 < entry.time);
            if changed {
                let rig = world
                    .model_instances
                    .iter()
                    .find(|i| i.entity == Some(id))
                    .and_then(|i| world.rigs.get(&i.asset_key()));
                let clip = |name: &str| rig.and_then(|r| r.clips.get(&name.to_lowercase()));
                match (clip(&entry.sequence), clip(sequence)) {
                    (_, Some(new)) if new.layer.flags & STUDIO_SNAP != 0 => entry.fades.clear(),
                    (Some(old), Some(new)) => {
                        let seen = entry.seen.unwrap_or(now);
                        entry.fades.push(SequenceFade {
                            sequence: entry.sequence.clone(),
                            time: entry.time + (now - seen).max(0.) as f32,
                            changed: now,
                            fade: old.layer.fade_out.min(new.layer.fade_in),
                        });
                    }
                    _ => {}
                }
            }
            entry.fades.retain(|f| f.weight(now) > 0.);
            if entry.sequence != *sequence {
                entry.sequence.clone_from(sequence);
            }
            entry.time = time;
            entry.seen = Some(now);
        }
    }

    /// Normalized pose parameters: model defaults plus head control (head_pitch/yaw/roll)
    /// and the server-side body/head flex controllers (CAI_BaseActor UpdateHeadControl adds
    /// head_rightleft/updown/tilt to the look correction; UpdateBodyControl drives
    /// body_yaw, spine_yaw and neck_trans from body_rightleft, chest_rightleft and
    /// head_forwardback).
    pub fn actor_pose_values(&self, rig: &modkit_core::animation::Rig, id: usize) -> Vec<f32> {
        let mut params = rig.default_pose_values();
        let flexes = self.flex_controllers.get(&id);
        let flex = |name: &str| flexes.and_then(|v| v.get(name)).copied();
        let head = self.heads.get(&id).map(|h| h.goal);
        for (param, goal, controller) in [
            ("head_pitch", head.map(|g| g.x), "head_updown"),
            ("head_yaw", head.map(|g| g.y), "head_rightleft"),
            ("head_roll", head.map(|g| g.z), "head_tilt"),
            ("body_yaw", None, "body_rightleft"),
            ("spine_yaw", None, "chest_rightleft"),
            ("neck_trans", None, "head_forwardback"),
            // MaintainLookTargets: gesture blend position from the gesture flexes.
            ("gesture_height", None, "gesture_updown"),
            ("gesture_width", None, "gesture_rightleft"),
        ] {
            let offset = flex(controller);
            if goal.is_none() && offset.is_none() {
                continue;
            }
            if let Some(i) = rig.pose_parameter(param) {
                let value = goal.unwrap_or(0.) + offset.unwrap_or(0.);
                params[i] = rig.pose_parameters[i].normalize(value);
            }
        }
        let move_yaw = self
            .states
            .get(id)
            .and_then(|s| s.movement_animation.as_ref());
        if let (Some(m), Some(i)) = (move_yaw, rig.pose_parameter("move_yaw")) {
            params[i] = rig.pose_parameters[i].normalize(m.move_yaw);
        }
        // AimGun: aim_pitch and aim_yaw as drawn this tick.
        if let Some(aim) = self.gun_aim(id) {
            for (name, value) in [("aim_pitch", aim.x), ("aim_yaw", aim.y)] {
                if let Some(i) = rig.pose_parameter(name) {
                    params[i] = rig.pose_parameters[i].normalize(value);
                }
            }
        }
        if let Some(pose) = self.scanner_poses.get(&id) {
            pose.apply(rig, &mut params);
        }
        if let Some(open) = self.manhack_panels.get(&id) {
            let panels = crate::ai::manhack::PANELS.map(|name| rig.pose_parameter(name));
            for (i, open) in panels
                .into_iter()
                .zip(open)
                .filter_map(|(i, o)| Some((i?, o)))
            {
                params[i] = rig.pose_parameters[i].normalize(*open);
            }
        }
        params
    }

    /// Changes whenever an actor's composed pose inputs change; zero for plain base clips.
    pub fn pose_signature(&self, id: usize) -> u64 {
        if self.ragdoll_matrices.contains_key(&id) {
            return self.ragdoll_frame | 1 << 63;
        }
        let mut hash = self.gestures.signature(id);
        if let Some(tongue) = self.tongues.get(&id) {
            hash ^= tongue.frame.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        }
        let mix = |hash: u64, v: f32| {
            (hash ^ v.to_bits() as u64)
                .wrapping_mul(0x100000001b3)
                .rotate_left(9)
        };
        if let Some(head) = self.heads.get(&id) {
            for v in head.goal.to_array() {
                hash = mix(hash, v);
            }
        }
        if let Some(pose) = self.scanner_poses.get(&id) {
            hash = pose.values().into_iter().fold(hash, mix);
        }
        if let Some(open) = self.manhack_panels.get(&id) {
            hash = open.iter().copied().fold(hash, mix);
        }
        if let Some(aim) = self.gun_aim(id) {
            hash = mix(mix(hash, aim.x), aim.y);
        }
        for (_, time, weight) in self.sequence_fades(id) {
            hash = mix(mix(hash, time), weight);
        }
        if let Some(m) = self
            .states
            .get(id)
            .and_then(|s| s.movement_animation.as_ref())
        {
            hash = mix(hash, m.move_yaw);
        }
        if let Some(values) = self.flex_controllers.get(&id) {
            for name in [
                "head_updown",
                "head_rightleft",
                "head_tilt",
                "body_rightleft",
                "chest_rightleft",
                "head_forwardback",
                "gesture_updown",
                "gesture_rightleft",
            ] {
                if let Some(v) = values.get(name) {
                    hash = mix(hash, *v);
                }
            }
        }
        hash
    }

    /// MaintainLookTargets: blend this tick's interests into each NPC's head control.
    pub(in crate::entities) fn update_heads(&mut self, world: &World, dt: f32) {
        let mut actors: std::collections::BTreeSet<usize> = self.look_targets.actors().collect();
        actors.extend(self.heads.keys().copied());
        let mut eye_cache: std::collections::HashMap<usize, glam::Vec3> =
            std::collections::HashMap::new();
        for actor in actors {
            let state = &self.states[actor];
            if state.killed || !crate::attention::is_flex_actor(self.ent(world, actor).class()) {
                self.heads.remove(&actor);
                eye_cache.remove(&actor);
                continue;
            }
            // Outside the player's PVS the head control keeps its last values.
            if !self.look_targets.in_pvs(actor) {
                continue;
            }
            // CAI_BaseActor: eye position from the animated "eyes" attachment; self-interest
            // and the head frame follow the animated "forward" attachment.
            let frames = self.attachment_frames(world, actor, &["eyes", "forward"]);
            let state = &self.states[actor];
            let eye = frames[0].map_or(state.origin + glam::Vec3::Z * 64., |m| m.w_axis.truncate());
            let frame = frames[1].map_or(glam::Mat3::from_quat(state.rotation), |m| {
                glam::Mat3::from_mat4(m)
            });
            let forward = frame.x_axis;
            // Active interests (random, then explicit) at their ramped Interest(), scaled by
            // HeadTargetValidity; targets are eye positions (CAI_InterestTarget_t::
            // GetPosition -> EyePosition).
            let now = self.time;
            let targets = self
                .look_targets
                .active(actor)
                .filter_map(|interest| {
                    let value = interest.interest(now);
                    let position = match interest.target {
                        crate::attention::Target::Entity(t) if t == actor => {
                            return Some((forward, value));
                        }
                        crate::attention::Target::Entity(t) => {
                            if let Some(&pos) = eye_cache.get(&t) {
                                pos
                            } else {
                                let pos = self.look_position(world, interest.target)?;
                                eye_cache.insert(t, pos);
                                pos
                            }
                        }
                        target => self.look_position(world, target)?,
                    };
                    let validity = crate::attention::head_target_validity(eye, forward, position);
                    Some((position - eye, value * validity))
                })
                .collect::<Vec<_>>();
            let head = self.heads.entry(actor).or_default();
            head.update(&targets, frame, dt);
            if targets.is_empty() && head.influence == 0. && head.goal.length() < 0.01 {
                self.heads.remove(&actor);
            }
            eye_cache.remove(&actor);
        }
    }
}

/// Partial skeletons composed since the tick began, by `(actor, rig)`: a request whose
/// inputs ([`Scene::pose_inputs`]) and requested bones are covered by a stored pose reuses it.
/// Entries survive into the next tick (the 30 Hz quantized hitbox poses hit
/// across ticks); older ones are pruned at each tick boundary.
#[derive(Default)]
pub struct PoseMemo {
    inner: std::sync::Mutex<PoseMemoInner>,
}
#[derive(Default)]
struct PoseMemoInner {
    entries: PoseEntries,
    epoch: u64,
}
pub(super) struct CachedPose {
    inputs: u64,
    bones: Option<Vec<bool>>,
    matrices: std::sync::Arc<Vec<glam::Mat4>>,
    epoch: u64,
}
type PoseEntries = std::collections::HashMap<(usize, usize), CachedPose>;
impl PoseMemo {
    fn covers(stored: Option<&[bool]>, requested: modkit_core::animation::Bones) -> bool {
        match (stored, requested) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(have), Some(need)) => {
                have.len() >= need.len() && need.iter().enumerate().all(|(i, &b)| !b || have[i])
            }
        }
    }
    fn get(
        &self,
        id: usize,
        rig: usize,
        bones: modkit_core::animation::Bones,
        inputs: u64,
    ) -> Option<Vec<glam::Mat4>> {
        let inner = self.inner.lock().ok()?;
        inner
            .entries
            .get(&(id, rig))
            .filter(|entry| {
                inner.epoch.saturating_sub(entry.epoch) <= 1
                    && entry.inputs == inputs
                    && Self::covers(entry.bones.as_deref(), bones)
            })
            .map(|entry| entry.matrices.as_ref().clone())
    }
    fn put(
        &self,
        id: usize,
        rig: usize,
        bones: modkit_core::animation::Bones,
        inputs: u64,
        matrices: &[glam::Mat4],
    ) {
        if let Ok(mut inner) = self.inner.lock() {
            if let Some(existing) = inner.entries.get(&(id, rig)) {
                if inner.epoch.saturating_sub(existing.epoch) <= 1
                    && existing.inputs == inputs
                    && Self::covers(existing.bones.as_deref(), bones)
                {
                    return;
                }
            }
            let epoch = inner.epoch;
            inner.entries.insert(
                (id, rig),
                CachedPose {
                    inputs,
                    bones: bones.map(|b| b.to_vec()),
                    matrices: std::sync::Arc::new(matrices.to_vec()),
                    epoch,
                },
            );
        }
    }
    /// Advances the retention epoch, forgetting poses older than last tick.
    pub fn clear(&mut self) {
        if let Ok(inner) = self.inner.get_mut() {
            inner.epoch = inner.epoch.wrapping_add(1);
            let epoch = inner.epoch;
            inner
                .entries
                .retain(|_, entry| epoch.saturating_sub(entry.epoch) <= 1);
        }
    }
}

#[cfg(test)]
mod tests;
