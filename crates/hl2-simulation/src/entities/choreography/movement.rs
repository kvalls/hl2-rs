//! Publishes the ground motor step and advances the locomotion pose.
use super::{angle_diff, clamp_yaw};
use crate::entities::{MovementAnimation, Scene};
use crate::physics;
use glam::Vec3;

/// CAI_BaseNPC::AddFacingTarget: what a moving NPC's body turns to instead of its path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveFacing {
    pub point: Vec3,
    /// Scene time it lapses at.
    pub until: f64,
    /// CNPC_BaseZombie::OverrideMoveFacing: only a near enemy turns the body, in full from half
    /// of `ZOMBIE_TURNS` on.
    pub zombie: bool,
}

/// The distance a zombie starts to turn toward its enemy at.
const ZOMBIE_TURNS: f32 = 256.;

impl MoveFacing {
    /// The body's ideal yaw at `feet` on a path toward `path_yaw`.
    fn ideal_yaw(self, feet: Vec3, path_yaw: f32) -> f32 {
        let d = (self.point - feet).truncate();
        let yaw = d.y.atan2(d.x).to_degrees();
        if !self.zombie {
            return yaw;
        }
        let share = (2. - 2. * d.length() / ZOMBIE_TURNS).clamp(0., 1.);
        path_yaw + angle_diff(yaw, path_yaw) * share
    }
}

impl Scene {
    pub fn apply_movement(
        &mut self,
        key: crate::npc::GoalKey,
        feet: Vec3,
        yaw_degrees: f32,
        animation: Option<(&str, f32)>,
        arrived: bool,
    ) {
        let gait = crate::npc::Gait::default();
        self.apply_gait(key, feet, yaw_degrees, animation, arrived, &gait);
    }

    pub(crate) fn apply_gait(
        &mut self,
        key: crate::npc::GoalKey,
        feet: Vec3,
        yaw_degrees: f32,
        animation: Option<(&str, f32)>,
        arrived: bool,
        gait: &crate::npc::Gait<'_>,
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
            *ready = arrived;
            return;
        }
        if state.killed
            || state.scripted_by.is_some()
            || state.scene_animation.is_some()
            || !feet.is_finite()
            || !yaw_degrees.is_finite()
        {
            *ready = false;
            self.restore_movement_animation(key.actor);
            return;
        }
        *ready = arrived;
        // CAI_Motor::MoveFacing/UpdateYaw: the body turns toward the path direction at
        // the class's MaxYawSpeed (`ai::turn`); move_yaw keeps the legs on the path.
        let forward = self.states[key.actor].rotation * Vec3::X;
        let current = forward.y.atan2(forward.x).to_degrees();
        // CAI_BaseNPC::OverrideMoveFacing: an active facing target (move and shoot) turns
        // the body toward it instead of the path. Without a move_yaw blend the legs cannot
        // leave the body's direction, so MoveFacing turns to the path and ignores targets.
        let facing = self.states[key.actor]
            .ai_move_facing
            .filter(|f| {
                !gait.faces_path && self.time < f.until && key.scene == crate::npc::AI_SCENE
            })
            .map(|f| f.ideal_yaw(feet, yaw_degrees));
        let body = if animation.is_some() {
            clamp_yaw(
                gait.yaw_rate * self.tick_dt,
                current,
                facing.unwrap_or(yaw_degrees),
            )
        } else {
            yaw_degrees
        };
        let move_yaw = if gait.faces_path {
            0.
        } else {
            angle_diff(yaw_degrees, body)
        };
        let origin = state.origin;
        self.states[key.actor].origin = feet;
        self.states[key.actor].rotation = physics::angles(Vec3::new(0., body, 0.));
        self.states[key.actor].ai_turn = None;
        if let Some((sequence, elapsed)) = animation {
            let previous = self.states[key.actor]
                .movement_animation
                .as_ref()
                .filter(|m| m.sequence == sequence);
            let elapsed = gait
                .stride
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
