//! How fast an NPC turns its body while it walks, and what a tick of its walk hands to the pose.
//!
//! Source SDK `game/server/ai_motor.cpp` (MoveFacing, UpdateYaw): a walking NPC turns to its path
//! at MaxYawSpeed degrees per tenth of a second, and move_yaw keeps its legs on the path until it
//! faces it. The value is the class's (`MaxYawSpeed` of each NPC). Everyone with the blended motor
//! and no table of its own turns at 15 as it moves (`ai_blended_movement.h` CAI_BlendingHost,
//! `ai_blended_movement.cpp` OverrideMaxYawSpeed); the rest have CAI_BaseNPC's 45.
use super::{blended::Accel, Controller, DirectionalStride, MoveStyle, MoveUpdate, Progress};
use crate::ai::{headcrab, zombie};
use glam::Vec3;

/// Degrees a second for ACT_WALK, for ACT_RUN, and for what else moves an NPC (the aiming
/// activities of move and shoot, a scene's custom move).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TurnRates {
    walk: f32,
    run: f32,
    other: f32,
}

impl Default for TurnRates {
    /// CAI_BaseNPC::MaxYawSpeed.
    fn default() -> Self {
        Self::all(45.)
    }
}

impl TurnRates {
    fn all(speed: f32) -> Self {
        Self::new(speed, speed, speed)
    }

    /// From degrees per tenth of a second, as the SDK has them.
    fn new(walk: f32, run: f32, other: f32) -> Self {
        Self {
            walk: walk * 10.,
            run: run * 10.,
            other: other * 10.,
        }
    }

    fn by_activity(speed: impl Fn(&str) -> f32) -> Self {
        Self::new(speed("ACT_WALK"), speed("ACT_RUN"), speed(""))
    }

    pub(crate) fn for_class(class: &str) -> Self {
        match class {
            "npc_metropolice" => Self::new(25., 15., 45.),
            "npc_combine_s" => Self::new(25., 15., 35.),
            "npc_vortigaunt" => Self::new(35., 45., 35.),
            "npc_antlion" => Self::new(16., 32., 32.),
            "npc_antlionguard" => Self::all(20.),
            "npc_strider" => Self::all(10.),
            "npc_stalker" => Self::new(160., 280., 160.),
            "generic_actor" | "monster_generic" => Self::all(90.),
            "npc_fastzombie" | "npc_fastzombie_torso" => {
                Self::by_activity(zombie::fast::max_yaw_speed)
            }
            "npc_headcrab_fast" => Self::by_activity(headcrab::fast_max_yaw_speed),
            _ if headcrab::is_headcrab_class(class) => {
                let black = class != "npc_headcrab";
                Self::by_activity(|activity| headcrab::max_yaw_speed(activity, black))
            }
            _ if Accel::for_class(class).is_some() => Self::all(15.),
            _ => Self::default(),
        }
    }

    fn of(self, style: MoveStyle, aiming: bool) -> f32 {
        match style {
            MoveStyle::Walk if !aiming => self.walk,
            MoveStyle::Run if !aiming => self.run,
            _ => self.other,
        }
    }
}

/// One tick of a walk as the scene shows it.
pub(crate) struct MotorStep<'a> {
    pub feet: Vec3,
    /// The path's direction.
    pub yaw_degrees: f32,
    pub animation: Option<(&'a str, f32)>,
    pub progress: Progress,
    /// Degrees a second the body turns to the path.
    pub yaw_speed: f32,
    /// Where the blended motor turns the body instead (`blended::turns`).
    pub facing: Option<f32>,
    /// The played walk's directional stride and the actor's scale.
    pub stride: Option<(&'a DirectionalStride, f32)>,
}

impl Controller {
    /// The class decides how the motor speeds up and how fast the body turns.
    pub fn set_class(&mut self, entity: usize, class: &str) {
        if let Some(actor) = self.actors.get_mut(&entity) {
            actor.accel = Accel::for_class(class);
            actor.turning = TurnRates::for_class(class);
        }
    }

    pub(crate) fn motor_step<'a>(&'a self, update: &'a MoveUpdate) -> MotorStep<'a> {
        let animation = update.sequence.as_deref();
        let animation = animation.map(|name| (name, update.animation_time));
        let actor = self.actors.get(&update.key.actor);
        let goal = self.goals.get(&update.key);
        MotorStep {
            feet: update.feet,
            yaw_degrees: update.yaw_degrees,
            animation,
            progress: update.progress(),
            yaw_speed: actor
                .zip(goal)
                .map_or(TurnRates::default().walk, |(actor, goal)| {
                    let style = actor.locomotion.resolved(goal.request.style);
                    actor.turning.of(style, actor.aiming)
                }),
            facing: goal.and_then(|goal| goal.motor.facing),
            stride: animation.and_then(|(name, _)| self.movement_stride(update.key, name)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_npcs_turn_at_their_class_speed() {
        let of = |class: &str, style, aiming| TurnRates::for_class(class).of(style, aiming);
        // CAI_BlendingHost: whoever has the blended motor and no table of its own.
        for class in ["npc_barney", "npc_citizen", "npc_alyx", "npc_zombie"] {
            assert_eq!(of(class, MoveStyle::Walk, false), 150., "{class}");
            assert_eq!(of(class, MoveStyle::Run, true), 150., "{class}");
        }
        assert_eq!(of("npc_metropolice", MoveStyle::Walk, false), 250.);
        assert_eq!(of("npc_metropolice", MoveStyle::Run, false), 150.);
        // ACT_RUN_AIM has no row in the tables of the police and the soldiers.
        assert_eq!(of("npc_metropolice", MoveStyle::Run, true), 450.);
        assert_eq!(of("npc_combine_s", MoveStyle::Run, true), 350.);
        assert_eq!(of("npc_fastzombie", MoveStyle::Run, false), 1600.);
        assert_eq!(of("npc_headcrab_black", MoveStyle::Run, false), 100.);
        assert_eq!(of("npc_headcrab", MoveStyle::Walk, false), 200.);
        assert_eq!(of("npc_dog_without_a_table", MoveStyle::Walk, false), 450.);
    }
}
