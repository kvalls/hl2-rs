//! Publishes the ground motor step and advances the locomotion pose.
use super::{angle_diff, clamp_yaw};
use crate::entities::{MovementAnimation, Scene};
use crate::npc::MotorStep;
use crate::physics;
use glam::Vec3;

impl Scene {
    /// A step without a stride of its own, by an actor that turns 45 degrees a think.
    #[cfg(test)]
    pub(crate) fn apply_movement(
        &mut self,
        key: crate::npc::GoalKey,
        feet: Vec3,
        yaw_degrees: f32,
        animation: Option<(&str, f32)>,
        progress: impl Into<crate::npc::Progress>,
    ) {
        let step = MotorStep {
            feet,
            yaw_degrees,
            animation,
            progress: progress.into(),
            yaw_speed: 450.,
            facing: None,
            stride: None,
        };
        self.apply_motor_step(key, &step);
    }

    pub(crate) fn apply_motor_step(&mut self, key: crate::npc::GoalKey, step: &MotorStep) {
        let &MotorStep {
            feet,
            yaw_degrees,
            animation,
            progress,
            yaw_speed,
            facing: planned,
            stride,
        } = step;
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
        // CAI_Motor::MoveFacing/UpdateYaw: the body turns toward the path direction at the
        // class's yaw speed (`npc/turning.rs`); move_yaw keeps the legs on the path.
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
                facing.or(planned).unwrap_or(yaw_degrees),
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
