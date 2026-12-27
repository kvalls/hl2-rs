//! MaxYawSpeed per class (degrees per tenth of a second): the one table for turns in place
//! and for the body's turn along a move (CAI_Motor::UpdateYaw).

/// A class's MaxYawSpeed table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turn {
    /// CAI_BaseNPC.
    #[default]
    Base,
    /// CAI_BlendedMotor::OverrideMaxYawSpeed: CAI_BlendingHost answers with it before the
    /// class's own table, so every blended class without its own override outside the host
    /// turns like this (citizens, Alyx, Barney, the classic, poison and zombine zombies).
    Blended,
    Metropolice,
    Combine,
    Vortigaunt,
    FastZombie,
    Headcrab,
    FastHeadcrab,
    BlackHeadcrab,
    Bird,
}

impl Turn {
    pub fn for_class(class: &str) -> Self {
        use super::bird;
        match class {
            "npc_metropolice" => Self::Metropolice,
            "npc_combine_s" => Self::Combine,
            "npc_vortigaunt" => Self::Vortigaunt,
            "npc_headcrab" => Self::Headcrab,
            "npc_headcrab_fast" => Self::FastHeadcrab,
            "npc_headcrab_black" | "npc_headcrab_poison" => Self::BlackHeadcrab,
            "npc_fastzombie" | "npc_fastzombie_torso" => Self::FastZombie,
            _ if bird::Kind::for_class(class).is_some() => Self::Bird,
            _ if crate::npc::blended::Accel::for_class(class).is_some() => Self::Blended,
            _ => Self::Base,
        }
    }

    /// MaxYawSpeed in `activity`, the class's untranslated one (GetActivity: ACT_RUN, never
    /// ACT_RUN_RIFLE); `moving` is the navigator's IsMoving.
    pub fn max_yaw_speed(self, activity: &str, moving: bool) -> f32 {
        let turning = matches!(activity, "ACT_TURN_LEFT" | "ACT_TURN_RIGHT");
        match (self, activity) {
            (Self::Base, _) => 45.,
            (Self::Blended, _) => {
                if moving && !turning {
                    15.
                } else {
                    45.
                }
            }
            (Self::Metropolice, _) if turning => 120.,
            (Self::Metropolice | Self::Combine, "ACT_RUN" | "ACT_RUN_HURT") => 15.,
            (Self::Metropolice, "ACT_WALK" | "ACT_WALK_CROUCH" | "ACT_RUN_CROUCH") => 25.,
            (Self::Metropolice, _) => 45.,
            (Self::Combine, "ACT_WALK" | "ACT_WALK_CROUCH") => 25.,
            (Self::Combine, _) if turning => 45.,
            (Self::Combine, _) => 35.,
            (Self::Vortigaunt, "ACT_RUN") => 45.,
            (Self::Vortigaunt, _) => 35.,
            (Self::FastZombie, _) if turning => 120.,
            (Self::FastZombie, "ACT_RUN") => 160.,
            (Self::FastZombie, "ACT_WALK" | "ACT_IDLE") => 25.,
            (Self::FastZombie, _) => 20.,
            (Self::Headcrab, "ACT_RUN" | "ACT_WALK") => 20.,
            (Self::Headcrab, _) if turning => 15.,
            (Self::FastHeadcrab, "ACT_RUN" | "ACT_WALK") => 150.,
            (Self::BlackHeadcrab, "ACT_RUN" | "ACT_WALK") => 10.,
            (Self::Headcrab | Self::BlackHeadcrab, _) => 30.,
            (Self::FastHeadcrab | Self::Bird, _) => 120.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_class_turns_at_its_own_rate() {
        for (class, walk, run, stand) in [
            ("npc_citizen", 15., 15., 45.),
            ("npc_kleiner", 15., 15., 45.),
            ("npc_metropolice", 25., 15., 45.),
            ("npc_combine_s", 25., 15., 35.),
            ("npc_vortigaunt", 35., 45., 35.),
            ("npc_zombie", 15., 15., 45.),
            ("npc_zombie_torso", 15., 15., 45.),
            ("npc_poisonzombie", 15., 15., 45.),
            ("npc_fastzombie", 25., 160., 25.),
            ("npc_headcrab", 20., 20., 30.),
            ("npc_headcrab_fast", 150., 150., 120.),
            ("npc_headcrab_black", 10., 10., 30.),
            ("npc_headcrab_poison", 10., 10., 30.),
            ("npc_crow", 120., 120., 120.),
            ("npc_generic", 45., 45., 45.),
        ] {
            let turn = Turn::for_class(class);
            assert_eq!(turn.max_yaw_speed("ACT_WALK", true), walk, "{class}");
            assert_eq!(turn.max_yaw_speed("ACT_RUN", true), run, "{class}");
            assert_eq!(turn.max_yaw_speed("ACT_IDLE", false), stand, "{class}");
        }
        // Move and shoot is its own activity: soldiers and cops swing around faster.
        let aim = |class| Turn::for_class(class).max_yaw_speed("ACT_RUN_AIM", true);
        assert_eq!(aim("npc_combine_s"), 35.);
        assert_eq!(aim("npc_metropolice"), 45.);
        let turn = |class| Turn::for_class(class).max_yaw_speed("ACT_TURN_LEFT", true);
        assert_eq!(turn("npc_citizen"), 45.);
        assert_eq!(turn("npc_headcrab"), 15.);
    }
}
