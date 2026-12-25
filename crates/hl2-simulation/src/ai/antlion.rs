//! npc_antlion (CNPC_Antlion, Source SDK server/hl2/npc_antlion.cpp), the antlion of Half-Life 2:
//! waiting under the sand, digging in and out, the chase, its claws and its pounce, the winged jump,
//! being flipped on its back, fleeing thumpers, running to bug bait and the orders its maker gives.
//! The episodes' worker (spit, poison burst) is not here. What needs the world (room to dig out, a
//! jump's arc, whom a claw meets) comes in as facts and leaves as [`Order`]s for the stage that
//! moves it (`runtime::antlions`). Behavior after the SDK, not compared with retail.
use super::assault::Assault;
use super::conditions::{
    Cond, Conditions, COND_CAN_MELEE_ATTACK1, COND_CAN_MELEE_ATTACK2, COND_ENEMY_TOO_FAR,
    COND_ENEMY_UNREACHABLE, COND_HEAR_BUGBAIT, COND_HEAR_PHYSICS_DANGER, COND_HEAR_THUMPER,
    COND_HEAVY_DAMAGE, COND_LIGHT_DAMAGE, COND_NEW_ENEMY, COND_NOT_FACING_ATTACK,
    COND_PLAYER_PUSHING, COND_TOO_CLOSE_TO_ATTACK, COND_TOO_FAR_TO_ATTACK, LAST_SHARED_CONDITION,
};
use super::metropolice::CopRequest;
use super::roll;
use super::schedule::{
    base_select_schedule, AiNpc, Behavior, Context, Goal, Motor, Schedule, Schedules, TaskArg,
    TaskStatus,
};
use super::state::NpcState;
use glam::Vec3;
use serde::Serialize;

/// ANTLION_MELEE1_RANGE: how far the claws reach, and from how far it strikes.
pub const SWIPE_RANGE: f32 = 100.;
/// ANTLION_MELEE2_RANGE and its limits: the pounce's reach, and from where it pounces.
pub const POUNCE_REACH: f32 = 64.;
pub const POUNCE_MIN: f32 = 64.;
pub const POUNCE_MAX: f32 = 175.;
/// ANTLION_JUMP_MIN, and ShouldJump's nearest and least moved target.
const JUMP_MIN: f32 = 128.;
const JUMP_NEAREST: f32 = 512.;
const JUMP_MOVED: f32 = 128.;
/// It lands four hull widths (HULL_MEDIUM, 32) past its target.
const JUMP_PAST: f32 = 128.;
/// InputJumpAtTarget's speed.
const TARGET_JUMP_SPEED: f32 = 800.;
/// VIEW_FIELD_WIDE, and ANTLION_VIEW_FIELD_NARROW while it has an enemy.
const VIEW_WIDE: f32 = -0.7;
const VIEW_NARROW: f32 = 0.85;
/// ChooseMoveSchedule: a fight goal this near is reached.
const FIGHT_GOAL_NEAR: f32 = 256.;
/// ANTLION_FOLLOW_DISTANCE.
const FOLLOW_DISTANCE: f32 = 350.;
/// ShouldAbandonFollow: how far a target it cannot see may be, and how far is too far.
const FOLLOW_LOSE: f32 = 1500.;
/// IsValidEnemy while it follows: how near an enemy must be in the first seconds
/// (ANTLION_OBEY_FOLLOW_TIME), and later.
const OBEY_TIME: f64 = 5.;
const OBEY_ENEMY: f32 = 128.;
const FOLLOW_ENEMY: f32 = 2000.;
/// TASK_ANTLION_CHECK_FOR_UNBORROW: so many tries under something, then it dies.
const UNBURROW_TRIES: u32 = 10;
/// TraceAttack: damage from a blast or an impact that turns it over, and what a hit on its belly
/// is worth.
pub const FLIP_DAMAGE: f32 = 25.;
pub const FLIPPED_SCALE: f32 = 4.;
/// What it is thrown up by when something turns it over.
const FLIP_RISE: f32 = 64.;
/// CheckLanding keeps a third of its speed.
pub const LANDING_SPEED: f32 = 0.33;
/// SF_ANTLION_BURROW_ON_ELUDED.
pub const SF_BURROW_ON_ELUDED: u32 = 1 << 16;
/// The bodygroup that opens its wings.
pub const WINGS_GROUP: usize = 1;

pub const COND_FLIPPED: Cond = Cond(LAST_SHARED_CONDITION);
pub const COND_ON_NPC: Cond = Cond(LAST_SHARED_CONDITION + 1);
pub const COND_CAN_JUMP: Cond = Cond(LAST_SHARED_CONDITION + 2);
pub const COND_RECEIVED_ORDERS: Cond = Cond(LAST_SHARED_CONDITION + 4);
pub const COND_IN_WATER: Cond = Cond(LAST_SHARED_CONDITION + 5);
pub const COND_CAN_JUMP_AT_TARGET: Cond = Cond(LAST_SHARED_CONDITION + 6);

/// Every sound its code starts (the host prepares them).
pub const SOUNDS: &[&str] = &[
    "NPC_Antlion.RunOverByVehicle",
    "NPC_Antlion.MeleeAttack",
    "NPC_Antlion.Footstep",
    "NPC_Antlion.BurrowIn",
    "NPC_Antlion.BurrowOut",
    "NPC_Antlion.FootstepSoft",
    "NPC_Antlion.FootstepHeavy",
    "NPC_Antlion.MeleeAttackSingle",
    "NPC_Antlion.MeleeAttackDouble",
    "NPC_Antlion.Distracted",
    "NPC_Antlion.Idle",
    "NPC_Antlion.Pain",
    "NPC_Antlion.Land",
    "NPC_Antlion.WingsOpen",
    "NPC_Antlion.LoopingAgitated",
];

/// Its schedules in the SDK's text form, with the class conditions that interrupt them.
const SCHEDULES: &[(&str, &str, &[Cond])] = &[
    (
        "SCHED_ANTLION_JUMP",
        "Tasks TASK_STOP_MOVING 0 TASK_ANTLION_FACE_JUMP 0 \
         TASK_PLAY_SEQUENCE ACTIVITY:ACT_ANTLION_JUMP_START TASK_ANTLION_JUMP 0 \
         Interrupts COND_TASK_FAILED",
        &[],
    ),
    (
        "SCHED_ANTLION_WAIT_UNBORROW",
        "Tasks TASK_ANTLION_BURROW_WAIT 0 \
         TASK_SET_SCHEDULE SCHEDULE:SCHED_ANTLION_WAIT_FOR_CLEAR_UNBORROW \
         Interrupts COND_TASK_FAILED",
        &[],
    ),
    (
        "SCHED_ANTLION_BURROW_WAIT",
        "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_ANTLION_BURROW_WAIT \
         TASK_ANTLION_BURROW_WAIT 1 TASK_ANTLION_FIND_BURROW_OUT_POINT 1024 \
         TASK_SET_SCHEDULE SCHEDULE:SCHED_ANTLION_WAIT_FOR_CLEAR_UNBORROW \
         Interrupts COND_TASK_FAILED",
        &[],
    ),
    (
        "SCHED_ANTLION_BURROW_IN",
        "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_CHASE_ENEMY_FAILED TASK_ANTLION_BURROW 0 \
         TASK_PLAY_SEQUENCE ACTIVITY:ACT_ANTLION_BURROW_IN TASK_ANTLION_VANISH 0 \
         TASK_SET_SCHEDULE SCHEDULE:SCHED_ANTLION_BURROW_WAIT Interrupts COND_TASK_FAILED",
        &[],
    ),
    (
        "SCHED_ANTLION_BURROW_OUT",
        "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_ANTLION_BURROW_WAIT \
         TASK_ANTLION_UNBURROW 0 TASK_PLAY_SEQUENCE ACTIVITY:ACT_ANTLION_BURROW_OUT \
         Interrupts COND_TASK_FAILED",
        &[],
    ),
    (
        "SCHED_ANTLION_WAIT_FOR_UNBORROW_TRIGGER",
        "Tasks TASK_ANTLION_WAIT_FOR_TRIGGER 0 Interrupts COND_TASK_FAILED",
        &[],
    ),
    (
        "SCHED_ANTLION_WAIT_FOR_CLEAR_UNBORROW",
        "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_ANTLION_BURROW_WAIT \
         TASK_ANTLION_CHECK_FOR_UNBORROW 1 TASK_SET_SCHEDULE SCHEDULE:SCHED_ANTLION_BURROW_OUT \
         Interrupts COND_TASK_FAILED",
        &[],
    ),
    (
        "SCHED_ANTLION_FLEE_THUMPER",
        "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_IDLE_STAND \
         TASK_ANTLION_GET_THUMPER_ESCAPE_PATH 0 TASK_WAIT_FOR_MOVEMENT 0 TASK_STOP_MOVING 0 \
         TASK_PLAY_SEQUENCE ACTIVITY:ACT_ANTLION_DISTRACT_ARRIVED Interrupts COND_TASK_FAILED",
        &[COND_FLIPPED],
    ),
    (
        "SCHED_ANTLION_FLEE_PHYSICS_DANGER",
        "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_CHASE_ENEMY \
         TASK_ANTLION_GET_PHYSICS_DANGER_ESCAPE_PATH 1024 TASK_WAIT_FOR_MOVEMENT 0 \
         TASK_STOP_MOVING 0 Interrupts COND_TASK_FAILED",
        &[],
    ),
    (
        "SCHED_ANTLION_CHASE_BUGBAIT",
        "Tasks TASK_STOP_MOVING 0 TASK_ANTLION_GET_PATH_TO_BUGBAIT 0 TASK_WAIT_FOR_MOVEMENT 0 \
         TASK_STOP_MOVING 0 TASK_ANTLION_FACE_BUGBAIT 0 Interrupts COND_CAN_MELEE_ATTACK1 \
         COND_SEE_ENEMY COND_LIGHT_DAMAGE COND_HEAVY_DAMAGE",
        &[],
    ),
    (
        "SCHED_ANTLION_FLIP",
        "Tasks TASK_STOP_MOVING 0 TASK_PLAY_SEQUENCE ACTIVITY:ACT_ANTLION_FLIP \
         Interrupts COND_TASK_FAILED",
        &[],
    ),
    (
        "SCHED_ANTLION_RUN_TO_FIGHT_GOAL",
        "Tasks TASK_SET_TOLERANCE_DISTANCE 128 TASK_ANTLION_GET_PATH_TO_SAVEPOSITION 0 \
         TASK_RUN_PATH 0 TASK_WAIT_FOR_MOVEMENT 0 TASK_ANTLION_REACH_FIGHT_GOAL 0 \
         Interrupts COND_NEW_ENEMY COND_HEAVY_DAMAGE COND_LIGHT_DAMAGE",
        &[COND_CAN_JUMP],
    ),
    (
        "SCHED_ANTLION_RUN_TO_FOLLOW_GOAL",
        "Tasks TASK_SET_TOLERANCE_DISTANCE 128 TASK_ANTLION_GET_PATH_TO_SAVEPOSITION 0 \
         TASK_RUN_PATH 0 TASK_WAIT_FOR_MOVEMENT 0 Interrupts COND_NEW_ENEMY COND_HEAVY_DAMAGE",
        &[COND_CAN_JUMP],
    ),
    (
        "SCHED_ANTLION_BUGBAIT_IDLE_STAND",
        "Tasks TASK_STOP_MOVING 0 TASK_FACE_PLAYER 0 TASK_SET_ACTIVITY ACTIVITY:ACT_IDLE \
         TASK_WAIT 2 Interrupts COND_NEW_ENEMY COND_HEAVY_DAMAGE COND_LIGHT_DAMAGE \
         COND_HEAR_DANGER COND_HEAR_COMBAT COND_GIVE_WAY",
        &[COND_CAN_JUMP],
    ),
    (
        "SCHED_ANTLION_BURROW_AWAY",
        "Tasks TASK_STOP_MOVING 0 TASK_ANTLION_BURROW 0 \
         TASK_PLAY_SEQUENCE ACTIVITY:ACT_ANTLION_BURROW_IN TASK_ANTLION_VANISH 1 Interrupts",
        &[],
    ),
    (
        "SCHED_ANTLION_POUNCE",
        "Tasks TASK_STOP_MOVING 0 TASK_FACE_ENEMY 0 TASK_ANNOUNCE_ATTACK 1 \
         TASK_PLAY_SEQUENCE ACTIVITY:ACT_ANTLION_POUNCE Interrupts COND_TASK_FAILED",
        &[],
    ),
    (
        "SCHED_ANTLION_POUNCE_MOVING",
        "Tasks TASK_STOP_MOVING 0 TASK_FACE_ENEMY 0 TASK_ANNOUNCE_ATTACK 1 \
         TASK_PLAY_SEQUENCE ACTIVITY:ACT_ANTLION_POUNCE_MOVING Interrupts COND_TASK_FAILED",
        &[],
    ),
];

pub fn add_schedules(schedules: &mut Schedules) {
    for (name, text, class) in SCHEDULES {
        let mut schedule = Schedule::parse(name, text).expect("antlion schedule");
        for condition in *class {
            schedule.interrupts.set(*condition);
        }
        schedules.0.insert((*name).into(), schedule);
    }
}

/// AntlionMoveState_e: what it does while it has no enemy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum MoveState {
    #[default]
    Free,
    Follow,
    FightToGoal,
}

/// What it asks of the stage that moves it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Order {
    /// MeleeAttack: the claws' reach, the player's view punch and the speed he is pushed off with.
    Slash { reach: f32, punch: Vec3, push: f32 },
    /// Off the ground with this velocity (StartJump).
    Jump(Vec3),
    /// Thrown by what turned it over, on top of the velocity it has.
    Toss(Vec3),
    /// The landing keeps LANDING_SPEED of its velocity.
    Land,
    /// EF_NODRAW on or off.
    Hide(bool),
    /// CreateDust, with the decal of a hole in the ground when `hole`, and the ground shaking.
    Dust { hole: bool },
    /// Out of a hole elsewhere: its new place.
    Surface(Vec3),
    /// It dug itself away for good (SUB_Remove).
    Remove,
}

/// What GatherConditions learned of a sound it reacts to: where, and how far it carries.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Heard {
    pub at: Vec3,
    pub radius: f32,
}

/// An npc_antlion under the AI.
#[derive(Clone, Debug, Serialize)]
pub struct Antlion {
    #[serde(skip)]
    pub requests: Vec<CopRequest>,
    #[serde(skip)]
    pub orders: Vec<Order>,
    pub assault: Option<Assault>,
    /// m_bStartBurrowed, until it digs itself out.
    pub start_burrowed: bool,
    /// EF_NODRAW: under the ground, seen and hit by nobody.
    pub hidden: bool,
    /// It has a name: only an input (or its maker) brings it up.
    pub named: bool,
    /// IsAllied: the global state `antlion_allied`.
    pub allied: bool,
    /// m_bIgnoreBugbait.
    pub ignore_bugbait: bool,
    /// m_bDisableJump.
    pub jump_disabled: bool,
    /// SF_ANTLION_BURROW_ON_ELUDED: `eludedist`.
    pub elude: Option<f32>,
    /// m_bWingsOpen and m_bAgitatedSound.
    pub wings: bool,
    pub agitated: bool,
    /// Room above it to dig out (ValidBurrowPoint), as the stage found it this think.
    pub clear_above: bool,
    /// A jump the stage found an arc for (ShouldJump's MoveLimit).
    pub saved_jump: Vec3,
    pub last_jump_attempt: Vec3,
    /// m_flJumpTime, m_flPounceTime, m_flBurrowTime, m_flIdleDelay and m_flNextAcknowledgeTime.
    pub jump_time: f64,
    pub pounce_time: f64,
    pub burrow_time: f64,
    pub idle_delay: f64,
    pub acknowledge_time: f64,
    pub unburrow_tries: u32,
    /// m_bLeapAttack: it was running when it could pounce.
    pub leap_attack: bool,
    /// Conditions that last until a schedule takes them: turned over, told to jump, new orders.
    pub flipped: bool,
    pub jump_at_target: bool,
    pub ordered: bool,
    /// The landing plays.
    pub landing: bool,
    pub in_water: bool,
    pub move_state: MoveState,
    /// m_hFightGoalTarget's and m_hFollowTarget's places now.
    pub fight_goal: Option<Vec3>,
    pub follow_goal: Option<Vec3>,
    pub follow_visible: bool,
    /// m_flSuppressFollowTime and m_flObeyFollowTime.
    pub suppress_follow: f64,
    pub obey_until: f64,
    /// It took up following by itself: its maker is told.
    pub resumed_follow: bool,
    /// The loudest thumper and physics danger it hears, and the last bug bait.
    pub thumper: Option<Heard>,
    pub danger: Option<Heard>,
    pub bugbait: Option<Vec3>,
    /// HINT_ANTLION_BURROW_POINT and HINT_ANTLION_THUMPER_FLEE_POINT places.
    #[serde(skip)]
    pub burrow_points: std::sync::Arc<[Vec3]>,
    #[serde(skip)]
    pub flee_points: std::sync::Arc<[Vec3]>,
    pub slashes: u32,
    pub jumps: u32,
    seed: u64,
}

impl Antlion {
    pub fn new(start_burrowed: bool, named: bool, seed: u64) -> Self {
        Self {
            requests: Vec::new(),
            orders: Vec::new(),
            assault: None,
            start_burrowed,
            hidden: start_burrowed,
            named,
            allied: false,
            ignore_bugbait: false,
            jump_disabled: false,
            elude: None,
            wings: false,
            agitated: false,
            clear_above: true,
            saved_jump: Vec3::ZERO,
            last_jump_attempt: Vec3::ZERO,
            jump_time: 0.,
            pounce_time: 0.,
            burrow_time: 0.,
            idle_delay: 0.,
            acknowledge_time: 0.,
            unburrow_tries: 0,
            leap_attack: false,
            flipped: false,
            jump_at_target: false,
            ordered: false,
            landing: false,
            in_water: false,
            move_state: MoveState::Free,
            fight_goal: None,
            follow_goal: None,
            follow_visible: true,
            suppress_follow: 0.,
            obey_until: 0.,
            resumed_follow: false,
            thumper: None,
            danger: None,
            bugbait: None,
            burrow_points: std::sync::Arc::new([]),
            flee_points: std::sync::Arc::new([]),
            slashes: 0,
            jumps: 0,
            seed: seed | 1,
        }
    }
    /// A random number from `from` to `to`.
    fn between(&mut self, from: f32, to: f32) -> f64 {
        f64::from(from + (to - from) * roll(&mut self.seed))
    }
    fn say(&mut self, sound: &'static str) {
        self.requests.push(CopRequest::Sound(sound));
    }
    /// FInViewCone: narrow once it has an enemy.
    pub fn field_of_view(&self, has_enemy: bool) -> f32 {
        if has_enemy {
            VIEW_NARROW
        } else {
            VIEW_WIDE
        }
    }
    /// MaxYawSpeed.
    pub fn max_yaw_speed(activity: &str) -> f32 {
        if activity == "ACT_WALK" {
            16.
        } else {
            32.
        }
    }
    /// IsFlipped.
    pub fn on_its_back(activity: &str) -> bool {
        matches!(activity, "ACT_ANTLION_FLIP" | "ACT_ANTLION_ZAP_FLIP")
    }
    /// SetWings.
    pub fn set_wings(&mut self, open: bool) {
        if self.wings == open {
            return;
        }
        self.wings = open;
        let value = usize::from(open);
        self.requests.push(CopRequest::SetBodygroup {
            group: WINGS_GROUP,
            value,
        });
        self.loop_sound("NPC_Antlion.WingsOpen", open);
    }
    fn loop_sound(&mut self, cue: &'static str, on: bool) {
        use crate::sounds::PatchOp;
        let op = if on {
            PatchOp::Play {
                volume: 1.,
                pitch: 100.,
            }
        } else {
            PatchOp::Stop
        };
        self.requests.push(CopRequest::Patch { cue, op });
    }
    /// Event_Killed: its wings and its running sound stop.
    pub fn silence(&mut self) {
        self.set_wings(false);
        if std::mem::take(&mut self.agitated) {
            self.loop_sound("NPC_Antlion.LoopingAgitated", false);
        }
    }

    /// BurrowUse: its maker, the player's use or the Unburrow input brings it up.
    pub fn dig_out(&mut self, npc: &mut AiNpc) {
        npc.force_schedule("SCHED_ANTLION_WAIT_UNBORROW");
    }
    /// The inputs it takes; false for others.
    pub fn input(&mut self, npc: &mut AiNpc, input: &str) -> bool {
        match input {
            "unburrow" => self.dig_out(npc),
            "burrow" => npc.force_schedule("SCHED_ANTLION_BURROW_IN"),
            "burrowaway" => npc.force_schedule("SCHED_ANTLION_BURROW_AWAY"),
            "enablejump" => self.jump_disabled = false,
            "disablejump" => self.jump_disabled = true,
            "ignorebugbait" => self.ignore_bugbait = true,
            "hearbugbait" => self.ignore_bugbait = false,
            "stopfighttoposition" => self.set_fight_goal(None),
            _ => return false,
        }
        true
    }
    /// InputJumpAtTarget: a straight line at 800 units a second.
    pub fn jump_at(&mut self, origin: Vec3, target: Vec3) {
        self.saved_jump = (target - origin).normalize_or_zero() * TARGET_JUMP_SPEED;
        self.jump_at_target = true;
    }
    /// SetFightTarget and SetFollowTarget.
    pub fn set_fight_goal(&mut self, goal: Option<Vec3>) {
        self.fight_goal = goal;
        self.ordered = true;
    }
    pub fn set_follow_goal(&mut self, goal: Option<Vec3>, now: f64) {
        self.follow_goal = goal;
        self.obey_until = now + OBEY_TIME;
        self.ordered = true;
        self.acknowledge(now);
    }
    /// SetMoveState.
    pub fn set_move_state(&mut self, state: MoveState, now: f64) {
        self.move_state = state;
        match state {
            MoveState::Follow => self.suppress_follow = 0.,
            MoveState::FightToGoal => self.suppress_follow = now + self.between(10., 15.),
            MoveState::Free => {}
        }
    }
    /// The sound of having heard an order, at most once a second.
    fn acknowledge(&mut self, now: f64) {
        if self.acknowledge_time < now {
            self.say("NPC_Antlion.Distracted");
            self.acknowledge_time = now + 1.;
        }
    }
    /// IsValidEnemy: while it follows somebody it only fights what is near, and in the first
    /// seconds only what is next to it.
    pub fn takes_enemy(&self, distance: f32, now: f64) -> bool {
        if self.move_state != MoveState::Follow || self.follow_goal.is_none() {
            return true;
        }
        let limit = if self.obey_until > now {
            OBEY_ENEMY
        } else {
            FOLLOW_ENEMY
        };
        distance <= limit
    }

    /// TraceAttack: whether a hit turns it over. The gravity gun does, and a blast or an impact of
    /// 25; on its back, an impact or the gun shoves it on. It is thrown along the hit.
    pub fn struck(&mut self, hit: Struck, activity: &str) {
        let shove = hit.direction.truncate().normalize_or_zero().extend(0.);
        let pushed = hit.physgun || hit.crush;
        let turned = Self::on_its_back(activity);
        let flips = hit.physgun || (hit.blast || hit.crush) && hit.damage >= FLIP_DAMAGE;
        let thrown = if turned {
            pushed
        } else {
            flips && hit.on_ground
        };
        if !thrown {
            return;
        }
        self.say("NPC_Antlion.Pain");
        self.flipped |= !turned;
        let speed = self.between(500., 1000.) as f32;
        self.orders
            .push(Order::Toss(shove * speed + Vec3::Z * FLIP_RISE));
    }

    /// HandleAnimEvent.
    pub fn anim_event(&mut self, name: &str, ctx: &Context) {
        let slash = |punch: Vec3, reach: f32, push: f32| Order::Slash { reach, punch, push };
        match name {
            "AE_ANTLION_WALK_FOOTSTEP" => self.say("NPC_Antlion.Footstep"),
            "AE_ANTLION_FOOTSTEP_SOFT" => self.say("NPC_Antlion.FootstepSoft"),
            "AE_ANTLION_FOOTSTEP_HEAVY" => self.say("NPC_Antlion.FootstepHeavy"),
            "AE_ANTLION_MELEE1_SOUND" => self.say("NPC_Antlion.MeleeAttackSingle"),
            "AE_ANTLION_MELEE2_SOUND" => self.say("NPC_Antlion.MeleeAttackDouble"),
            "AE_ANTLION_MELEE_HIT1" => {
                self.orders
                    .push(slash(Vec3::new(20., 0., -12.), SWIPE_RANGE, 250.));
            }
            "AE_ANTLION_MELEE_HIT2" => {
                self.orders
                    .push(slash(Vec3::new(20., 0., 0.), SWIPE_RANGE, 350.));
            }
            "AE_ANTLION_MELEE_POUNCE" => {
                self.orders
                    .push(slash(Vec3::new(4., 0., 0.), POUNCE_REACH, 250.));
            }
            "AE_ANTLION_OPEN_WINGS" => self.set_wings(true),
            "AE_ANTLION_CLOSE_WINGS" => self.set_wings(false),
            "AE_ANTLION_VANISH" => {
                self.set_wings(false);
                self.hide(true);
            }
            "AE_ANTLION_BURROW_IN" => {
                self.say("NPC_Antlion.BurrowIn");
                self.orders.push(Order::Dust { hole: true });
            }
            "AE_ANTLION_BURROW_OUT" => {
                self.say("NPC_Antlion.BurrowOut");
                self.orders.push(Order::Dust { hole: true });
                self.hide(false);
            }
            "AE_ANTLION_START_JUMP" => self.start_jump(ctx),
            _ => {}
        }
    }
    fn hide(&mut self, hidden: bool) {
        self.hidden = hidden;
        self.orders.push(Order::Hide(hidden));
    }
    /// StartJump: only from the ground, and not again for two to six seconds.
    fn start_jump(&mut self, ctx: &Context) {
        if ctx.airborne {
            return;
        }
        self.jumps += 1;
        self.orders.push(Order::Jump(self.saved_jump));
        self.jump_time = ctx.now + self.between(2., 6.).round();
    }

    /// PrescheduleThink and the flags GatherConditions turns into conditions: a new enemy may be
    /// jumped at once, the running sound and the wings follow what it does.
    pub fn preschedule(&mut self, npc: &mut AiNpc, can_jump: bool) {
        let agitated = npc.activity == "ACT_ANTLION_RUN_AGITATED";
        if agitated != self.agitated {
            self.agitated = agitated;
            self.loop_sound("NPC_Antlion.LoopingAgitated", agitated);
        }
        let flies = matches!(
            npc.activity.as_str(),
            "ACT_ANTLION_JUMP_START"
                | "ACT_JUMP"
                | "ACT_GLIDE"
                | "ACT_ANTLION_LAND"
                | "ACT_ANTLION_DISTRACT"
        );
        if self.wings && !flies {
            self.set_wings(false);
        }
        if npc.conditions.has(COND_NEW_ENEMY) {
            self.jump_time = 0.;
        }
        for (on, condition) in [
            (can_jump, COND_CAN_JUMP),
            (self.flipped, COND_FLIPPED),
            (self.jump_at_target, COND_CAN_JUMP_AT_TARGET),
            (self.ordered, COND_RECEIVED_ORDERS),
            (self.in_water && !self.hidden, COND_IN_WATER),
            (self.thumper.is_some(), COND_HEAR_THUMPER),
            (self.danger.is_some(), COND_HEAR_PHYSICS_DANGER),
            (
                self.bugbait.is_some() && !self.ignore_bugbait,
                COND_HEAR_BUGBAIT,
            ),
        ] {
            if on {
                npc.conditions.set(condition);
            } else {
                npc.conditions.clear(condition);
            }
        }
    }
    /// ShouldPlayIdleSound and IdleSound: one think in 21, four seconds apart.
    pub fn idle_sound(&mut self, state: NpcState, now: f64) {
        let idles = matches!(state, NpcState::Idle | NpcState::Alert);
        if !idles || self.hidden || self.start_burrowed || self.idle_delay > now {
            return;
        }
        if self.between(0., 21.) < 1. {
            self.say("NPC_Antlion.Idle");
            self.idle_delay = now + 4.;
        }
    }

    /// ShouldJump up to its MoveLimit: where it would jump to, if it should try at all.
    pub fn jump_target(&mut self, view: &JumpView) -> Option<Vec3> {
        if self.jump_time > view.now || !view.on_ground || self.jump_disabled || self.hidden {
            return None;
        }
        // The further its enemy faces its way, the further ahead of him it aims.
        let facing = view.facing.dot(view.enemy_facing).max(0.5);
        let predicted = view.enemy + view.enemy_velocity * (facing * 2.5);
        let to = predicted - view.origin;
        if to.length_squared() < JUMP_NEAREST * JUMP_NEAREST {
            return None;
        }
        if (self.last_jump_attempt - predicted).length_squared() < JUMP_MOVED * JUMP_MOVED {
            self.jump_failed(view.now);
            return None;
        }
        (to.length() >= JUMP_MIN).then(|| predicted + to.normalize_or_zero() * JUMP_PAST)
    }
    /// A jump with no way: the next try in one to two seconds.
    pub fn jump_failed(&mut self, now: f64) {
        self.jump_time = now + self.between(1., 2.);
    }
    /// The stage found the arc.
    pub fn jump_found(&mut self, target: Vec3, velocity: Vec3) {
        self.saved_jump = velocity;
        self.last_jump_attempt = target;
    }

    /// ShouldResumeFollow: an ally goes back to its leader once nothing is left to fight.
    fn resumes_follow(&mut self, npc: &AiNpc, now: f64) -> bool {
        if !self.allied
            || self.move_state == MoveState::Follow
            || self.follow_goal.is_none()
            || self.suppress_follow > now
        {
            return false;
        }
        if npc.enemy.is_some() {
            self.suppress_follow = now + self.between(5., 10.);
            return false;
        }
        true
    }
    /// ShouldAbandonFollow: too far from a leader it cannot see.
    fn abandons_follow(&self, distance: f32) -> bool {
        !self.follow_visible && distance > FOLLOW_LOSE * 2.
    }
    /// ChooseMoveSchedule.
    fn move_schedule(&mut self, npc: &mut AiNpc, ctx: &Context) -> Option<&'static str> {
        if self.resumes_follow(npc, ctx.now) {
            self.set_move_state(MoveState::Follow, ctx.now);
            self.resumed_follow = true;
        }
        match self.move_state {
            MoveState::Free => None,
            MoveState::FightToGoal => {
                let goal = self.fight_goal?;
                if goal.distance(ctx.origin) <= FIGHT_GOAL_NEAR {
                    return None;
                }
                npc.save_position = Some(self.chase_position(ctx.origin, goal));
                Some("SCHED_ANTLION_RUN_TO_FIGHT_GOAL")
            }
            MoveState::Follow => {
                let goal = self.follow_goal?;
                let distance = goal.distance(ctx.origin);
                if self.abandons_follow(distance) {
                    return Some("SCHED_ANTLION_BURROW_AWAY");
                }
                if distance <= FOLLOW_DISTANCE {
                    return None;
                }
                npc.save_position = Some(self.chase_position(ctx.origin, goal));
                Some("SCHED_ANTLION_RUN_TO_FOLLOW_GOAL")
            }
        }
    }
    /// FindChasePosition: 64 to 128 units short of the target and up to 128 aside, so that a pack
    /// does not run to one spot.
    fn chase_position(&mut self, origin: Vec3, target: Vec3) -> Vec3 {
        let ahead = (target - origin).normalize_or_zero();
        let right = ahead.cross(Vec3::Z).normalize_or_zero();
        let short = self.between(64., 128.) as f32;
        let aside = self.between(-128., 128.) as f32;
        target - ahead * short + right * aside
    }
    /// SelectSchedule's special cases, before what every NPC does.
    fn urgent_schedule(&mut self, npc: &AiNpc, now: f64) -> Option<&'static str> {
        let has = |condition| npc.conditions.has(condition);
        if self.start_burrowed {
            return Some("SCHED_ANTLION_WAIT_FOR_UNBORROW_TRIGGER");
        }
        if has(COND_PLAYER_PUSHING) {
            return Some("SCHED_MOVE_AWAY");
        }
        if std::mem::take(&mut self.flipped) {
            return Some("SCHED_ANTLION_FLIP");
        }
        let eluded = has(COND_ENEMY_UNREACHABLE) || has(COND_ENEMY_TOO_FAR);
        if self.elude.is_some() && eluded {
            return Some("SCHED_ANTLION_BURROW_AWAY");
        }
        if self.thumper.is_some() {
            self.say("NPC_Antlion.Pain");
            return Some("SCHED_ANTLION_FLEE_THUMPER");
        }
        if self.danger.is_some() {
            self.say("NPC_Antlion.Pain");
            return Some("SCHED_ANTLION_FLEE_PHYSICS_DANGER");
        }
        if std::mem::take(&mut self.jump_at_target) {
            return Some("SCHED_ANTLION_JUMP");
        }
        if has(COND_HEAR_BUGBAIT) && !self.ignore_bugbait {
            self.acknowledge(now);
            self.idle_delay = now + 4.;
            if self.bugbait.is_some() {
                return Some("SCHED_ANTLION_CHASE_BUGBAIT");
            }
        }
        None
    }
}

/// What ShouldJump looks at.
#[derive(Clone, Copy, Debug)]
pub struct JumpView {
    pub now: f64,
    pub on_ground: bool,
    pub origin: Vec3,
    pub facing: Vec3,
    pub enemy: Vec3,
    pub enemy_velocity: Vec3,
    pub enemy_facing: Vec3,
}

/// A hit as TraceAttack judges it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Struck {
    pub direction: Vec3,
    pub damage: f32,
    pub blast: bool,
    pub crush: bool,
    pub physgun: bool,
    pub on_ground: bool,
}

/// MeleeAttack1Conditions: its enemy's place in half a second is in reach and before it. The SDK
/// leaves the direction's length in the dot product, so only an enemy behind it, or standing in
/// it, is not faced.
pub fn swipe_condition(origin: Vec3, facing: Vec3, predicted: Vec3, clear: bool) -> Option<Cond> {
    let to = predicted - origin;
    if to.length_squared() > SWIPE_RANGE * SWIPE_RANGE {
        return Some(COND_TOO_FAR_TO_ATTACK);
    }
    let forward = facing.truncate().normalize_or_zero();
    if to.truncate().dot(forward) < 0.5 {
        return Some(COND_NOT_FACING_ATTACK);
    }
    clear.then_some(COND_CAN_MELEE_ATTACK1)
}

impl Antlion {
    /// MeleeAttack2Conditions: its enemy's place in a quarter of a second is 64 to 175 units away.
    /// A wrong distance is looked at again in 0.2 s.
    pub fn pounce_condition(
        &mut self,
        (distance, moving): (f32, bool),
        clear: bool,
        now: f64,
    ) -> Option<Cond> {
        if self.pounce_time > now {
            return None;
        }
        let wrong = if distance > POUNCE_MAX {
            Some(COND_TOO_FAR_TO_ATTACK)
        } else if distance < POUNCE_MIN {
            Some(COND_TOO_CLOSE_TO_ATTACK)
        } else {
            None
        };
        if wrong.is_some() {
            self.pounce_time = now + 0.2;
            return wrong;
        }
        if !clear {
            return None;
        }
        self.leap_attack = moving;
        Some(COND_CAN_MELEE_ATTACK2)
    }
    /// GetPathToSoundFleePoint: a mapper's flee point within 2500 units, else straight away from
    /// the sound to just past its reach.
    fn flee_from(&mut self, sound: Option<Heard>, ctx: &Context) -> Option<Vec3> {
        let heard = sound?;
        let near = |p: &&Vec3| p.distance(ctx.origin) <= 2500.;
        let nearest = self.flee_points.iter().filter(near).min_by(|a, b| {
            let (a, b) = (a.distance(ctx.origin), b.distance(ctx.origin));
            a.total_cmp(&b)
        });
        if let Some(point) = nearest {
            return Some(*point);
        }
        let away = (ctx.origin - heard.at).truncate();
        let yaw = away.y.atan2(away.x) + (self.between(-20., 20.) as f32).to_radians();
        let reach = heard.radius + self.between(32., 64.) as f32;
        let level = Vec3::new(heard.at.x, heard.at.y, ctx.origin.z);
        Some(level + Vec3::new(yaw.cos(), yaw.sin(), 0.) * reach + Vec3::Z * 8.)
    }
    /// A run of its own, waving its feelers (ACT_ANTLION_RUN_AGITATED).
    fn run_agitated(npc: &mut AiNpc, goal: Option<Vec3>, motor: &mut dyn Motor) -> TaskStatus {
        let Some(goal) = goal else {
            return TaskStatus::Failed;
        };
        if !motor.path_to(goal, true) {
            return TaskStatus::Failed;
        }
        npc.activity = "ACT_ANTLION_RUN_AGITATED".into();
        motor.set_activity("ACT_ANTLION_RUN_AGITATED");
        TaskStatus::Complete
    }
    /// TASK_ANTLION_CHECK_FOR_UNBORROW: room above, or another try in half a second to a second;
    /// after ten it dies where it is, so that its maker is not left waiting for it.
    fn check_unburrow(&mut self, now: f64) -> TaskStatus {
        if self.clear_above {
            return TaskStatus::Complete;
        }
        self.burrow_time = now + self.between(0.5, 1.);
        self.unburrow_tries += 1;
        if self.unburrow_tries >= UNBURROW_TRIES {
            self.requests
                .push(CopRequest::DieInstantly(crate::player_damage::DMG_GENERIC));
        }
        TaskStatus::Running
    }
    /// CheckLanding: on the ground the landing plays once, with a last swing at the player.
    fn check_landing(
        &mut self,
        npc: &mut AiNpc,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> TaskStatus {
        if self.landing {
            if !motor.activity_finished() {
                return TaskStatus::Running;
            }
            self.landing = false;
            return TaskStatus::Complete;
        }
        if ctx.airborne {
            return TaskStatus::Running;
        }
        self.landing = true;
        self.set_wings(false);
        npc.activity = "ACT_ANTLION_LAND".into();
        motor.set_activity("ACT_ANTLION_LAND");
        self.orders.push(Order::Dust { hole: false });
        self.say("NPC_Antlion.Land");
        if npc.enemy == Some(super::metropolice::PLAYER) {
            self.orders.push(Order::Slash {
                reach: SWIPE_RANGE,
                punch: Vec3::new(4., 0., 0.),
                push: 250.,
            });
        }
        self.orders.push(Order::Land);
        TaskStatus::Running
    }
    /// TASK_ANTLION_FIND_BURROW_OUT_POINT: the hole nearest to its enemy within `distance`.
    fn surface(&mut self, distance: f32, ctx: &Context) -> TaskStatus {
        let from = ctx.enemy.map_or(ctx.origin, |e| e.1);
        let near = |p: &&Vec3| ctx.enemy.is_none() || p.distance(from) <= distance;
        let point = self
            .burrow_points
            .iter()
            .filter(near)
            .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
            .copied();
        match point {
            Some(point) => {
                self.orders.push(Order::Surface(point));
                TaskStatus::Complete
            }
            None => TaskStatus::Failed,
        }
    }
    /// TASK_ANTLION_UNBURROW: up, facing its enemy.
    fn unburrow(&mut self, ctx: &Context, motor: &mut dyn Motor) -> TaskStatus {
        self.start_burrowed = false;
        self.set_wings(false);
        if let Some((_, enemy)) = ctx.enemy {
            let to = enemy - ctx.origin;
            motor.teleport(ctx.origin, to.y.atan2(to.x).to_degrees());
        }
        self.requests.push(CopRequest::Output("OnUnBurrowed"));
        TaskStatus::Complete
    }
}

impl Behavior for Antlion {
    fn select_schedule(&mut self, npc: &mut AiNpc, ctx: &Context) -> String {
        self.ordered = false;
        self.landing = false;
        if let Some(schedule) = self.urgent_schedule(npc, ctx.now) {
            return schedule.into();
        }
        if npc.state == NpcState::Combat {
            if npc.conditions.has(COND_CAN_MELEE_ATTACK2) {
                self.pounce_time = ctx.now + 1.5;
                return if self.leap_attack {
                    "SCHED_ANTLION_POUNCE_MOVING".into()
                } else {
                    "SCHED_ANTLION_POUNCE".into()
                };
            }
            if npc.conditions.has(COND_CAN_JUMP) {
                return "SCHED_ANTLION_JUMP".into();
            }
        } else if let Some(schedule) = self.move_schedule(npc, ctx) {
            return schedule.into();
        }
        base_select_schedule(npc, ctx, false)
    }
    fn translate_schedule(&mut self, name: &str, _npc: &AiNpc, _ctx: &Context) -> String {
        let follows = self.allied || self.follow_goal.is_some();
        if follows && matches!(name, "SCHED_IDLE_STAND" | "SCHED_ALERT_STAND") {
            return "SCHED_ANTLION_BUGBAIT_IDLE_STAND".into();
        }
        name.to_owned()
    }
    /// BuildScheduleTestBits.
    fn custom_interrupts(&self, npc: &AiNpc) -> Conditions {
        let mut interrupts = Conditions::default();
        let schedule = npc.schedule.as_deref().unwrap_or("");
        if self.allied {
            interrupts.set(COND_PLAYER_PUSHING);
        }
        if schedule == "SCHED_CHASE_ENEMY" {
            interrupts.set(COND_CAN_JUMP);
            interrupts.set(COND_ENEMY_UNREACHABLE);
        }
        let busy = matches!(
            schedule,
            "SCHED_ANTLION_FLEE_THUMPER"
                | "SCHED_ANTLION_FLEE_PHYSICS_DANGER"
                | "SCHED_ANTLION_BURROW_IN"
                | "SCHED_ANTLION_BURROW_OUT"
                | "SCHED_ANTLION_BURROW_WAIT"
                | "SCHED_ANTLION_WAIT_FOR_UNBORROW_TRIGGER"
                | "SCHED_ANTLION_WAIT_FOR_CLEAR_UNBORROW"
                | "SCHED_ANTLION_WAIT_UNBORROW"
                | "SCHED_ANTLION_JUMP"
                | "SCHED_ANTLION_FLIP"
        );
        if busy {
            return interrupts;
        }
        if npc.enemy.is_none() {
            interrupts.set(COND_HEAR_PHYSICS_DANGER);
        }
        for condition in [
            COND_HEAR_THUMPER,
            COND_HEAR_BUGBAIT,
            COND_FLIPPED,
            COND_CAN_JUMP_AT_TARGET,
            COND_RECEIVED_ORDERS,
        ] {
            interrupts.set(condition);
        }
        interrupts
    }
    fn start_task(
        &mut self,
        npc: &mut AiNpc,
        task: &str,
        arg: &TaskArg,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        use TaskStatus::{Complete, Failed, Running};
        Some(match task {
            "TASK_ANNOUNCE_ATTACK" => {
                self.say("NPC_Antlion.MeleeAttackSingle");
                Complete
            }
            "TASK_ANTLION_FACE_JUMP" => Running,
            "TASK_ANTLION_JUMP" => self.check_landing(npc, ctx, motor),
            "TASK_ANTLION_REACH_FIGHT_GOAL" => {
                self.requests.push(CopRequest::Output("OnReachedFightGoal"));
                Complete
            }
            "TASK_ANTLION_WAIT_FOR_TRIGGER" => {
                npc.activity = "ACT_ANTLION_BURROW_IDLE".into();
                motor.set_activity("ACT_ANTLION_BURROW_IDLE");
                self.idle_delay = ctx.now + 1.;
                Running
            }
            "TASK_ANTLION_CHECK_FOR_UNBORROW" => {
                self.unburrow_tries = 0;
                if self.clear_above {
                    Complete
                } else {
                    Running
                }
            }
            "TASK_ANTLION_BURROW_WAIT" => {
                if arg.number() == 1. {
                    self.burrow_time = ctx.now + self.between(1., 6.);
                }
                Running
            }
            "TASK_ANTLION_FIND_BURROW_OUT_POINT" => self.surface(arg.number(), ctx),
            "TASK_ANTLION_BURROW" => {
                self.set_wings(false);
                Complete
            }
            "TASK_ANTLION_UNBURROW" => self.unburrow(ctx, motor),
            "TASK_ANTLION_VANISH" => {
                self.hide(true);
                if arg.number() != 0. {
                    self.orders.push(Order::Remove);
                }
                Complete
            }
            "TASK_ANTLION_GET_THUMPER_ESCAPE_PATH" => {
                let goal = self.flee_from(self.thumper, ctx);
                Self::run_agitated(npc, goal, motor)
            }
            "TASK_ANTLION_GET_PHYSICS_DANGER_ESCAPE_PATH" => {
                let goal = self.flee_from(self.danger, ctx);
                Self::run_agitated(npc, goal, motor)
            }
            "TASK_ANTLION_GET_PATH_TO_BUGBAIT" => {
                let goal = self.bugbait.take();
                npc.save_position = goal;
                let goal = goal.map(|bait| self.chase_position(ctx.origin, bait));
                Self::run_agitated(npc, goal, motor)
            }
            "TASK_ANTLION_GET_PATH_TO_SAVEPOSITION" => match npc.save_position {
                Some(goal) if motor.path_to(goal, true) => Complete,
                _ => Failed,
            },
            "TASK_ANTLION_FACE_BUGBAIT" => match npc.save_position {
                Some(bait) if motor.face(Goal::Position(bait)) => Complete,
                Some(_) => Running,
                None => Failed,
            },
            _ => return None,
        })
    }
    fn run_task(
        &mut self,
        npc: &mut AiNpc,
        task: &str,
        _arg: &TaskArg,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        use TaskStatus::{Complete, Running};
        let done = |finished: bool| if finished { Complete } else { Running };
        Some(match task {
            "TASK_ANTLION_FACE_JUMP" => {
                let yaw = self.saved_jump.y.atan2(self.saved_jump.x).to_degrees();
                done(motor.face(Goal::Yaw(yaw)))
            }
            "TASK_ANTLION_JUMP" => self.check_landing(npc, ctx, motor),
            "TASK_ANTLION_WAIT_FOR_TRIGGER" => done(!self.named && self.idle_delay <= ctx.now),
            "TASK_ANTLION_CHECK_FOR_UNBORROW" => {
                if self.burrow_time > ctx.now {
                    return Some(Running);
                }
                self.check_unburrow(ctx.now)
            }
            "TASK_ANTLION_BURROW_WAIT" => done(self.burrow_time < ctx.now),
            "TASK_ANTLION_FACE_BUGBAIT" => match npc.save_position {
                Some(bait) => done(motor.face(Goal::Position(bait))),
                None => Complete,
            },
            _ => return None,
        })
    }
}

/// IsLightDamage: half the hits over three.
pub fn is_light_damage(damage: f32, roll: f32) -> bool {
    damage > 3. && roll >= 0.5
}

/// What SelectSchedule does about damage with no enemy to show for it is the shared schedules'
/// (alert and face); its own cover from the shooter is not modeled.
pub const UNSEEN_DAMAGE: [Cond; 2] = [COND_LIGHT_DAMAGE, COND_HEAVY_DAMAGE];

#[cfg(test)]
mod tests;
