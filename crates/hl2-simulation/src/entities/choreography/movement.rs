//! Publishes the ground motor step and advances the locomotion pose.
use super::{angle_diff, clamp_yaw};
use crate::entities::{MovementAnimation, Scene};
use crate::physics;
use glam::Vec3;

impl Scene {
    pub fn apply_movement(
        &mut self,
        key: crate::npc::GoalKey,
        feet: Vec3,
        yaw_degrees: f32,
        animation: Option<(&str, f32)>,
        progress: impl Into<crate::npc::Progress>,
    ) {
        self.apply_movement_with_stride(key, feet, yaw_degrees, animation, progress.into(), None);
    }

    pub(crate) fn apply_movement_with_stride(
        &mut self,
        key: crate::npc::GoalKey,
        feet: Vec3,
        yaw_degrees: f32,
        animation: Option<(&str, f32)>,
        progress: crate::npc::Progress,
        stride: Option<(&crate::npc::DirectionalStride, f32)>,
    ) {
        let Some(ready) = self.movement_ready.get_mut(&key) else {
            return;
        };
        let state = &self.states[key.actor];
        if state
            .movement_animation
            .as_ref()
            .is_some_and(|m| m.key != key)
        {
            *ready = progress;
            return;
        }
        if state.killed
            || state.scripted_by.is_some()
            || state.scene_animation.is_some()
            || !feet.is_finite()
            || !yaw_degrees.is_finite()
        {
            *ready = Default::default();
            self.restore_movement_animation(key.actor);
            return;
        }
        *ready = progress;
        // CAI_Motor::MoveFacing/UpdateYaw: the body turns toward the path direction at
        // MaxYawSpeed x 10 degrees per second; move_yaw keeps the legs on the path.
        // AI goals belong to npc_metropolice (CNPC_MetroPolice::MaxYawSpeed: ACT_RUN 15,
        // ACT_WALK 25); scene moves keep the CAI_BaseNPC default 45.
        let yaw_speed = match animation.map(|(sequence, _)| sequence) {
            Some("run_all") if key.scene == crate::npc::AI_SCENE => 150.,
            Some("walk_all") if key.scene == crate::npc::AI_SCENE => 250.,
            _ => 450.,
        };
        let forward = self.states[key.actor].rotation * Vec3::X;
        let current = forward.y.atan2(forward.x).to_degrees();
        // CAI_BaseNPC::OverrideMoveFacing: an active facing target (move and shoot) turns
        // the body toward it instead of the path.
        let facing = self.states[key.actor]
            .ai_move_facing
            .filter(|(_, until)| self.time < *until && key.scene == crate::npc::AI_SCENE)
            .map(|(point, _)| {
                let d = point - feet;
                d.y.atan2(d.x).to_degrees()
            });
        let body = if animation.is_some() {
            clamp_yaw(
                yaw_speed * self.tick_dt,
                current,
                facing.unwrap_or(yaw_degrees),
            )
        } else {
            yaw_degrees
        };
        let move_yaw = angle_diff(yaw_degrees, body);
        let origin = state.origin;
        self.states[key.actor].origin = feet;
        self.states[key.actor].rotation = physics::angles(Vec3::new(0., body, 0.));
        if let Some((sequence, elapsed)) = animation {
            let previous = self.states[key.actor]
                .movement_animation
                .as_ref()
                .filter(|m| m.sequence == sequence);
            let elapsed = stride
                .and_then(|(stride, scale)| {
                    stride.seconds_for_step((feet - origin).truncate().length(), move_yaw, scale)
                })
                .map_or(elapsed, |step| previous.map_or(0., |m| m.elapsed) + step);
            if previous.is_none_or(|m| m.key != key) {
                self.restore_movement_animation(key.actor);
                let state = &mut self.states[key.actor];
                state.movement_animation = Some(MovementAnimation {
                    key,
                    sequence: sequence.into(),
                    elapsed,
                    move_yaw,
                    previous: state.animation.clone(),
                    previous_started: state.animation_started,
                    previous_done: state.animation_done,
                });
                state.animation = sequence.into();
                state.animation_done = None;
            } else if let Some(m) = &mut self.states[key.actor].movement_animation {
                m.elapsed = elapsed;
                m.move_yaw = move_yaw;
            }
        } else {
            self.restore_movement_animation(key.actor);
        }
    }
}
