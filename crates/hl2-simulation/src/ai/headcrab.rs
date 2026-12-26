//! npc_headcrab (CBaseHeadcrab + CHeadcrab, SDK npc_headcrab.cpp): the classic crab's leap
//! attack (RangeAttack1Conditions, SCHED_HEADCRAB_RANGE_ATTACK1, the JUMP_TELEGRAPH and
//! JUMPATTACK events, JumpAttack, LeapTouch), its sounds and turn rates; CBlackHeadcrab and
//! CFastHeadcrab (sounds, turn rates, selection, its leap schedule, its sight limit; the
//! fast crab's stop-and-go run mode is not modeled yet). Not modeled yet: burrowing, ceiling hanging, canisters, drowning, hopping off NPCs,
//! harassing hops, barnacles, bites on NPCs (the leap's touch tests the player only).
use super::assault::Assault;
use super::conditions::{
    Cond, Conditions, COND_CAN_RANGE_ATTACK1, COND_HEAVY_DAMAGE, COND_LIGHT_DAMAGE,
    COND_NOT_FACING_ATTACK, COND_SEE_ENEMY, COND_TOO_CLOSE_TO_ATTACK, COND_TOO_FAR_TO_ATTACK,
};
use super::metropolice::CopRequest;
use super::schedule::{
    base_select_schedule, AiNpc, Behavior, Context, Motor, Schedule, Schedules, TaskArg,
    TaskStatus, MEMORY_FLINCHED, MEMORY_INCOVER,
};
use super::squad::{ATTACK_SLOTS, LAST_SHARED_SQUADSLOT};
use glam::Vec3;
use serde::Serialize;

/// SQUAD_SLOT_ENGAGE1..4 of the fast crabs.
const ENGAGE_SLOTS: std::ops::RangeInclusive<i32> =
    LAST_SHARED_SQUADSLOT..=LAST_SHARED_SQUADSLOT + 3;
/// HEADCRAB_MIN_JUMP_DIST / HEADCRAB_MAX_JUMP_DIST.
pub const MIN_JUMP_DIST: f32 = 48.;
pub const MAX_JUMP_DIST: f32 = 256.;
/// m_flFieldOfView (CBaseHeadcrab::Spawn).
pub const FIELD_OF_VIEW: f32 = 0.5;
/// HEADCRAB_IGNORE_WORLD_COLLISION_TIME: the leap's touch ignores solids this long.
pub const IGNORE_WORLD_COLLISION_TIME: f64 = 0.5;
/// A leap that ran into something solid delays the next one this long (RunTask).
pub const FAILED_ATTACK_DELAY: f64 = 1.2;
/// SetViewOffset(Vector(6, 0, 11)).
pub const EYE_HEIGHT: f32 = 11.;
pub const AE_JUMPATTACK: &str = "AE_HEADCRAB_JUMPATTACK";
pub const AE_JUMP_TELEGRAPH: &str = "AE_HEADCRAB_JUMP_TELEGRAPH";
/// CBlackHeadcrab events (headcrabblack.mdl flinch1 at 0.235, Scurry, Threatdisplay).
pub const AE_FLINCH_HOP: &str = "AE_POISONHEADCRAB_FLINCH_HOP";
pub const AE_POISON_FOOTSTEP: &str = "AE_POISONHEADCRAB_FOOTSTEP";
pub const AE_POISON_THREAT_SOUND: &str = "AE_POISONHEADCRAB_THREAT_SOUND";
/// ACT_BLACKHEADCRAB_RUN_PANIC (Scurry): CBlackHeadcrab::NPC_TranslateActivity of
/// ACT_RUN/ACT_WALK while panicking or burning; the locomotion variant's key.
pub const RUN_PANIC: &str = "ACT_BLACKHEADCRAB_RUN_PANIC";
/// Every sound cue this class emits (the host preloads them).
pub const SOUNDS: &[&str] = &[
    "NPC_HeadCrab.Idle",
    "NPC_HeadCrab.Alert",
    "NPC_HeadCrab.Pain",
    "NPC_HeadCrab.Die",
    "NPC_Headcrab.Attack",
    "NPC_HeadCrab.Bite",
    "NPC_BlackHeadcrab.Telegraph",
    "NPC_BlackHeadcrab.Attack",
    "NPC_BlackHeadcrab.Bite",
    "NPC_BlackHeadcrab.Pain",
    "NPC_BlackHeadcrab.Die",
    "NPC_BlackHeadcrab.Threat",
    "NPC_BlackHeadcrab.Alert",
    "NPC_BlackHeadcrab.Footstep",
    "NPC_BlackHeadcrab.FootstepWalk",
    "NPC_FastHeadcrab.Idle",
    "NPC_FastHeadcrab.Alert",
    "NPC_FastHeadcrab.Pain",
    "NPC_FastHeadcrab.Die",
    "NPC_FastHeadcrab.Bite",
    "NPC_FastHeadcrab.Attack",
];

/// CBaseHeadcrab::JumpAttack's velocity toward `target` (not a random hop): the arc's
/// height is the target's height above the origin clamped to 16..120 (400 when thrown),
/// plus 8 under 32 so the impact comes on the way down; the horizontal speed reaches the
/// target in that flight time; the whole capped at 650 u/s (1000 thrown).
pub fn jump_velocity(origin: Vec3, target: Vec3, gravity: f32, thrown: bool) -> Vec3 {
    let gravity = gravity.max(1.);
    let mut height = target.z - origin.z;
    if height < 16. {
        height = 16.;
    } else {
        height = height.min(if thrown { 400. } else { 120. });
    }
    let additional = if height < 32. { 8. } else { 0. };
    height += additional;
    let speed = (2. * gravity * height).sqrt();
    let time = speed / gravity + (2. * additional / gravity).sqrt();
    let mut velocity = (target - origin) / time;
    velocity.z = speed;
    let max = if thrown { 1000. } else { 650. };
    let length = velocity.length();
    if length > max {
        velocity *= max / length;
    }
    velocity
}
/// JumpAttack(bRandomJump): a hop along the facing (yaw in degrees) at 350 u/s.
pub fn random_hop(yaw: f32) -> Vec3 {
    let y = yaw.to_radians();
    Vec3::new(y.cos(), y.sin(), 1.) * 350.
}
/// The leap's facts for RangeAttack1Conditions.
#[derive(Clone, Copy, Debug)]
pub struct LeapCheck {
    /// m_flNextAttack has passed.
    pub ready: bool,
    pub on_ground: bool,
    /// 2D facing dot toward the enemy.
    pub dot: f32,
    /// EnemyDistance.
    pub distance: f32,
    /// The trace from its eyes to the enemy's eyes reaches the enemy.
    pub clear: bool,
    /// The enemy's eyes are more than 36 above its origin and a short hull trace toward
    /// them hits something else.
    pub high_blocked: bool,
}
/// CBaseHeadcrab::RangeAttack1Conditions (not burrowed). None is COND_NONE.
pub fn range_condition(check: LeapCheck) -> Option<Cond> {
    if !check.ready || !check.on_ground {
        return None;
    }
    if check.dot < 0.65 {
        return Some(COND_NOT_FACING_ATTACK);
    }
    if check.distance < MIN_JUMP_DIST {
        return Some(COND_TOO_CLOSE_TO_ATTACK);
    }
    if check.distance > MAX_JUMP_DIST {
        return Some(COND_TOO_FAR_TO_ATTACK);
    }
    if !check.clear {
        return None;
    }
    if check.high_blocked {
        return Some(COND_TOO_CLOSE_TO_ATTACK);
    }
    Some(COND_CAN_RANGE_ATTACK1)
}
/// CBlackHeadcrab::JumpFlinch's velocity: `forward` x 4 (or U(-4, 4) on both axes) with
/// the upright up.z of 1, all times U(40, 80). `rolls` are three U(0, 1) draws.
pub fn jump_flinch(forward: Option<Vec3>, rolls: [f32; 3]) -> Vec3 {
    let direction = match forward {
        Some(f) => Vec3::new(f.x * 4., f.y * 4., 1.),
        None => Vec3::new(rolls[0] * 8. - 4., rolls[1] * 8. - 4., 1.),
    };
    direction * (40. + 40. * rolls[2])
}
/// CFastHeadcrab::MaxYawSpeed: 150 running or walking, else 120.
pub fn fast_max_yaw_speed(activity: &str) -> f32 {
    match activity {
        "ACT_RUN" | "ACT_WALK" => 150.,
        _ => 120.,
    }
}
/// CFastHeadcrab::PrescheduleThink's run mode (HEADCRAB_RUNMODE_*), one step per think
/// while a navigation goal is active: start a run at playback rate 0.5, +0.1 per think
/// to 1.0, full speed for U(0.1, 1) s, -0.1 per think back to 0.5, then stand in ACT_IDLE
/// for U(0.2, 0.5) s and run again. The ground speed is the run's times `rate`; the
/// SetActivity calls at the pause's ends reset the rate to 1 (ResetSequenceInfo), so the
/// idle plays at full rate and the first think after a pause runs at full speed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum RunMode {
    Idle,
    Accelerate,
    FullSpeed { until: f64 },
    Decelerate,
    Pause { until: f64 },
}
/// HEADCRAB_RUN_MINSPEED / HEADCRAB_RUN_MAXSPEED / HEADCRAB_ACCELERATION.
pub const RUN_MIN_RATE: f32 = 0.5;
pub const RUN_MAX_RATE: f32 = 1.0;
pub const RUN_ACCELERATION: f32 = 0.1;
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RunState {
    pub mode: RunMode,
    /// m_flPlaybackRate.
    pub rate: f32,
}
impl Default for RunState {
    fn default() -> Self {
        Self {
            mode: RunMode::Idle,
            rate: 1.,
        }
    }
}
impl RunState {
    /// One think with a navigation goal (`running`: the activity is ACT_RUN; `roll` is a
    /// U(0, 1) draw for the timers). Returns true while it should stand in ACT_IDLE.
    pub fn think(&mut self, now: f64, running: bool, roll: f32) -> bool {
        match self.mode {
            RunMode::Idle => {
                if running {
                    self.mode = RunMode::Accelerate;
                    self.rate = RUN_MIN_RATE;
                }
            }
            RunMode::FullSpeed { until } => {
                if now > until {
                    self.mode = RunMode::Decelerate;
                }
            }
            RunMode::Accelerate => {
                if self.rate < RUN_MAX_RATE {
                    self.rate += RUN_ACCELERATION;
                }
                if self.rate >= RUN_MAX_RATE - 1e-4 {
                    self.rate = RUN_MAX_RATE;
                    self.mode = RunMode::FullSpeed {
                        until: now + 0.1 + 0.9 * f64::from(roll),
                    };
                }
            }
            RunMode::Decelerate => {
                self.rate -= RUN_ACCELERATION;
                if self.rate <= RUN_MIN_RATE + 1e-4 {
                    // SetActivity(ACT_IDLE): ResetSequenceInfo restores the rate.
                    self.rate = RUN_MAX_RATE;
                    self.mode = RunMode::Pause {
                        until: now + 0.2 + 0.3 * f64::from(roll),
                    };
                }
            }
            RunMode::Pause { until } => {
                if now > until {
                    // SetActivity(ACT_RUN): back to the run at full rate until the next think.
                    self.mode = RunMode::Idle;
                    self.rate = RUN_MAX_RATE;
                }
            }
        }
        matches!(self.mode, RunMode::Pause { .. })
    }
    /// A think without an active navigation goal: the pause timer expires (m_flPauseTime =
    /// now - 1) and the mode carries over to the next goal. The crab plays other sequences
    /// meanwhile (the leap, idles), whose SetActivity resets the rate to 1: an interrupted
    /// acceleration resumes at full speed.
    pub fn no_goal(&mut self, now: f64) {
        if let RunMode::Pause { until } = &mut self.mode {
            *until = until.min(now - 1.);
        }
        self.rate = RUN_MAX_RATE;
    }
}
/// CFastHeadcrab::QuerySeeEntity (not on a ceiling): outside combat it does not see
/// anything whose origin is 150 or more units above or below its own.
pub fn fast_sees_height(combat: bool, own_z: f32, other_z: f32) -> bool {
    combat || (other_z - own_z).abs() < 150.
}
/// CHeadcrab::MaxYawSpeed; CBlackHeadcrab::MaxYawSpeed (`black`: 10 moving, else 30).
pub fn max_yaw_speed(activity: &str, black: bool) -> f32 {
    match (activity, black) {
        ("ACT_RUN" | "ACT_WALK", false) => 20.,
        ("ACT_RUN" | "ACT_WALK", true) => 10.,
        ("ACT_TURN_LEFT" | "ACT_TURN_RIGHT", false) => 15.,
        _ => 30.,
    }
}
/// CBlackHeadcrab::TouchDamage (HL2, not episodic): the bite's damage, cut to leave one
/// health when it would kill, then DMG_POISON of all but one health; nothing below two.
/// Returns (bite, poison).
pub fn poison_bite(bite: f32, health: f32) -> Option<(f32, f32)> {
    if health <= 1. {
        return None;
    }
    let first = if bite >= health { health - 1. } else { bite };
    let left = health - first;
    Some((first, if left > 1. { left - 1. } else { 0. }))
}
const SCHEDULES: &[(&str, &str)] = &[
    (
        "SCHED_HEADCRAB_RANGE_ATTACK1",
        "Tasks TASK_STOP_MOVING 0 TASK_FACE_ENEMY 0 TASK_RANGE_ATTACK1 0 \
         TASK_SET_ACTIVITY ACTIVITY:ACT_IDLE TASK_FACE_IDEAL 0 TASK_WAIT_RANDOM 0.5 Interrupts \
         COND_ENEMY_OCCLUDED COND_NO_PRIMARY_AMMO",
    ),
    // CFastHeadcrab's leap: the classic schedule without interrupts.
    (
        "SCHED_FAST_HEADCRAB_RANGE_ATTACK1",
        "Tasks TASK_STOP_MOVING 0 TASK_FACE_ENEMY 0 TASK_RANGE_ATTACK1 0 \
         TASK_SET_ACTIVITY ACTIVITY:ACT_IDLE TASK_FACE_IDEAL 0 TASK_WAIT_RANDOM 0.5 Interrupts",
    ),
    // The black crab lurks where it hid until something shows up.
    (
        "SCHED_HEADCRAB_AMBUSH",
        "Tasks TASK_STOP_MOVING 0 TASK_SET_ACTIVITY ACTIVITY:ACT_IDLE TASK_WAIT_INDEFINITE 0 \
         Interrupts COND_SEE_ENEMY COND_SEE_HATE COND_CAN_RANGE_ATTACK1 COND_LIGHT_DAMAGE \
         COND_HEAVY_DAMAGE COND_PROVOKED",
    ),
];
pub fn add_schedules(schedules: &mut Schedules) {
    for (name, text) in SCHEDULES {
        let schedule = Schedule::parse(name, text).expect("headcrab schedule");
        schedules.0.insert((*name).into(), schedule);
    }
}
pub fn is_headcrab_class(class: &str) -> bool {
    matches!(
        class,
        "npc_headcrab" | "npc_headcrab_fast" | "npc_headcrab_black" | "npc_headcrab_poison"
    )
}
/// An npc_headcrab under the AI.
#[derive(Clone, Debug, Serialize)]
pub struct Headcrab {
    #[serde(skip)]
    pub requests: Vec<CopRequest>,
    pub assault: Option<Assault>,
    /// m_flNextAttack.
    pub next_attack: f64,
    /// m_bMidJump.
    pub mid_jump: bool,
    /// m_bCommittedToJump with m_vecCommittedJumpPos (the telegraph's enemy eyes).
    pub committed_jump: Option<Vec3>,
    /// m_bAttackFailed.
    pub attack_failed: bool,
    /// LeapTouch is set (until it touches something or lands).
    pub leap_touch: bool,
    /// m_flIgnoreWorldCollisionTime.
    pub ignore_world_until: f64,
    /// Bites this crab landed on the player (diagnostics).
    pub bites: u32,
    /// The last RangeAttack1Conditions inputs: (distance, dot, condition) (diagnostics).
    pub last_check: Option<(f32, f32, Option<i32>)>,
    /// COND_SEE_ENEMY as gathered this think. MaintainSchedule re-gathers conditions when a
    /// schedule ends within one think (SetSchedule clears them); ours does not, so
    /// SelectFailSchedule reads this copy.
    pub sees_enemy: bool,
    /// CBlackHeadcrab (npc_headcrab_black / npc_headcrab_poison): poison bites, its sounds
    /// and yaw speeds.
    pub black: bool,
    /// CBlackHeadcrab m_bPanicState / m_flPanicStopTime: hide (scurrying) until then.
    pub panic: bool,
    pub panic_stop: f64,
    /// m_flNextHopTime: the next damage flinch hop no sooner.
    pub next_hop: f64,
    /// EjectTouch is set (an EvacuateNest crab panics when it lands).
    pub eject_touch: bool,
    /// CFastHeadcrab (npc_headcrab_fast, models/headcrab.mdl).
    pub fast: bool,
    /// CFastHeadcrab's run mode (m_iRunMode, m_flPlaybackRate).
    pub run: RunState,
    /// The ACT_IDLE sequence SetActivity picked for the current pause.
    pub pause_sequence: Option<String>,
}
impl Headcrab {
    pub fn for_class(class: &str) -> Self {
        Self {
            black: matches!(class, "npc_headcrab_black" | "npc_headcrab_poison"),
            fast: class == "npc_headcrab_fast",
            ..Self::new()
        }
    }
    /// The class's sound for a cue (Telegraph, Attack, Bite, Pain, Die).
    pub fn sound(&self, cue: &str) -> &'static str {
        if self.fast {
            return match cue {
                "Attack" => "NPC_FastHeadcrab.Attack",
                "Bite" => "NPC_FastHeadcrab.Bite",
                "Pain" => "NPC_FastHeadcrab.Pain",
                "Telegraph" | "Alert" => "NPC_FastHeadcrab.Alert",
                "Idle" => "NPC_FastHeadcrab.Idle",
                _ => "NPC_FastHeadcrab.Die",
            };
        }
        match (self.black, cue) {
            (true, "Telegraph") => "NPC_BlackHeadcrab.Telegraph",
            (true, "Attack") => "NPC_BlackHeadcrab.Attack",
            (true, "Bite") => "NPC_BlackHeadcrab.Bite",
            (true, "Pain") => "NPC_BlackHeadcrab.Pain",
            (true, "Threat") => "NPC_BlackHeadcrab.Threat",
            (true, "Alert") => "NPC_BlackHeadcrab.Alert",
            (true, "Footstep") => "NPC_BlackHeadcrab.Footstep",
            (true, "FootstepWalk") => "NPC_BlackHeadcrab.FootstepWalk",
            (true, _) => "NPC_BlackHeadcrab.Die",
            // CHeadcrab::TelegraphSound is the alert; its attack cue is spelled Headcrab.
            (false, "Telegraph") => "NPC_HeadCrab.Alert",
            (false, "Attack") => "NPC_Headcrab.Attack",
            (false, "Bite") => "NPC_HeadCrab.Bite",
            (false, "Pain") => "NPC_HeadCrab.Pain",
            (false, _) => "NPC_HeadCrab.Die",
        }
    }
    /// MaxYawSpeed by class.
    pub fn max_yaw_speed(&self, activity: &str) -> f32 {
        if self.fast {
            fast_max_yaw_speed(activity)
        } else {
            max_yaw_speed(activity, self.black)
        }
    }
    /// CBlackHeadcrab::Panic: hide for `duration` seconds.
    pub fn start_panic(&mut self, now: f64, duration: f64) {
        self.panic_stop = now + duration;
        self.panic = true;
    }
    pub fn new() -> Self {
        Self {
            requests: Vec::new(),
            assault: None,
            next_attack: 0.,
            mid_jump: false,
            committed_jump: None,
            attack_failed: false,
            leap_touch: false,
            ignore_world_until: 0.,
            bites: 0,
            last_check: None,
            sees_enemy: false,
            black: false,
            panic: false,
            panic_stop: 0.,
            next_hop: 0.,
            eject_touch: false,
            fast: false,
            run: RunState::default(),
            pause_sequence: None,
        }
    }
}
impl Default for Headcrab {
    fn default() -> Self {
        Self::new()
    }
}
impl Behavior for Headcrab {
    /// CBaseHeadcrab::SelectSchedule's special states (hidden, ceiling, burrowed, water,
    /// NPC heads, barnacles) are not modeled: CAI_BaseNPC::SelectSchedule (unarmed).
    /// CBlackHeadcrab::SelectSchedule first (SF_NPC_WAIT_TILL_SEEN not modeled): damage
    /// flinches (a hop) at most every U(1, 3) s; a panicking crab takes cover and, once in
    /// cover, stops panicking and lurks (SCHED_HEADCRAB_AMBUSH).
    fn select_schedule(&mut self, npc: &mut AiNpc, ctx: &Context) -> String {
        // CFastHeadcrab::SelectSchedule: leap whenever it can, two of a squad at a time (no
        // ceiling crabs).
        if self.fast && npc.conditions.has(COND_CAN_RANGE_ATTACK1) {
            if npc.slots.occupy(ATTACK_SLOTS) {
                return "SCHED_RANGE_ATTACK1".into();
            }
            npc.conditions.clear(COND_CAN_RANGE_ATTACK1);
        }
        if self.black {
            let damaged =
                npc.conditions.has(COND_LIGHT_DAMAGE) || npc.conditions.has(COND_HEAVY_DAMAGE);
            if damaged && ctx.now >= self.next_hop {
                self.next_hop = ctx.now + 1. + 2. * f64::from(ctx.random);
                return "SCHED_SMALL_FLINCH".into();
            }
            if self.panic {
                if npc.memory.contains(MEMORY_INCOVER) {
                    self.panic = false;
                    self.panic_stop = ctx.now;
                    return "SCHED_HEADCRAB_AMBUSH".into();
                }
                return "SCHED_TAKE_COVER_FROM_ENEMY".into();
            }
        }
        base_select_schedule(npc, ctx, false)
    }
    /// CBlackHeadcrab::BuildScheduleTestBits: damage interrupts every schedule but the
    /// leap and a cover run right after a flinch.
    fn custom_interrupts(&self, npc: &AiNpc) -> Conditions {
        let mut interrupts = Conditions::default();
        let schedule = npc.schedule.as_deref().unwrap_or("");
        let busy = schedule == "SCHED_HEADCRAB_RANGE_ATTACK1"
            || schedule == "SCHED_TAKE_COVER_FROM_ENEMY" && npc.memory.contains(MEMORY_FLINCHED);
        if self.black && !busy {
            interrupts.set(COND_LIGHT_DAMAGE);
            interrupts.set(COND_HEAVY_DAMAGE);
        }
        interrupts
    }
    fn translate_schedule(&mut self, name: &str, npc: &mut AiNpc, ctx: &Context) -> String {
        // CBlackHeadcrab::TranslateSchedule: a failed cover run past the panic time
        // gives up hiding and chases.
        if name == "SCHED_FAIL_TAKE_COVER" && self.black && self.panic && ctx.now > self.panic_stop
        {
            self.panic = false;
            return "SCHED_CHASE_ENEMY".into();
        }
        // CFastHeadcrab::TranslateSchedule: it patrols instead of standing idle, and when four of
        // its squad chase already.
        if self.fast {
            match name {
                "SCHED_IDLE_STAND" => return "SCHED_PATROL_WALK".into(),
                "SCHED_CHASE_ENEMY" if !npc.slots.occupy(ENGAGE_SLOTS) => {
                    return "SCHED_PATROL_WALK".into();
                }
                "SCHED_RANGE_ATTACK1" => return "SCHED_FAST_HEADCRAB_RANGE_ATTACK1".into(),
                _ => {}
            }
        }
        match name {
            "SCHED_RANGE_ATTACK1" => "SCHED_HEADCRAB_RANGE_ATTACK1",
            "SCHED_FAIL_TAKE_COVER" => "SCHED_ALERT_FACE",
            other => other,
        }
        .into()
    }
    /// CBaseHeadcrab::SelectFailSchedule: a back-away that found no spot leaps at a visible
    /// enemy instead (hops when not firmly on the ground are not modeled).
    fn select_fail_schedule(&mut self, npc: &AiNpc, failed: &str) -> String {
        let task = npc
            .last_failed_task
            .as_deref()
            .and_then(|t| t.rsplit('/').next());
        if failed == "SCHED_BACK_AWAY_FROM_ENEMY"
            && task == Some("TASK_FIND_BACKAWAY_FROM_SAVEPOSITION")
            && (self.sees_enemy || npc.conditions.has(COND_SEE_ENEMY))
        {
            return "SCHED_RANGE_ATTACK1".into();
        }
        npc.fail_schedule
            .clone()
            .unwrap_or_else(|| "SCHED_FAIL".into())
    }
    fn run_task(
        &mut self,
        npc: &mut AiNpc,
        task: &str,
        _arg: &TaskArg,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        (task == "TASK_RANGE_ATTACK1").then(|| {
            // CFastHeadcrab::RunTask: it keeps turning toward the enemy in flight.
            if self.fast {
                if let Some((_, enemy)) = ctx.enemy {
                    motor.face(super::schedule::Goal::Position(enemy));
                }
            }
            if !motor.activity_finished() {
                return TaskStatus::Running;
            }
            // The leap is over: no touch, ACT_IDLE, and a failed leap delays the next.
            self.mid_jump = false;
            self.leap_touch = false;
            npc.activity = "ACT_IDLE".into();
            motor.set_activity("ACT_IDLE");
            if std::mem::take(&mut self.attack_failed) {
                self.next_attack = ctx.now + FAILED_ATTACK_DELAY;
            }
            TaskStatus::Complete
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::conditions::COND_ENEMY_OCCLUDED;
    use super::*;
    #[test]
    fn fast_crab_runs_stop_and_go() {
        let mut run = RunState::default();
        // Not running yet: nothing changes.
        assert!(!run.think(0., false, 0.5));
        assert_eq!(run.mode, RunMode::Idle);
        // A run starts at half rate and gains 0.1 per think.
        run.think(0., true, 0.5);
        assert_eq!((run.mode, run.rate), (RunMode::Accelerate, 0.5));
        let mut t = 0.;
        while run.mode == RunMode::Accelerate {
            t += 0.1;
            run.think(t, true, 0.5);
        }
        // Five thinks to full rate, which holds U(0.1, 1) s (0.55 for a 0.5 draw).
        assert!((t - 0.5).abs() < 1e-9);
        assert_eq!(run.rate, 1.);
        let RunMode::FullSpeed { until } = run.mode else {
            panic!("{:?}", run.mode);
        };
        assert!((until - 1.05).abs() < 1e-9);
        // Then back down to half rate and a pause of U(0.2, 0.5) s in ACT_IDLE.
        t = 1.1;
        run.think(t, true, 0.5);
        assert_eq!(run.mode, RunMode::Decelerate);
        let mut paused = false;
        while !paused {
            t += 0.1;
            paused = run.think(t, true, 0.5);
        }
        // SetActivity(ACT_IDLE) reset the rate; the pause lasts U(0.2, 0.5) s.
        assert_eq!(run.rate, 1.);
        assert!(run.think(t + 0.3, true, 0.5));
        assert!(!run.think(t + 0.4, true, 0.5));
        assert_eq!((run.mode, run.rate), (RunMode::Idle, 1.));
        // The next think accelerates from half rate again.
        run.think(t + 0.5, true, 0.5);
        assert_eq!((run.mode, run.rate), (RunMode::Accelerate, 0.5));
        // A pause that loses its goal ends at the next goal's first think.
        let mut paused = RunState {
            mode: RunMode::Pause { until: 10. },
            rate: 1.,
        };
        paused.no_goal(2.);
        assert!(!paused.think(2.1, true, 0.5));
        assert_eq!(paused.mode, RunMode::Idle);
        // An acceleration interrupted by a leap resumes at full speed.
        let mut leapt = RunState {
            mode: RunMode::Accelerate,
            rate: 0.5,
        };
        leapt.no_goal(3.);
        leapt.think(3.1, true, 0.5);
        assert!(matches!(leapt.mode, RunMode::FullSpeed { .. }) && leapt.rate == 1.);
    }
    #[test]
    fn fast_crabs_leap_when_they_can_patrol_when_idle_and_turn_fast() {
        let mut crab = Headcrab::for_class("npc_headcrab_fast");
        assert!(crab.fast && !crab.black);
        assert!(is_headcrab_class("npc_headcrab_fast"));
        let mut npc = AiNpc::new(1);
        npc.state = super::super::state::NpcState::Combat;
        let ctx = Context::default();
        npc.conditions.set(COND_CAN_RANGE_ATTACK1);
        assert_eq!(crab.select_schedule(&mut npc, &ctx), "SCHED_RANGE_ATTACK1");
        assert_eq!(
            crab.translate_schedule("SCHED_RANGE_ATTACK1", &mut npc, &ctx),
            "SCHED_FAST_HEADCRAB_RANGE_ATTACK1"
        );
        assert_eq!(
            crab.translate_schedule("SCHED_IDLE_STAND", &mut npc, &ctx),
            "SCHED_PATROL_WALK"
        );
        assert!(fast_sees_height(false, 0., 149.));
        assert!(!fast_sees_height(false, 0., -150.));
        assert!(fast_sees_height(true, 0., 400.));
        assert_eq!(crab.max_yaw_speed("ACT_RUN"), 150.);
        assert_eq!(crab.max_yaw_speed("ACT_IDLE"), 120.);
        assert_eq!(crab.sound("Bite"), "NPC_FastHeadcrab.Bite");
        assert_eq!(crab.sound("Die"), "NPC_FastHeadcrab.Die");
        // Its leap schedule has no interrupts.
        let mut schedules = Schedules::default();
        add_schedules(&mut schedules);
        let leap = &schedules.0["SCHED_FAST_HEADCRAB_RANGE_ATTACK1"];
        assert!(leap.interrupts.names().is_empty());
        // The classic crab still translates to its own schedule and stands idle.
        let mut classic = Headcrab::for_class("npc_headcrab");
        assert_eq!(
            classic.translate_schedule("SCHED_IDLE_STAND", &mut npc, &ctx),
            "SCHED_IDLE_STAND"
        );
    }
    #[test]
    fn black_crabs_flinch_hop_panic_hide_and_lurk() {
        let mut crab = Headcrab::for_class("npc_headcrab_poison");
        let mut npc = AiNpc::new(1);
        npc.state = super::super::state::NpcState::Combat;
        let mut ctx = Context {
            now: 10.,
            random: 0.5,
            ..Default::default()
        };
        // Damage: a flinch (the hop event), then no other flinch for U(1, 3) s.
        npc.conditions.set(COND_HEAVY_DAMAGE);
        assert_eq!(crab.select_schedule(&mut npc, &ctx), "SCHED_SMALL_FLINCH");
        assert_eq!(crab.next_hop, 12.);
        // The hop panics it: take cover until it is in cover, then lurk.
        crab.start_panic(ctx.now, 3.);
        npc.conditions = Default::default();
        assert_eq!(
            crab.select_schedule(&mut npc, &ctx),
            "SCHED_TAKE_COVER_FROM_ENEMY"
        );
        npc.memory.insert(MEMORY_INCOVER.into());
        assert_eq!(
            crab.select_schedule(&mut npc, &ctx),
            "SCHED_HEADCRAB_AMBUSH"
        );
        assert!(!crab.panic);
        // A failed cover run after the panic time chases instead.
        crab.start_panic(ctx.now, 3.);
        assert_eq!(
            crab.translate_schedule("SCHED_FAIL_TAKE_COVER", &mut npc, &ctx),
            "SCHED_ALERT_FACE"
        );
        ctx.now = 13.5;
        assert_eq!(
            crab.translate_schedule("SCHED_FAIL_TAKE_COVER", &mut npc, &ctx),
            "SCHED_CHASE_ENEMY"
        );
        // Damage interrupts all but the leap and a flinched cover run.
        assert!(crab.custom_interrupts(&npc).has(COND_LIGHT_DAMAGE));
        npc.schedule = Some("SCHED_HEADCRAB_RANGE_ATTACK1".into());
        assert!(!crab.custom_interrupts(&npc).has(COND_LIGHT_DAMAGE));
        // Classic crabs keep the base selection.
        let mut classic = Headcrab::new();
        npc.conditions.set(COND_HEAVY_DAMAGE);
        assert_ne!(
            classic.select_schedule(&mut npc, &ctx),
            "SCHED_SMALL_FLINCH"
        );
    }
    #[test]
    fn flinch_hops_follow_jump_flinch() {
        // Random: (U(-4, 4), U(-4, 4), 1) x U(40, 80); panicking: forward x 4.
        assert_eq!(jump_flinch(None, [0.5, 1., 0.]), Vec3::new(0., 160., 40.));
        assert_eq!(
            jump_flinch(Some(Vec3::X), [0., 0., 1.]),
            Vec3::new(320., 0., 80.)
        );
        let s = Schedules::default();
        let mut schedules = s;
        add_schedules(&mut schedules);
        assert!(schedules.0.contains_key("SCHED_HEADCRAB_AMBUSH"));
    }
    #[test]
    fn thrown_crabs_fly_higher_and_faster_than_leaps() {
        // ThrowAt -> JumpAttack(bThrown): the height clamps at 400 (not 120) and the speed
        // at 1000 (not 650).
        let origin = Vec3::new(0., 0., 60.);
        let far_up = Vec3::new(1500., 0., 400.);
        let thrown = jump_velocity(origin, far_up, 600., true);
        let leap = jump_velocity(origin, far_up, 600., false);
        assert!((thrown.length() - 1000.).abs() < 0.5);
        assert!((leap.length() - 650.).abs() < 0.5);
        let near = jump_velocity(origin, Vec3::new(400., 0., 64.), 600., true);
        assert!((near.z - (2. * 600. * 24f32).sqrt()).abs() < 0.01 && near.length() < 1000.);
    }
    #[test]
    fn leaps_follow_jump_attack() {
        let g = 600.;
        // A target 200 ahead at the same height: the 16 + 8 unit arc.
        let v = jump_velocity(Vec3::ZERO, Vec3::new(200., 0., 0.), g, false);
        let speed = (2. * g * 24.).sqrt();
        let time = speed / g + (2. * 8. / g).sqrt();
        assert!((v.z - speed).abs() < 1e-3);
        assert!((v.x - 200. / time).abs() < 1e-2, "{v}");
        // Higher targets arc up to 120 units; long ones are capped at 650 u/s.
        let high = jump_velocity(Vec3::ZERO, Vec3::new(100., 0., 300.), g, false);
        assert!((high.z - (2. * g * 120f32).sqrt()).abs() < 1e-2);
        let far = jump_velocity(Vec3::ZERO, Vec3::new(2000., 0., 0.), g, false);
        assert!((far.length() - 650.).abs() < 1e-2);
        let hop = random_hop(90.);
        assert!(hop.distance(Vec3::new(0., 350., 350.)) < 1e-2, "{hop}");
    }
    #[test]
    fn leap_conditions_follow_range_attack1_conditions() {
        let ok = LeapCheck {
            ready: true,
            on_ground: true,
            dot: 0.9,
            distance: 150.,
            clear: true,
            high_blocked: false,
        };
        assert_eq!(range_condition(ok), Some(COND_CAN_RANGE_ATTACK1));
        assert_eq!(range_condition(LeapCheck { ready: false, ..ok }), None);
        assert_eq!(
            range_condition(LeapCheck {
                on_ground: false,
                ..ok
            }),
            None
        );
        assert_eq!(
            range_condition(LeapCheck { dot: 0.6, ..ok }),
            Some(COND_NOT_FACING_ATTACK)
        );
        assert_eq!(
            range_condition(LeapCheck {
                distance: 40.,
                ..ok
            }),
            Some(COND_TOO_CLOSE_TO_ATTACK)
        );
        assert_eq!(
            range_condition(LeapCheck {
                distance: 300.,
                ..ok
            }),
            Some(COND_TOO_FAR_TO_ATTACK)
        );
        assert_eq!(range_condition(LeapCheck { clear: false, ..ok }), None);
        assert_eq!(
            range_condition(LeapCheck {
                high_blocked: true,
                ..ok
            }),
            Some(COND_TOO_CLOSE_TO_ATTACK)
        );
        assert_eq!(max_yaw_speed("ACT_RUN", false), 20.);
        assert_eq!(max_yaw_speed("ACT_IDLE", false), 30.);
        assert_eq!(max_yaw_speed("ACT_RUN", true), 10.);
        assert_eq!(max_yaw_speed("ACT_TURN_LEFT", true), 30.);
        // Poison bites leave one health: 5 then 94 of 100; a 3-health victim 2 then 0;
        // a 5-damage bite on 5 health is cut to 4; nothing at one health.
        assert_eq!(poison_bite(5., 100.), Some((5., 94.)));
        assert_eq!(poison_bite(5., 3.), Some((2., 0.)));
        assert_eq!(poison_bite(5., 5.), Some((4., 0.)));
        assert_eq!(poison_bite(5., 1.), None);
        let black = Headcrab::for_class("npc_headcrab_poison");
        assert!(black.black && is_headcrab_class("npc_headcrab_black"));
        assert_eq!(black.sound("Bite"), "NPC_BlackHeadcrab.Bite");
        assert_eq!(Headcrab::new().sound("Telegraph"), "NPC_HeadCrab.Alert");
        assert_eq!(Headcrab::new().sound("Attack"), "NPC_Headcrab.Attack");
        let mut schedules = Schedules::default();
        add_schedules(&mut schedules);
        assert!(schedules.0.contains_key("SCHED_HEADCRAB_RANGE_ATTACK1"));
        let mut crab = Headcrab::new();
        let mut npc = AiNpc::new(1);
        npc.last_failed_task =
            Some("SCHED_BACK_AWAY_FROM_ENEMY/TASK_FIND_BACKAWAY_FROM_SAVEPOSITION".into());
        npc.conditions.set(COND_SEE_ENEMY);
        assert_eq!(
            crab.select_fail_schedule(&npc, "SCHED_BACK_AWAY_FROM_ENEMY"),
            "SCHED_RANGE_ATTACK1"
        );
        npc.conditions.clear(COND_SEE_ENEMY);
        assert_eq!(
            crab.select_fail_schedule(&npc, "SCHED_BACK_AWAY_FROM_ENEMY"),
            "SCHED_FAIL"
        );
        assert_eq!(
            crab.translate_schedule("SCHED_RANGE_ATTACK1", &mut npc, &Context::default()),
            "SCHED_HEADCRAB_RANGE_ATTACK1"
        );
    }
    #[test]
    fn crabs_seek_line_of_sight_with_their_innate_leap() {
        use super::super::state::NpcState;
        let ctx = Context {
            innate_range: Some((MIN_JUMP_DIST, MAX_JUMP_DIST)),
            ..Default::default()
        };
        let mut crab = Headcrab::new();
        let pick = |crab: &mut Headcrab, conds: &[Cond]| {
            let mut npc = AiNpc::new(1);
            npc.state = NpcState::Combat;
            for &c in conds {
                npc.conditions.set(c);
            }
            crab.select_schedule(&mut npc, &ctx)
        };
        // SelectCombatSchedule: an occluded enemy gets line of fire, a visible one too far
        // to leap at is approached, and a visible one in range before the attack delay is
        // over makes the crab take cover.
        assert_eq!(
            pick(&mut crab, &[COND_ENEMY_OCCLUDED]),
            "SCHED_ESTABLISH_LINE_OF_FIRE"
        );
        assert_eq!(
            pick(&mut crab, &[COND_SEE_ENEMY, COND_TOO_FAR_TO_ATTACK]),
            "SCHED_MOVE_TO_WEAPON_RANGE"
        );
        assert_eq!(
            pick(&mut crab, &[COND_SEE_ENEMY]),
            "SCHED_TAKE_COVER_FROM_ENEMY"
        );
    }
    #[test]
    #[ignore = "requires owned installed HL2"]
    fn owned_headcrab_leap_carries_its_events() {
        let vfs =
            source_assets::vpk::Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        let wanted = ["jumpattack_broadcast".to_owned(), "run1".to_owned()].into();
        let rig =
            source_assets::animation::load(&vfs, "models/headcrabclassic.mdl", &wanted).unwrap();
        let sequence = rig
            .lookup_sequence("ACT_RANGE_ATTACK1", None, |_| 0)
            .unwrap();
        let events: Vec<_> = rig.clips[sequence]
            .events
            .iter()
            .map(|e| (e.name.to_uppercase(), e.cycle))
            .collect();
        println!("{sequence} {events:?}");
        assert!(events.iter().any(|(n, _)| n == AE_JUMP_TELEGRAPH));
        assert!(events.iter().any(|(n, _)| n == AE_JUMPATTACK));
        assert!(rig.lookup_sequence("ACT_RUN", None, |_| 0).is_some());
        assert_eq!(
            source_assets::models::read_eye_position(&vfs, "models/headcrabclassic.mdl")
                .unwrap()
                .z,
            16.
        );
        // The black crab's leap and run.
        let path = "models/headcrabblack.mdl";
        let names = source_assets::animation::sequence_names(&vfs, path).unwrap();
        let rig =
            source_assets::animation::load(&vfs, path, &names.iter().cloned().collect()).unwrap();
        let leap = rig
            .lookup_sequence("ACT_RANGE_ATTACK1", None, |_| 0)
            .unwrap();
        let events: Vec<_> = rig.clips[leap]
            .events
            .iter()
            .map(|e| (e.name.to_uppercase(), e.cycle))
            .collect();
        println!("black {names:?} {leap} {events:?}");
        assert!(events.iter().any(|(n, _)| n == AE_JUMP_TELEGRAPH));
        assert!(events.iter().any(|(n, _)| n == AE_JUMPATTACK));
        assert!(rig.lookup_sequence("ACT_RUN", None, |_| 0).is_some());
    }
    #[test]
    #[ignore = "requires owned installed HL2"]
    fn owned_fast_headcrab_model_has_its_run_idle_and_leap() {
        // CFastHeadcrab::Spawn: models/headcrab.mdl.
        let vfs =
            source_assets::vpk::Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        let path = "models/headcrab.mdl";
        let names = source_assets::animation::sequence_names(&vfs, path).unwrap();
        let rig =
            source_assets::animation::load(&vfs, path, &names.iter().cloned().collect()).unwrap();
        let leap = rig
            .lookup_sequence("ACT_RANGE_ATTACK1", None, |_| 0)
            .unwrap();
        let events: Vec<_> = rig.clips[leap]
            .events
            .iter()
            .map(|e| (e.name.to_uppercase(), e.cycle))
            .collect();
        let eye = source_assets::models::read_eye_position(&vfs, path).unwrap();
        let run = rig.lookup_sequence("ACT_RUN", None, |_| 0);
        let idle = rig.lookup_sequence("ACT_IDLE", None, |_| 0);
        println!("fast {names:?} leap {leap} {events:?} run {run:?} idle {idle:?} eye {eye:?}");
        assert!(events.iter().any(|(n, _)| n == AE_JUMPATTACK));
        assert!(rig.lookup_sequence("ACT_RUN", None, |_| 0).is_some());
        assert!(rig.lookup_sequence("ACT_IDLE", None, |_| 0).is_some());
    }
}
