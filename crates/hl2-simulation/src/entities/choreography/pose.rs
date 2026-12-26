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
        if let Some(ragdoll) = self.ragdoll_matrices.get(&id) {
            return ragdoll.clone();
        }
        let Some(state) = self.states.get(id) else {
            return rig.matrices("", 0.);
        };
        let params = self.actor_pose_values(rig, id);
        let fades = self.sequence_fades(id);
        let mut matrices = self
            .gestures
            .compose_blended(
                rig,
                id,
                &state.animation,
                self.animation_time(id),
                &params,
                &fades,
            )
            .0;
        if let Some(tongue) = self.tongues.get(&id) {
            let to_model =
                glam::Mat4::from_rotation_translation(state.rotation, state.origin).inverse();
            crate::ai::barnacle::pose_tongue(rig, tongue, to_model, &mut matrices);
        }
        matrices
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
    /// head_forwardback, and adds the twist of FACE events).
    pub fn actor_pose_values(&self, rig: &modkit_core::animation::Rig, id: usize) -> Vec<f32> {
        let mut params = rig.default_pose_values();
        let flexes = self.flex_controllers.get(&id);
        let flex = |name: &str| flexes.and_then(|v| v.get(name)).copied();
        let head = self.heads.get(&id).map(|h| h.goal);
        let twist = self.scene_actors.twists.get(&id);
        for (param, goal, controller) in [
            ("head_pitch", head.map(|g| g.x), "head_updown"),
            ("head_yaw", head.map(|g| g.y), "head_rightleft"),
            ("head_roll", head.map(|g| g.z), "head_tilt"),
            ("body_yaw", twist.map(|t| t.body), "body_rightleft"),
            ("spine_yaw", twist.map(|t| t.spine), "chest_rightleft"),
            ("neck_trans", None, "head_forwardback"),
            // MaintainLookTargets: gesture blend position from the gesture flexes.
            ("gesture_height", None, "gesture_updown"),
            ("gesture_width", None, "gesture_rightleft"),
        ] {
            let offset = flex(controller);
            if goal.is_none() && offset.is_none() {
                continue;
            }
            let value = goal.unwrap_or(0.) + offset.unwrap_or(0.);
            rig.set_pose(&mut params, param, value);
        }
        let move_yaw = self
            .states
            .get(id)
            .and_then(|s| s.movement_animation.as_ref());
        if let Some(m) = move_yaw {
            rig.set_pose(&mut params, "move_yaw", m.move_yaw);
        }
        if let Some(pose) = self.parts.scanners.get(&id) {
            pose.apply(rig, &mut params);
        }
        if let Some(aim) = self.parts.cameras.get(&id) {
            aim.apply(rig, &mut params);
        }
        if let Some(looks) = self.parts.vehicles.get(&id) {
            looks.apply(rig, &mut params);
        }
        self.parts.helicopters.pose(id, rig, &mut params);
        self.parts.dropships.pose(id, rig, &mut params);
        if let Some(gun) = self.parts.guns.get(&id) {
            gun.apply(rig, &mut params);
        }
        if let Some(car) = self.parts.cars.get(&id) {
            car.apply(rig, &mut params);
        }
        if let Some(open) = self.parts.manhack_panels.get(&id) {
            for (name, open) in crate::ai::manhack::PANELS.into_iter().zip(open) {
                rig.set_pose(&mut params, name, *open);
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
        if let Some(twist) = self.scene_actors.twists.get(&id) {
            hash = mix(mix(hash, twist.spine), twist.body);
        }
        if let Some(pose) = self.parts.scanners.get(&id) {
            hash = pose.values().into_iter().fold(hash, mix);
        }
        if let Some(aim) = self.parts.cameras.get(&id) {
            hash = mix(mix(hash, aim.yaw), aim.pitch);
        }
        if let Some(looks) = self.parts.vehicles.get(&id) {
            hash = looks.values().map(|v| v.1).into_iter().fold(hash, mix);
        }
        if self.parts.helicopters.machines.contains_key(&id) {
            hash = (self.parts.helicopters.pose_values(id).into_iter()).fold(hash, mix);
        }
        if let Some(values) = self.parts.dropships.pose_values(id) {
            hash = values.into_iter().fold(hash, mix);
        }
        if let Some(gun) = self.parts.guns.get(&id) {
            hash = mix(mix(hash, gun.yaw.1), gun.pitch.1);
        }
        if let Some(car) = self.parts.cars.get(&id) {
            hash = car.values().map(|v| v.1).fold(hash, mix);
        }
        if let Some(open) = self.parts.manhack_panels.get(&id) {
            hash = open.iter().copied().fold(hash, mix);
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
}
