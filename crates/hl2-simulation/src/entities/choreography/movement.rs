//! Publishes the ground motor step and advances the locomotion pose.
use super::{angle_diff, clamp_yaw};
use crate::entities::{MovementAnimation, Scene, SceneMoveCommand};
use crate::npc::{GoalKey, MotorStep};
use crate::physics;
use glam::Vec3;
use source_assets::scenes::ChoreoScene;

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
        // CBaseFlex::ProcessSequenceSceneEvent: a scene's sequence fades out while its actor still
        // walks for the scene and shows once he has arrived.
        let posed = (state.scene_animation.as_ref())
            .is_some_and(|sequence| sequence.owner != key.scene || ready.arrived);
        if state.killed
            || state.scripted_by.is_some()
            || posed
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
        // Facing targets (a scene's FACE events, move and shoot) take their share of the turn
        // where the walk has a move_yaw to keep the legs on the path with.
        let planned = planned.unwrap_or(yaw_degrees);
        let fallback = self.states[key.actor]
            .ai_move_facing
            .filter(|f| self.time < f.until && key.scene == crate::npc::AI_SCENE)
            .map(|f| f.ideal_yaw(feet, planned))
            .unwrap_or(planned);
        let ideal = if stride.is_some() || key.scene == crate::npc::AI_SCENE {
            state.facing.yaw(self.time, feet, fallback)
        } else {
            planned
        };
        // The step that arrives has no animation; it turns on like the others.
        let body = clamp_yaw(yaw_speed * self.tick_dt, current, ideal);
        let move_yaw = angle_diff(yaw_degrees, body);
        let origin = state.origin;
        self.states[key.actor].origin = feet;
        self.states[key.actor].rotation = physics::angles(Vec3::new(0., body, 0.));
        self.states[key.actor].ai_turn = None;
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
        } else if !(progress.arrived && self.script_awaits(key)) {
            self.restore_movement_animation(key.actor);
        }
        if progress.arrived && self.outlasts_scene(key) {
            self.stop_scene_walk(key);
        }
    }

    pub(in crate::entities) fn restore_movement_animation(&mut self, actor: usize) {
        let state = &mut self.states[actor];
        if let Some(previous) = state.movement_animation.take() {
            // A full-body sequence (it ends the walk's animation first) or a scripted owner may
            // have taken over since the last update.
            if state.animation == previous.sequence && state.scripted_by.is_none() {
                state.animation = previous.previous;
                state.animation_started = previous.previous_started;
                state.animation_done = previous.previous_done;
                self.transitions.walked(actor, previous.sequence);
            }
        }
    }

    /// CBaseFlex::ClearSceneEvent of a MOVETO: a canceled scene stops its walks; one that is over
    /// (`over`) only those that end at a distance from their target, the others go on to their
    /// mark (d1_trainstation_01's Barney runs back to his desk after security_04).
    pub(super) fn end_scene_walks(&mut self, owner: usize, over: Option<&ChoreoScene>) {
        let ends: Vec<GoalKey> = (self.movement_ready.iter())
            .filter(|(key, walk)| {
                let goes_on =
                    |scene: &ChoreoScene| !walk.arrived && scene.events[key.event].distance <= 0.;
                key.scene == owner && !over.is_some_and(goes_on)
            })
            .map(|(key, _)| *key)
            .collect();
        for key in ends {
            self.stop_scene_walk(key);
        }
    }

    /// Whether the scene of this walk is over (scripts and the AI end their own).
    fn outlasts_scene(&self, key: GoalKey) -> bool {
        (self.choreography.get(&key.scene)).is_some_and(|scene| scene.playback.is_none())
    }

    /// A scene's walk is about to be asked for.
    pub(in crate::entities) fn await_walk(&mut self, key: GoalKey) {
        self.stop_leftover_walks(key.actor);
        self.movement_ready.insert(key, Default::default());
    }

    /// The actor's next scene or script takes over from a walk that outlasted its scene.
    pub(in crate::entities) fn stop_leftover_walks(&mut self, actor: usize) {
        let left: Vec<GoalKey> = (self.movement_ready.keys())
            .filter(|key| key.actor == actor && self.outlasts_scene(**key))
            .copied()
            .collect();
        for key in left {
            self.stop_scene_walk(key);
        }
    }

    fn stop_scene_walk(&mut self, key: GoalKey) {
        self.movement_ready.remove(&key);
        self.movement_commands.push(SceneMoveCommand::Cancel(key));
        let walks =
            (self.states[key.actor].movement_animation.as_ref()).is_some_and(|m| m.key == key);
        if walks {
            self.restore_movement_animation(key.actor);
        }
    }
}
