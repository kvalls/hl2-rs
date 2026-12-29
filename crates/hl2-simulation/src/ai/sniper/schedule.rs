//! Tasks and interruptions for the sniper's schedules (Source SDK proto_sniper.cpp).
use serde::Serialize;

/// The conditions his schedules know.
pub(super) mod cond {
    pub const NEW_ENEMY: u32 = 1;
    pub const ENEMY_DEAD: u32 = 1 << 1;
    pub const SEE_ENEMY: u32 = 1 << 2;
    pub const OCCLUDED: u32 = 1 << 3;
    pub const HEAR_DANGER: u32 = 1 << 4;
    /// COND_CAN_RANGE_ATTACK1.
    pub const CAN_SHOOT: u32 = 1 << 5;
    /// The COND_SNIPER_* ones.
    pub const CAN_DECOY: u32 = 1 << 6;
    pub const SUPPRESSED: u32 = 1 << 7;
    pub const ENABLED: u32 = 1 << 8;
    pub const DISABLED: u32 = 1 << 9;
    pub const FRUSTRATED: u32 = 1 << 10;
    pub const SWEEP: u32 = 1 << 11;
    pub const NO_SHOT: u32 = 1 << 12;
}
use cond::{
    CAN_DECOY, CAN_SHOOT, DISABLED, ENABLED, ENEMY_DEAD, FRUSTRATED, HEAR_DANGER, NEW_ENEMY,
    NO_SHOT, OCCLUDED, SEE_ENEMY, SUPPRESSED, SWEEP,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) enum Schedule {
    Scan,
    /// He has an enemy he cannot shoot yet.
    Camp,
    Attack,
    SnapShot,
    Reload,
    Decoy,
    Suppressed,
    DisabledWait,
    /// Fire beside an enemy in cover.
    Beside,
    Sweep,
    /// SWEEP_TARGET_NOINTERRUPT.
    SweepOn,
    NoClearShot,
    PlayerDead,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    /// TASK_WAIT_INDEFINITE.
    Watch,
    Wait(f32),
    Reload,
    PaintEnemy,
    PaintDecoy,
    PaintBeside,
    PaintNoShot,
    Sweep,
    /// TASK_SNIPER_PLAYER_DEAD.
    Remains,
    FireEnemy,
    FireCursor,
    FireDecoy,
    FireBeside,
}

impl Schedule {
    pub(super) fn steps(self) -> &'static [Step] {
        use Step::{
            FireBeside, FireCursor, FireDecoy, FireEnemy, PaintBeside, PaintDecoy, PaintEnemy,
            PaintNoShot, Remains, Wait, Watch,
        };
        match self {
            Self::Scan | Self::Camp => &[Watch],
            Self::Attack => &[PaintEnemy, FireEnemy],
            Self::SnapShot => &[FireCursor],
            Self::Reload => &[Step::Reload, Wait(1.)],
            Self::Decoy => &[PaintDecoy, FireDecoy],
            Self::Suppressed => &[Wait(2.)],
            Self::DisabledWait => &[Wait(0.5)],
            Self::Beside => &[Wait(2.), PaintBeside, PaintBeside, PaintBeside, FireBeside],
            Self::Sweep | Self::SweepOn => &[Step::Sweep],
            Self::NoClearShot => &[PaintNoShot, PaintNoShot, PaintNoShot, PaintNoShot],
            Self::PlayerDead => &[Remains],
        }
    }
    pub(super) fn interrupts(self) -> u32 {
        match self {
            Self::Scan => NEW_ENEMY | ENEMY_DEAD | HEAR_DANGER | DISABLED | SWEEP,
            Self::Camp => {
                NEW_ENEMY
                    | ENEMY_DEAD
                    | CAN_SHOOT
                    | CAN_DECOY
                    | SUPPRESSED
                    | HEAR_DANGER
                    | DISABLED
                    | FRUSTRATED
                    | SWEEP
            }
            Self::Attack => OCCLUDED | ENEMY_DEAD | HEAR_DANGER | DISABLED,
            Self::SnapShot => OCCLUDED | ENEMY_DEAD | NEW_ENEMY | HEAR_DANGER | DISABLED,
            Self::Reload => HEAR_DANGER,
            Self::Decoy => NEW_ENEMY | ENEMY_DEAD | HEAR_DANGER | CAN_SHOOT | DISABLED | SWEEP,
            Self::Suppressed | Self::PlayerDead => 0,
            Self::DisabledWait => ENABLED | NEW_ENEMY | ENEMY_DEAD,
            Self::Beside => {
                NEW_ENEMY | ENEMY_DEAD | DISABLED | CAN_SHOOT | SEE_ENEMY | HEAR_DANGER | SWEEP
            }
            Self::Sweep => NEW_ENEMY | DISABLED | CAN_SHOOT | HEAR_DANGER | NO_SHOT,
            Self::SweepOn => DISABLED,
            Self::NoClearShot => NEW_ENEMY | ENEMY_DEAD | DISABLED | CAN_SHOOT | HEAR_DANGER,
        }
    }
}
