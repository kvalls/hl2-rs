//! Schedules and tasks (ai_schedule.cpp, ai_basenpc_schedule.cpp): schedule
//! definitions (the default table plus class schedules parsed from the SDK's
//! "Tasks"/"Interrupts" text format), the MaintainSchedule loop (interrupts, task
//! completion/failure, fail schedules, SelectSchedule/TranslateSchedule through a class
//! trait) and the generic tasks. Movement, facing and activities go through `Motor`,
//! which the host implements over npc.rs. SDK behavior, retail not compared.
mod context;
mod interrupt;
mod paths;
mod select;
use super::conditions::{
    Cond, Conditions, COND_CAN_RANGE_ATTACK1, COND_IN_PVS, COND_SCHEDULE_DONE, COND_TASK_FAILED,
};
use super::state::NpcState;
use crate::npc::Tolerance;
pub use context::Context;
use glam::Vec3;
pub use interrupt::{Ignored, Interruptability};
pub use select::{base_combat_schedule, base_select_schedule, default_select_schedule};
use serde::Serialize;
use std::collections::BTreeMap;

/// A task argument as the SDK schedule text spells it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum TaskArg {
    Number(f32),
    Schedule(String),
    Activity(String),
    Task(String),
    State(String),
    /// MEMORY:<name> (bits_MEMORY_INCOVER, FLINCHED, ...).
    Memory(String),
}
pub use super::memory::{MEMORY_FLINCHED, MEMORY_INCOVER};
impl TaskArg {
    pub fn parse(text: &str) -> Self {
        let (kind, value) = text.split_once(':').unwrap_or(("", text));
        match kind.to_ascii_uppercase().as_str() {
            "SCHEDULE" => Self::Schedule(value.into()),
            "ACTIVITY" => Self::Activity(value.into()),
            "TASK" => Self::Task(value.into()),
            "NPC_STATE" | "STATE" => Self::State(value.into()),
            "MEMORY" => Self::Memory(value.to_ascii_uppercase()),
            _ => Self::Number(text.parse().unwrap_or(0.)),
        }
    }
    pub fn number(&self) -> f32 {
        match self {
            Self::Number(n) => *n,
            _ => 0.,
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Schedule {
    pub name: String,
    pub tasks: Vec<(String, TaskArg)>,
    pub interrupts: Conditions,
}
impl Schedule {
    /// Parse the SDK text format ("Tasks" pairs then "Interrupts" condition names).
    /// Unknown condition names are reported.
    pub fn parse(name: &str, text: &str) -> Result<Self, String> {
        let mut tokens = text.split_whitespace();
        let mut tasks = Vec::new();
        let mut interrupts = Conditions::default();
        let mut section = "";
        while let Some(token) = tokens.next() {
            match token {
                "Tasks" | "Interrupts" => section = token,
                _ if section == "Tasks" => {
                    let arg = tokens
                        .next()
                        .ok_or_else(|| format!("{name}: {token} without argument"))?;
                    tasks.push((token.to_owned(), TaskArg::parse(arg)));
                }
                _ if section == "Interrupts" => {
                    interrupts.set(
                        Cond::from_name(token).ok_or_else(|| format!("{name}: unknown {token}"))?,
                    );
                }
                _ => return Err(format!("{name}: {token} outside a section")),
            }
        }
        Ok(Self {
            name: name.into(),
            tasks,
            interrupts,
        })
    }
}

/// All known schedules by name.
#[derive(Clone, Debug)]
pub struct Schedules(pub BTreeMap<String, Schedule>);
impl Default for Schedules {
    fn default() -> Self {
        let mut map = BTreeMap::new();
        for (name, tasks, interrupts) in super::default_schedules::DEFAULT_SCHEDULES
            .iter()
            .chain(super::follow_schedules::FOLLOW_SCHEDULES)
            .copied()
        {
            let mut set = Conditions::default();
            for c in interrupts.iter() {
                if let Some(c) = Cond::from_name(c) {
                    set.set(c);
                }
            }
            map.insert(
                (*name).to_owned(),
                Schedule {
                    name: (*name).to_owned(),
                    tasks: tasks
                        .iter()
                        .map(|(t, a)| ((*t).to_owned(), TaskArg::parse(a)))
                        .collect(),
                    interrupts: set,
                },
            );
        }
        Self(map)
    }
}

/// Where a face/path task points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Goal {
    Position(Vec3),
    /// A yaw in degrees (TASK_FACE_IDEAL, turns).
    Yaw(f32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum MoveStatus {
    Idle,
    Moving,
    Arrived,
    Failed,
}
/// The motor/navigator the host provides (npc.rs Controller, animation state).
pub trait Motor {
    fn set_activity(&mut self, activity: &str);
    /// Play `activity` (or a sequence name) when the rig provides it; true when started.
    fn try_set_activity(&mut self, activity: &str) -> bool {
        self.set_activity(activity);
        true
    }
    /// The walk or run of the way just found (SetMovementActivity).
    fn set_movement_activity(&mut self, activity: &str) {
        self.set_activity(activity);
    }
    /// Advance origin and yaw by authored root motion on the active sequence (`AutoMovement`).
    fn auto_movement(&mut self, _finish: bool) -> bool {
        false
    }
    /// Teleport + SetIdealYaw: at `origin` facing `yaw` at once, any move dropped.
    fn teleport(&mut self, _origin: Vec3, _yaw: f32) {}
    /// SetIdealActivity of the activity already playing: MaintainActivity changes the
    /// sequence only when SelectWeightedSequence picks another one (cycle 0); the same
    /// sequence keeps playing. Hosts without weighted sequences restart it.
    fn reselect_activity(&mut self, activity: &str) {
        self.set_activity(activity);
    }
    /// The current activity's sequence has finished (m_fSequenceFinished).
    fn activity_finished(&self) -> bool;
    /// Stop; true once stopped.
    fn stop_moving(&mut self) -> bool;
    /// Turn toward the goal; true when facing within tolerance.
    fn face(&mut self, goal: Goal) -> bool;
    /// How near its goal a blocked move of the next `path_to` arrives.
    fn set_tolerance(&mut self, _tolerance: Tolerance) {}
    /// Build a route; false when there is none.
    fn path_to(&mut self, goal: Vec3, run: bool) -> bool;
    /// The same with a movement of its own (SetMovementActivity after the route is built).
    fn path_with(&mut self, goal: Vec3, style: crate::npc::MoveStyle) -> bool {
        self.path_to(goal, style == crate::npc::MoveStyle::Run)
    }
    /// CAI_Navigator::SetArrivalDirection: the yaw the route just built is to arrive with.
    fn arrive_facing(&mut self, _yaw: f32) {}
    fn movement(&self) -> MoveStatus;
    /// CAI_TacticalServices::FindCoverPos(threat, threat eye, min, max) from the NPC: a
    /// graph node the threat's eye cannot see. None when there is none (or no graph).
    fn find_cover(
        &mut self,
        _threat: Vec3,
        _threat_eye: Vec3,
        _min: f32,
        _max: f32,
    ) -> Option<Vec3> {
        None
    }
    /// The same from `near` instead of the NPC's own place; `threat` with its eye.
    fn find_cover_near(
        &mut self,
        _near: Vec3,
        _threat: (Vec3, Vec3),
        _min: f32,
        _max: f32,
    ) -> Option<Vec3> {
        None
    }
    /// What the searches from now on respect, and the posture the activities take.
    fn set_tactics(&mut self, _tactics: &super::standoff::Tactics) {}
    /// CAI_TacticalServices::FindLos(threat, threat eye, min, max): a graph node in range
    /// of the threat from which the weapon sees the threat's eye, or a place beside the NPC, or
    /// (`here`) its own.
    fn find_los(&mut self, _: (Vec3, Vec3), _range: (f32, f32), _here: bool) -> Option<Vec3> {
        None
    }
    /// CAI_TacticalServices::FindBackAwayPos(threat): where to back away to.
    fn find_backaway(&mut self, _threat: Vec3) -> Option<Vec3> {
        None
    }
    /// The mapper's place to step out of the player's way, if one is near.
    fn step_aside(&mut self, _player: Vec3) -> Option<Vec3> {
        None
    }
    /// TASK_MOVE_AWAY_PATH's place to run to, `distance` away.
    fn find_move_away(&mut self, _distance: f32) -> Option<Vec3> {
        None
    }
    /// For 2 s the body stays turned as it is while the NPC walks.
    fn hold_facing(&mut self) {}
    /// A route in NAV_FLY: the legs to `goal` (the last may stop within `tolerance` of it), or None.
    fn fly_route(&mut self, _goal: Vec3, _tolerance: f32) -> Option<Vec<Vec3>> {
        None
    }
    /// A wander in NAV_FLY of about `length`, straight on when it is `onward`: its points, or None
    /// when it cannot start.
    fn fly_patrol(&mut self, _length: f32, _onward: bool, _seed: &mut u64) -> Option<Vec<Vec3>> {
        None
    }
}

/// A class's schedule hooks (SelectSchedule, TranslateSchedule, StartTask/RunTask).
pub trait Behavior {
    fn select_schedule(&mut self, npc: &mut AiNpc, ctx: &Context) -> String {
        default_select_schedule(npc, ctx)
    }
    /// TranslateSchedule (the class reads the NPC's conditions and enemy, like the SDK's
    /// member function).
    fn translate_schedule(&mut self, name: &str, _npc: &mut AiNpc, _ctx: &Context) -> String {
        name.to_owned()
    }
    /// BuildScheduleTestBits: class interrupts added to the current schedule's.
    fn custom_interrupts(&self, _npc: &AiNpc) -> Conditions {
        Conditions::default()
    }
    /// BuildScheduleTestBits: what does not interrupt the current schedule after all.
    fn ignored_interrupts(&self, _npc: &AiNpc) -> Conditions {
        Conditions::default()
    }
    fn select_fail_schedule(&mut self, npc: &AiNpc, _failed: &str) -> String {
        npc.fail_schedule
            .clone()
            .unwrap_or_else(|| "SCHED_FAIL".into())
    }
    /// Start a class task; None when the class does not know it.
    fn start_task(
        &mut self,
        _npc: &mut AiNpc,
        _task: &str,
        _arg: &TaskArg,
        _ctx: &Context,
        _motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        None
    }
    fn run_task(
        &mut self,
        _npc: &mut AiNpc,
        _task: &str,
        _arg: &TaskArg,
        _ctx: &Context,
        _motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        None
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum TaskStatus {
    Running,
    Complete,
    Failed,
}

/// The schedule-relevant part of CAI_BaseNPC.
#[derive(Clone, Debug, Default, Serialize)]
pub struct AiNpc {
    pub entity: usize,
    /// bits_MEMORY_* the NPC remembers (Remember/Forget by name: INCOVER, FLINCHED).
    pub memory: std::collections::BTreeSet<String>,
    /// m_flNextFlinchTime: damage after it forgets bits_MEMORY_FLINCHED.
    pub next_flinch: f64,
    pub state: NpcState,
    pub ideal_state: NpcState,
    pub conditions: Conditions,
    pub enemy: Option<usize>,
    #[serde(skip)]
    pub enemies: super::memory::Enemies,
    /// m_flIgnoreDangerSoundsUntil.
    #[serde(skip)]
    pub ignores_danger_until: f64,
    pub schedule: Option<String>,
    pub task: usize,
    task_started: bool,
    /// GetTimeScheduleStarted() == curtime: the schedule began in this think.
    schedule_begins: bool,
    pub fail_schedule: Option<String>,
    #[serde(skip)]
    pub(super) ignored: Ignored,
    /// Where an aiscripted_schedule sends it, and whether it runs.
    #[serde(skip)]
    pub script_goal: Option<(Vec3, bool)>,
    /// TASK_SET_TOLERANCE_DISTANCE of the running schedule.
    path_tolerance: Option<f32>,
    wait_until: f64,
    pub save_position: Option<Vec3>,
    pub last_position: Option<Vec3>,
    pub activity: String,
    /// Diagnostics: tasks no implementation knew (failed).
    pub unsupported_tasks: BTreeMap<String, u32>,
    pub schedule_changes: u32,
    /// Diagnostics: the last task that failed, as "SCHEDULE/TASK".
    pub last_failed_task: Option<String>,
    /// CAI_ShotRegulator of the active gun (bits_CAP_USE_SHOT_REGULATOR humanoids).
    pub shot_regulator: Option<crate::npc_weapons::ShotRegulator>,
    /// bits_MEMORY_HAD_LOS: the enemy was in line of sight at the last think.
    pub had_enemy_los: bool,
    /// GOALTYPE_ENEMY navigation: the chase path's goal position and the earliest next
    /// repath (UpdateEnemyPos).
    pub enemy_goal: Option<Vec3>,
    enemy_repath_at: f64,
    /// m_UnreachableEnts: entities a path request failed to reach, until the expiry or
    /// until they move more than 120 units from where they were.
    pub unreachable: Vec<Unreachable>,
    /// m_flTimeEnemyAcquired.
    #[serde(skip)]
    pub enemy_since: f64,
    /// ForceChooseNewEnemy (RememberUnreachable of the enemy): ChooseEnemy runs again.
    pub force_choose_enemy: bool,
    /// SelectIdealState's SquadNewEnemy: the new enemy an idle or alert NPC tells its squad
    /// about (the host passes it on).
    #[serde(skip)]
    pub squad_alert: Option<usize>,
    /// Its place among those who attack the same enemy.
    #[serde(skip)]
    pub slots: super::squad::Slots,
}

/// UnreachableEnt_t.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Unreachable {
    pub entity: usize,
    pub expires: f64,
    pub location: Vec3,
}
/// RememberUnreachable's default duration (NPC_UNREACHABLE_TIMEOUT).
pub const UNREACHABLE_TIME: f64 = 3.;
/// IsUnreachable: an entity that moved this far is tested again.
const UNREACHABLE_DIST_TOLERANCE: f32 = 120.;

/// WorldSpaceCenter to the enemy's WorldSpaceCenter (both standing 72-unit hulls: the
/// centers sit 36 units above the origins, so the offsets cancel).
fn enemy_center_distance(ctx: &Context) -> Option<f32> {
    ctx.enemy.map(|(_, p)| p.distance(ctx.origin))
}

/// Up to this many tasks may complete in one think (MaintainSchedule's loop limit).
const MAX_TASKS_PER_THINK: usize = 8;

impl AiNpc {
    /// NPCInit: it is to idle, and has no state until it first thinks.
    pub fn new(entity: usize) -> Self {
        Self {
            entity,
            ideal_state: NpcState::Idle,
            ..Default::default()
        }
    }
    /// GetEnemyLKP: the enemy's last known position from memory (which follows the enemy
    /// while seen and for AI_FREE_KNOWLEDGE_DURATION after), else its current position.
    /// The face and attack tasks aim here; before, they tracked an unseen enemy forever.
    fn enemy_position(&self, ctx: &Context) -> Option<Vec3> {
        self.enemy
            .and_then(|e| self.enemies.find(Some(e)))
            .map(|m| m.last_known)
            .or(ctx.enemy.map(|e| e.1))
    }
    /// CAI_BaseNPC::RememberUnreachable(entity, duration -1): 3 s from now, at its
    /// current position; the enemy itself also forces a new ChooseEnemy.
    pub fn remember_unreachable(&mut self, entity: usize, position: Vec3, now: f64) {
        if self.enemy == Some(entity) {
            self.force_choose_enemy = true;
        }
        let expires = now + UNREACHABLE_TIME;
        match self.unreachable.iter_mut().find(|u| u.entity == entity) {
            Some(u) => {
                u.expires = expires;
                u.location = position;
            }
            None => self.unreachable.push(Unreachable {
                entity,
                expires,
                location: position,
            }),
        }
    }
    /// CAI_BaseNPC::IsUnreachable: remembered, not expired and within 120 units of where
    /// it was (an expired or moved record is dropped).
    pub fn is_unreachable(&mut self, entity: usize, position: Vec3, now: f64) -> bool {
        let Some(index) = self.unreachable.iter().position(|u| u.entity == entity) else {
            return false;
        };
        let u = self.unreachable[index];
        if now > u.expires || position.distance(u.location) > UNREACHABLE_DIST_TOLERANCE {
            self.unreachable.swap_remove(index);
            return false;
        }
        true
    }
    /// The read-only IsUnreachable (BestEnemy's reachability), without dropping records.
    pub fn unreachable_now(&self, entity: usize, position: Vec3, now: f64) -> bool {
        self.unreachable.iter().any(|u| {
            u.entity == entity
                && now <= u.expires
                && position.distance(u.location) <= UNREACHABLE_DIST_TOLERANCE
        })
    }
    /// SetSchedule from outside the selection (scripted schedules). One that has not thought yet
    /// gets its state with it, or its first think would select another (ScheduledMoveToGoalEntity).
    pub fn force_schedule(&mut self, name: &str) {
        if self.state == NpcState::None {
            self.state = self.ideal_state;
        }
        self.set_schedule(name.into());
    }
    /// ACT_IDLE as the ideal activity: CAI_BaseNPC::SetTurnActivity when a face task
    /// starts unfaced (turn activities ACT_90_LEFT/RIGHT, ACT_180_LEFT are not modeled)
    /// and GetStoppedActivity when movement stops (no arrival activities modeled). It
    /// also ends a finished gesture such as a harass wave.
    pub fn set_turn_activity(&mut self, motor: &mut dyn Motor) {
        if self.activity != "ACT_IDLE" {
            self.activity = "ACT_IDLE".into();
            motor.set_activity("ACT_IDLE");
        }
    }
    /// CAI_BaseHumanoid::StartTaskRangeAttack1: fail in the rest interval, else one
    /// shot (OnRangeAttack1 + ACT_RANGE_ATTACK1 restarted) or the angry idle mid-burst.
    fn start_regulated_attack(
        &mut self,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        let regulator = self.shot_regulator.as_mut()?;
        if regulator.is_in_rest_interval(ctx.now) {
            return Some(TaskStatus::Failed);
        }
        let activity = if regulator.should_shoot(ctx.now) {
            regulator.on_range_attack1(ctx.now, enemy_center_distance(ctx));
            "ACT_RANGE_ATTACK1"
        } else {
            "ACT_IDLE_ANGRY"
        };
        self.activity = activity.into();
        motor.set_activity(activity);
        Some(TaskStatus::Running)
    }
    /// CAI_BaseHumanoid::RunTaskRangeAttack1: keep facing the enemy; when the shot's
    /// activity ends, shoot again within the burst, else complete at the rest.
    fn run_regulated_attack(&mut self, ctx: &Context, motor: &mut dyn Motor) -> Option<TaskStatus> {
        self.shot_regulator.as_ref()?;
        if let Some(p) = self.enemy_position(ctx) {
            motor.face(Goal::Position(p));
        }
        if !motor.activity_finished() {
            return Some(TaskStatus::Running);
        }
        if self.enemy.is_none() {
            return Some(TaskStatus::Complete);
        }
        let regulator = self.shot_regulator.as_mut()?;
        if !regulator.is_in_rest_interval(ctx.now) {
            if regulator.should_shoot(ctx.now) {
                regulator.on_range_attack1(ctx.now, enemy_center_distance(ctx));
                self.activity = "ACT_RANGE_ATTACK1".into();
                motor.set_activity("ACT_RANGE_ATTACK1");
            }
            return Some(TaskStatus::Running);
        }
        Some(TaskStatus::Complete)
    }
    fn set_schedule(&mut self, name: String) {
        self.enemy_goal = None;
        self.schedule = Some(name);
        self.task = 0;
        self.task_started = false;
        self.schedule_begins = true;
        self.fail_schedule = None;
        self.path_tolerance = None;
        self.ignored = Ignored::default();
        // SetSchedule's m_Conditions.ClearAll(): one raised while selecting does not interrupt.
        let in_pvs = self.conditions.has(COND_IN_PVS);
        self.conditions = Conditions::default();
        if in_pvs {
            self.conditions.set(COND_IN_PVS);
        }
        self.schedule_changes += 1;
    }
    /// CAI_BaseNPC::MaintainSchedule for one think.
    pub fn maintain(
        &mut self,
        schedules: &Schedules,
        behavior: &mut dyn Behavior,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) {
        self.hold_ignored();
        self.schedule_begins = false;
        for _ in 0..MAX_TASKS_PER_THINK {
            let current = self.schedule.as_ref().and_then(|n| schedules.0.get(n));
            let failed = self.conditions.has(COND_TASK_FAILED);
            let custom = behavior.custom_interrupts(self);
            let ignored = behavior.ignored_interrupts(self);
            let resting = self
                .shot_regulator
                .as_ref()
                .is_some_and(|r| r.is_in_rest_interval(ctx.now));
            let valid = current.is_some_and(|s| {
                let mut interrupts = s.interrupts.union(custom).without(ignored);
                // CAI_BaseHumanoid::BuildScheduleTestBits: COND_CAN_RANGE_ATTACK1 does not
                // interrupt while the shot regulator rests.
                if resting {
                    interrupts.clear(COND_CAN_RANGE_ATTACK1);
                }
                !failed
                    && !self.conditions.has(COND_SCHEDULE_DONE)
                    && !self.conditions.intersects(interrupts)
            });
            if !valid || self.state != self.ideal_state {
                self.slots.vacate();
                self.select_ideal_state(ctx);
                // A state change means an entirely new schedule, even after a failure.
                let next = if failed && self.state == self.ideal_state {
                    let name = self.schedule.clone().unwrap_or_default();
                    behavior.select_fail_schedule(self, &name)
                } else {
                    self.enter_ideal_state();
                    behavior.select_schedule(self, ctx)
                };
                let next = behavior.translate_schedule(&next, self, ctx);
                let next = if schedules.0.contains_key(&next) {
                    next
                } else {
                    *self
                        .unsupported_tasks
                        .entry(format!("schedule {next}"))
                        .or_default() += 1;
                    "SCHED_IDLE_STAND".into()
                };
                self.set_schedule(next);
            }
            let Some(schedule) = self
                .schedule
                .as_ref()
                .and_then(|n| schedules.0.get(n))
                .cloned()
            else {
                return;
            };
            let Some((task, arg)) = schedule.tasks.get(self.task).cloned() else {
                self.conditions.set(COND_SCHEDULE_DONE);
                continue;
            };
            motor.set_tolerance(Tolerance::Path(self.path_tolerance));
            let status = if !self.task_started {
                self.task_started = true;
                // SetSchedule's GetNavigator()->ClearGoal(): a new schedule drops the old move.
                let _ = self.task == 0 && motor.stop_moving();
                self.start_task(behavior, &task, &arg, ctx, motor)
            } else {
                self.run_task(behavior, &task, &arg, ctx, motor)
            };
            match status {
                TaskStatus::Running => return,
                TaskStatus::Complete => {
                    self.task += 1;
                    self.task_started = false;
                    if self.task >= schedule.tasks.len() {
                        self.release_ignored();
                        self.conditions.set(COND_SCHEDULE_DONE);
                    }
                }
                TaskStatus::Failed => {
                    self.conditions.set(COND_TASK_FAILED);
                    self.last_failed_task = Some(format!(
                        "{}/{task}",
                        self.schedule.as_deref().unwrap_or_default()
                    ));
                }
            }
        }
    }
    fn start_task(
        &mut self,
        behavior: &mut dyn Behavior,
        task: &str,
        arg: &TaskArg,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> TaskStatus {
        if let Some(status) = behavior.start_task(self, task, arg, ctx, motor) {
            return status;
        }
        if task == "TASK_AISCRIPTED_GET_PATH_TO_GOAL" {
            return self.path_to_script_goal(motor);
        }
        if task == "TASK_SET_TOLERANCE_DISTANCE" {
            self.path_tolerance = Some(arg.number().trunc());
            return TaskStatus::Complete;
        }
        if task == "TASK_RANGE_ATTACK1" {
            if let Some(status) = self.start_regulated_attack(ctx, motor) {
                return status;
            }
        }
        let status = self.start_generic_task(behavior, task, arg, ctx, motor);
        // StartTask TASK_FACE_TARGET always calls SetTurnActivity; the other face tasks
        // when not facing yet.
        if task == "TASK_FACE_TARGET" && status != TaskStatus::Failed
            || task.starts_with("TASK_FACE_") && status == TaskStatus::Running
        {
            self.set_turn_activity(motor);
        }
        status
    }
    fn start_generic_task(
        &mut self,
        behavior: &mut dyn Behavior,
        task: &str,
        arg: &TaskArg,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> TaskStatus {
        use TaskStatus::*;
        let face = |motor: &mut dyn Motor, goal: Option<Vec3>| match goal {
            Some(p) => {
                if motor.face(Goal::Position(p)) {
                    Complete
                } else {
                    Running
                }
            }
            None => Failed,
        };
        match task {
            "TASK_WAIT" | "TASK_WAIT_FACE_ENEMY" => {
                self.wait_until = ctx.now + f64::from(arg.number());
                self.run_task(behavior, task, arg, ctx, motor)
            }
            "TASK_WAIT_RANDOM" => {
                // RandomFloat(0, flTaskData).
                self.wait_until = ctx.now + f64::from(ctx.random * arg.number());
                self.run_task(behavior, task, arg, ctx, motor)
            }
            "TASK_WAIT_INDEFINITE" => Running,
            // SetWait(4): after 4 s of falling the SDK slams the ground entity (done here
            // by completing).
            "TASK_FALL_TO_GROUND" => {
                self.wait_until = ctx.now + 4.;
                self.run_task(behavior, task, arg, ctx, motor)
            }
            "TASK_WAIT_PVS"
            | "TASK_SOUND_WAKE"
            | "TASK_SOUND_DIE"
            | "TASK_ANNOUNCE_ATTACK"
            | "TASK_SET_ROUTE_SEARCH_TIME"
            | "TASK_SET_TOLERANCE_DISTANCE"
            | "TASK_IGNORE_OLD_ENEMIES"
            | "TASK_DEFER_DODGE"
            | "TASK_SPEAK_SENTENCE" => Complete,
            // SetIdealActivity: CAI_BaseNPC::SetActivity and MaintainActivity leave a
            // running activity alone unless its re-rolled weighted sequence differs
            // (SCHED_IDLE_STAND repeats every 5 s; restarting the idle jerked the head).
            // Remember/Forget (bits_MEMORY_*).
            "TASK_REMEMBER" | "TASK_FORGET" => {
                if let TaskArg::Memory(m) = arg {
                    if task == "TASK_REMEMBER" {
                        self.memory.insert(m.clone());
                    } else {
                        self.memory.remove(m);
                    }
                }
                Complete
            }
            "TASK_SET_ACTIVITY" => {
                if let TaskArg::Activity(a) = arg {
                    if self.activity == *a {
                        motor.reselect_activity(a);
                    } else {
                        self.activity = a.clone();
                        motor.set_activity(a);
                    }
                }
                Complete
            }
            "TASK_STOP_MOVING" => {
                if motor.stop_moving() {
                    // SetIdealActivity(GetStoppedActivity()): ACT_IDLE (no arrival
                    // activities are modeled).
                    self.set_turn_activity(motor);
                    Complete
                } else {
                    Running
                }
            }
            "TASK_SET_FAIL_SCHEDULE" => {
                if let TaskArg::Schedule(s) = arg {
                    self.fail_schedule = Some(s.clone());
                }
                Complete
            }
            "TASK_SET_SCHEDULE" => {
                if let TaskArg::Schedule(s) = arg {
                    let s = behavior.translate_schedule(s, self, ctx);
                    self.set_schedule(s);
                    // The new schedule starts on the next loop iteration.
                    self.task_started = false;
                    return Running;
                }
                Failed
            }
            "TASK_SUGGEST_STATE" => {
                if let TaskArg::State(s) = arg {
                    self.ideal_state = match s.as_str() {
                        "NPC_STATE_IDLE" | "IDLE" => NpcState::Idle,
                        "NPC_STATE_ALERT" | "ALERT" => NpcState::Alert,
                        "NPC_STATE_COMBAT" | "COMBAT" => NpcState::Combat,
                        _ => self.ideal_state,
                    };
                }
                Complete
            }
            "TASK_FACE_ENEMY" => face(motor, self.enemy_position(ctx)),
            "TASK_FACE_PLAYER" => face(motor, ctx.player),
            "TASK_FACE_TARGET" => face(motor, ctx.target),
            "TASK_FACE_SAVEPOSITION" => face(motor, self.save_position),
            "TASK_FACE_IDEAL" | "TASK_FACE_REASONABLE" => {
                face(motor, self.enemy_position(ctx).or(ctx.best_sound)).max_complete()
            }
            "TASK_TURN_LEFT" | "TASK_TURN_RIGHT" => {
                let sign = if task == "TASK_TURN_LEFT" { 1. } else { -1. };
                if motor.face(Goal::Yaw(sign * arg.number())) {
                    Complete
                } else {
                    Running
                }
            }
            "TASK_STORE_LASTPOSITION" => {
                self.last_position = Some(ctx.origin);
                Complete
            }
            "TASK_CLEAR_LASTPOSITION" => {
                self.last_position = None;
                Complete
            }
            "TASK_FIND_BACKAWAY_FROM_SAVEPOSITION" => {
                paths::backaway(self.save_position, ctx, motor)
            }
            "TASK_MOVE_AWAY_PATH" => paths::move_away(arg.number(), ctx, motor),
            "TASK_STORE_ENEMY_POSITION_IN_SAVEPOSITION" => {
                // GetEnemy()->GetAbsOrigin(), not the LKP.
                self.save_position = ctx.enemy.map(|e| e.1);
                Complete
            }
            "TASK_STORE_BESTSOUND_REACTORIGIN_IN_SAVEPOSITION" => {
                self.save_position = ctx.best_sound;
                ctx.best_sound.map_or(Failed, |_| Complete)
            }
            "TASK_GET_CHASE_PATH_TO_ENEMY" => {
                // The enemy itself when it is within flTaskData of its last known
                // position (chained TASK_GET_PATH_TO_ENEMY), else the LKP.
                let Some((_, p)) = ctx.enemy else {
                    return Failed;
                };
                let lkp = ctx.enemy_lkp.unwrap_or(p);
                if p.distance_squared(lkp) < arg.number().powi(2) {
                    self.path_to_enemy(ctx, motor)
                } else {
                    self.path_to_enemy_lkp(ctx, motor)
                }
            }
            "TASK_GET_PATH_TO_ENEMY" => self.path_to_enemy(ctx, motor),
            "TASK_GET_PATH_TO_RANGE_ENEMY_LKP_LOS" => match ctx.enemy {
                Some((_, p)) if motor.path_to(p, true) => Complete,
                _ => Failed,
            },
            "TASK_GET_PATH_TO_ENEMY_LOS" | "TASK_GET_PATH_TO_ENEMY_LKP_LOS" => {
                self.path_to_line_of_fire(ctx, motor)
            }
            "TASK_GET_PATH_TO_ENEMY_LKP" => self.path_to_enemy_lkp(ctx, motor),
            "TASK_FIND_COVER_FROM_ENEMY" | "TASK_FIND_COVER_FROM_ORIGIN" => {
                paths::cover(task, ctx, motor)
            }
            "TASK_FIND_COVER_FROM_BEST_SOUND" => paths::cover_from_sound(ctx, motor),
            "TASK_RUN_PATH_TIMED" => {
                self.activity = "ACT_RUN".into();
                motor.set_movement_activity("ACT_RUN");
                self.wait_until = ctx.now + f64::from(arg.number());
                Running
            }
            "TASK_WAIT_FACE_ENEMY_RANDOM" => {
                self.wait_until = ctx.now + f64::from(ctx.random * arg.number());
                self.run_task(behavior, task, arg, ctx, motor)
            }
            "TASK_GET_PATH_TO_TARGET" => paths::to(ctx.target, true, motor),
            "TASK_GET_PATH_TO_LASTPOSITION" => paths::to(self.last_position, true, motor),
            "TASK_GET_PATH_TO_SAVEPOSITION" => paths::to(self.save_position, false, motor),
            "TASK_GET_PATH_TO_BESTSOUND" => paths::to(ctx.best_sound, false, motor),
            "TASK_RUN_PATH"
            | "TASK_WALK_PATH"
            | "TASK_RUN_PATH_FLEE"
            | "TASK_ITEM_RUN_PATH"
            | "TASK_WEAPON_RUN_PATH" => {
                let activity = if task == "TASK_WALK_PATH" {
                    "ACT_WALK"
                } else {
                    "ACT_RUN"
                };
                // "Cover is void once I move."
                self.memory.remove(MEMORY_INCOVER);
                self.activity = activity.into();
                motor.set_movement_activity(activity);
                Complete
            }
            "TASK_WAIT_FOR_MOVEMENT"
            | "TASK_PLAY_SEQUENCE"
            | "TASK_RANGE_ATTACK1"
            | "TASK_RANGE_ATTACK2"
            | "TASK_MELEE_ATTACK1"
            | "TASK_MELEE_ATTACK2"
            | "TASK_RELOAD"
            | "TASK_BIG_FLINCH"
            | "TASK_SMALL_FLINCH" => {
                let activity = match task {
                    "TASK_RANGE_ATTACK1" => Some("ACT_RANGE_ATTACK1"),
                    "TASK_RANGE_ATTACK2" => Some("ACT_RANGE_ATTACK2"),
                    "TASK_MELEE_ATTACK1" => Some("ACT_MELEE_ATTACK1"),
                    "TASK_MELEE_ATTACK2" => Some("ACT_MELEE_ATTACK2"),
                    "TASK_RELOAD" => Some("ACT_RELOAD"),
                    "TASK_BIG_FLINCH" => Some("ACT_BIG_FLINCH"),
                    "TASK_SMALL_FLINCH" => Some("ACT_SMALL_FLINCH"),
                    _ => match arg {
                        TaskArg::Activity(a) => Some(a.as_str()),
                        _ => None,
                    },
                };
                // TASK_SMALL/BIG_FLINCH: Remember(bits_MEMORY_FLINCHED), the next full
                // flinch no sooner than U(3, 5) s.
                if matches!(task, "TASK_SMALL_FLINCH" | "TASK_BIG_FLINCH") {
                    self.memory.insert(MEMORY_FLINCHED.into());
                    self.next_flinch = ctx.now + 3. + 2. * f64::from(ctx.random);
                }
                if let Some(a) = activity {
                    self.activity = a.into();
                    motor.set_activity(a);
                }
                Running
            }
            _ => {
                *self.unsupported_tasks.entry(task.to_owned()).or_default() += 1;
                Failed
            }
        }
    }
    fn run_task(
        &mut self,
        behavior: &mut dyn Behavior,
        task: &str,
        arg: &TaskArg,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> TaskStatus {
        if let Some(status) = behavior.run_task(self, task, arg, ctx, motor) {
            return status;
        }
        use TaskStatus::*;
        match task {
            // FL_ONGROUND.
            "TASK_FALL_TO_GROUND" => done_if(!ctx.airborne || ctx.now >= self.wait_until),
            "TASK_WAIT" | "TASK_WAIT_RANDOM" => done_if(ctx.now >= self.wait_until),
            "TASK_RUN_PATH_TIMED" => {
                if ctx.now >= self.wait_until
                    || matches!(motor.movement(), MoveStatus::Idle | MoveStatus::Arrived)
                {
                    Complete
                } else {
                    Running
                }
            }
            "TASK_WAIT_FACE_ENEMY" | "TASK_WAIT_FACE_ENEMY_RANDOM" => {
                if let Some((_, p)) = ctx.enemy {
                    motor.face(Goal::Position(p));
                }
                done_if(ctx.now >= self.wait_until)
            }
            "TASK_WAIT_INDEFINITE" => Running,
            "TASK_STOP_MOVING" => {
                if motor.stop_moving() {
                    // SetIdealActivity(GetStoppedActivity()): ACT_IDLE (no arrival
                    // activities are modeled).
                    self.set_turn_activity(motor);
                    Complete
                } else {
                    Running
                }
            }
            "TASK_FACE_ENEMY"
            | "TASK_FACE_TARGET"
            | "TASK_FACE_PLAYER"
            | "TASK_FACE_SAVEPOSITION"
            | "TASK_FACE_IDEAL"
            | "TASK_FACE_REASONABLE" => {
                let goal = match task {
                    "TASK_FACE_TARGET" => ctx.target,
                    "TASK_FACE_PLAYER" => ctx.player,
                    "TASK_FACE_SAVEPOSITION" => self.save_position,
                    _ => self.enemy_position(ctx).or(ctx.best_sound),
                };
                match goal {
                    Some(p) if motor.face(Goal::Position(p)) => Complete,
                    Some(_) => Running,
                    None => Complete,
                }
            }
            "TASK_TURN_LEFT" | "TASK_TURN_RIGHT" => {
                let sign = if task == "TASK_TURN_LEFT" { 1. } else { -1. };
                done_if(motor.face(Goal::Yaw(sign * arg.number())))
            }
            "TASK_WAIT_FOR_MOVEMENT" if self.repath_to_enemy(ctx, motor) == Some(false) => Failed,
            "TASK_WAIT_FOR_MOVEMENT" => match motor.movement() {
                MoveStatus::Moving => Running,
                MoveStatus::Failed => Failed,
                MoveStatus::Arrived | MoveStatus::Idle => {
                    // The goal ended: SetIdealActivity(GetStoppedActivity()).
                    self.set_turn_activity(motor);
                    Complete
                }
            },
            "TASK_RANGE_ATTACK1" if self.shot_regulator.is_some() => {
                self.run_regulated_attack(ctx, motor).unwrap_or(Complete)
            }
            "TASK_RELOAD" => {
                if motor.activity_finished() {
                    // RunAttackTask: a reload ends with GetShotRegulator()->Reset(false),
                    // a fresh burst after a rest.
                    if let Some(regulator) = self.shot_regulator.as_mut() {
                        regulator.reset(false, ctx.now);
                    }
                    Complete
                } else {
                    Running
                }
            }
            "TASK_PLAY_SEQUENCE" | "TASK_RANGE_ATTACK1" | "TASK_RANGE_ATTACK2"
            | "TASK_MELEE_ATTACK1" | "TASK_MELEE_ATTACK2" | "TASK_BIG_FLINCH"
            | "TASK_SMALL_FLINCH" => done_if(motor.activity_finished()),
            _ => Running,
        }
    }
}
/// A task that waits for `finished`.
fn done_if(finished: bool) -> TaskStatus {
    if finished {
        TaskStatus::Complete
    } else {
        TaskStatus::Running
    }
}
trait MaxComplete {
    fn max_complete(self) -> Self;
}
impl MaxComplete for TaskStatus {
    /// Facing an absent ideal yaw completes (the motor keeps its yaw).
    fn max_complete(self) -> Self {
        if self == TaskStatus::Failed {
            TaskStatus::Complete
        } else {
            self
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ai::conditions::{COND_NEW_ENEMY, COND_PROVOKED, COND_SEE_ENEMY};

    #[derive(Default)]
    pub struct FakeMotor {
        /// stop_moving calls.
        pub stops: u32,
        pub activity: String,
        pub finished: bool,
        pub facing_ticks: u32,
        pub path: Option<Vec3>,
        /// The yaw the last path is to arrive with.
        pub arrival: Option<f32>,
        pub status: Option<MoveStatus>,
        pub activities: Vec<String>,
        /// path_to fails (no route) and counts the requests.
        pub no_route: bool,
        pub path_requests: u32,
        /// SetIdealActivity calls for the activity already playing.
        pub reselects: u32,
        pub teleported: Option<(Vec3, f32)>,
        pub tolerance: Tolerance,
        /// The tolerance of each path_to.
        pub walks: Vec<Tolerance>,
        /// What a search for a line of fire finds, and whether its own place would have done.
        pub line_of_fire: Option<Vec3>,
        pub own_place: Vec<bool>,
    }
    impl Motor for FakeMotor {
        fn find_los(&mut self, _: (Vec3, Vec3), _: (f32, f32), here: bool) -> Option<Vec3> {
            self.own_place.push(here);
            self.line_of_fire
        }
        fn set_activity(&mut self, activity: &str) {
            self.activity = activity.into();
            self.activities.push(activity.into());
        }
        fn reselect_activity(&mut self, _activity: &str) {
            self.reselects += 1;
        }
        fn teleport(&mut self, origin: Vec3, yaw: f32) {
            self.teleported = Some((origin, yaw));
        }
        fn activity_finished(&self) -> bool {
            self.finished
        }
        fn stop_moving(&mut self) -> bool {
            self.stops += 1;
            true
        }
        fn face(&mut self, _goal: Goal) -> bool {
            self.facing_ticks += 1;
            self.facing_ticks >= 3
        }
        fn set_tolerance(&mut self, tolerance: Tolerance) {
            self.tolerance = tolerance;
        }
        fn arrive_facing(&mut self, yaw: f32) {
            self.arrival = Some(yaw);
        }
        fn path_to(&mut self, goal: Vec3, _run: bool) -> bool {
            self.walks.push(self.tolerance);
            self.path_requests += 1;
            if self.no_route {
                return false;
            }
            self.path = Some(goal);
            true
        }
        fn movement(&self) -> MoveStatus {
            self.status.unwrap_or(MoveStatus::Arrived)
        }
    }
    struct Base;
    impl Behavior for Base {}

    /// Its own place is one to shoot from as the schedule begins, later only while it sees him.
    #[test]
    fn an_npc_that_lost_its_enemy_does_not_stay_to_shoot_from_where_it_stands() {
        struct Shoot;
        impl Behavior for Shoot {
            fn select_schedule(&mut self, _: &mut AiNpc, _: &Context) -> String {
                "SCHED_LINE".into()
            }
        }
        for (before, sees, stays) in [
            ("", false, true),
            ("TASK_WAIT 1", false, false),
            ("TASK_WAIT 1", true, true),
        ] {
            let text = format!(
                "Tasks {before} TASK_GET_PATH_TO_ENEMY_LKP_LOS 0 TASK_WAIT_INDEFINITE 0 Interrupts"
            );
            let line = Schedule::parse("SCHED_LINE", &text).unwrap();
            let schedules = Schedules([("SCHED_LINE".to_owned(), line)].into());
            let mut npc = AiNpc::new(1);
            let mut motor = FakeMotor {
                line_of_fire: Some(Vec3::Y),
                ..Default::default()
            };
            for now in [0., 2.] {
                let ctx = Context {
                    now,
                    enemy: Some((7, Vec3::X * 500.)),
                    ..Default::default()
                };
                npc.maintain(&schedules, &mut Shoot, &ctx, &mut motor);
                if sees {
                    npc.conditions.set(COND_SEE_ENEMY);
                }
            }
            assert_eq!(motor.own_place, [stays], "{before} {sees}");
            assert_eq!(motor.path, Some(Vec3::Y));
        }
    }

    #[test]
    fn a_schedules_tolerance_is_its_paths_and_ends_with_it() {
        let mut npc = AiNpc::new(1);
        let mut motor = FakeMotor::default();
        let ctx = Context {
            enemy: Some((7, Vec3::X * 500.)),
            target: Some(Vec3::X * 90.),
            ..Default::default()
        };
        let mut schedules = Schedules(BTreeMap::new());
        for (name, tasks, tolerance) in [
            (
                "SCHED_NEAR",
                "TASK_SET_TOLERANCE_DISTANCE 24 TASK_GET_PATH_TO_TARGET 0",
                Tolerance::Path(Some(24.)),
            ),
            (
                "SCHED_CHASE",
                "TASK_SET_TOLERANCE_DISTANCE 24 TASK_GET_PATH_TO_ENEMY 0",
                Tolerance::Enemy(Some(24.)),
            ),
            (
                "SCHED_PLAIN",
                "TASK_GET_PATH_TO_TARGET 0",
                Tolerance::Path(None),
            ),
        ] {
            let text = format!("Tasks {tasks} TASK_WAIT_INDEFINITE 0 Interrupts");
            (schedules.0).insert(name.into(), Schedule::parse(name, &text).unwrap());
            npc.force_schedule(name);
            npc.maintain(&schedules, &mut Base, &ctx, &mut motor);
            assert_eq!(motor.walks.pop(), Some(tolerance), "{name}");
        }
    }

    #[test]
    fn unreachable_enemies_skip_path_requests_until_they_expire_or_move() {
        // TASK_GET_CHASE_PATH_TO_ENEMY 300 against an enemy no route reaches.
        let mut npc = AiNpc::new(1);
        npc.enemy = Some(7);
        let mut motor = FakeMotor {
            no_route: true,
            ..Default::default()
        };
        let arg = TaskArg::parse("300");
        let ctx = |now: f64, enemy: Vec3| Context {
            now,
            enemy: Some((7, enemy)),
            enemy_lkp: Some(enemy),
            ..Default::default()
        };
        let chase = |npc: &mut AiNpc, motor: &mut FakeMotor, c: &Context| {
            npc.start_task(&mut Base, "TASK_GET_CHASE_PATH_TO_ENEMY", &arg, c, motor)
        };
        let at = Vec3::new(500., 0., 200.);
        assert_eq!(
            chase(&mut npc, &mut motor, &ctx(1., at)),
            TaskStatus::Failed
        );
        assert_eq!(motor.path_requests, 1);
        // RememberUnreachable(GetEnemy()): ForceChooseNewEnemy, 3 s at that position.
        assert!(npc.force_choose_enemy);
        assert!(npc.unreachable_now(7, at, 3.9));
        // Within the 3 s and 120 units: fails without another path request.
        let near = at + Vec3::X * 100.;
        assert_eq!(
            chase(&mut npc, &mut motor, &ctx(2., near)),
            TaskStatus::Failed
        );
        assert_eq!(motor.path_requests, 1);
        // Moved more than 120 units: tested (and remembered) again.
        let moved = at + Vec3::X * 130.;
        assert_eq!(
            chase(&mut npc, &mut motor, &ctx(2.5, moved)),
            TaskStatus::Failed
        );
        assert_eq!(motor.path_requests, 2);
        // Expired: tested again; a route now completes and drops nothing else.
        motor.no_route = false;
        assert_eq!(
            chase(&mut npc, &mut motor, &ctx(6., moved)),
            TaskStatus::Complete
        );
        assert_eq!(motor.path_requests, 3);
        assert!(npc.unreachable.is_empty());
        // The enemy within 300 of its LKP: the enemy itself (GOALTYPE_ENEMY).
        assert_eq!(npc.enemy_goal, Some(moved));
        // Farther from its LKP: the LKP, without the enemy goal.
        npc.enemy_goal = None;
        let lkp_ctx = Context {
            enemy_lkp: Some(Vec3::ZERO),
            ..ctx(7., moved)
        };
        assert_eq!(chase(&mut npc, &mut motor, &lkp_ctx), TaskStatus::Complete);
        assert_eq!(motor.path, Some(Vec3::ZERO));
        assert_eq!(npc.enemy_goal, None);
    }

    #[test]
    fn chase_paths_follow_the_moving_enemy() {
        let mut npc = AiNpc::new(1);
        npc.enemy_goal = Some(Vec3::new(300., 0., 0.));
        let mut motor = FakeMotor {
            status: Some(MoveStatus::Moving),
            ..Default::default()
        };
        let ctx = |now: f64, enemy: Vec3| Context {
            now,
            enemy: Some((super::super::metropolice::PLAYER, enemy)),
            ..Default::default()
        };
        // Moved 50 of a 120-unit tolerance: keep the path.
        assert_eq!(
            npc.repath_to_enemy(&ctx(1., Vec3::new(300., 50., 0.)), &mut motor),
            None
        );
        // Moved 200: refind the path to the new position, then wait 0.1 s.
        let moved = Vec3::new(300., 200., 0.);
        assert_eq!(npc.repath_to_enemy(&ctx(1., moved), &mut motor), Some(true));
        assert_eq!(motor.path, Some(moved));
        let further = Vec3::new(300., 400., 0.);
        assert_eq!(npc.repath_to_enemy(&ctx(1.05, further), &mut motor), None);
        assert_eq!(
            npc.repath_to_enemy(&ctx(1.2, further), &mut motor),
            Some(true)
        );
        // Close by, the tolerance shrinks with the time to reach the enemy: 36 units
        // away (0.19 s at run speed) a 30-unit move already repaths.
        npc.enemy_goal = Some(Vec3::new(20., 0., 0.));
        assert_eq!(
            npc.repath_to_enemy(&ctx(2., Vec3::new(20., 30., 0.)), &mut motor),
            Some(true)
        );
    }
    #[test]
    fn default_table_parses_and_text_format_round_trips() {
        let s = Schedules::default();
        assert!(s.0.len() >= 80);
        let idle = &s.0["SCHED_IDLE_STAND"];
        assert_eq!(idle.tasks[0].0, "TASK_STOP_MOVING");
        assert_eq!(idle.tasks[2], ("TASK_WAIT".into(), TaskArg::Number(5.)));
        assert!(idle.interrupts.has(COND_NEW_ENEMY) && idle.interrupts.has(COND_PROVOKED));
        let parsed = Schedule::parse(
            "SCHED_TEST",
            "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_FAIL TASK_WAIT 0.5 Interrupts COND_SEE_ENEMY",
        )
        .unwrap();
        assert_eq!(parsed.tasks[0].1, TaskArg::Schedule("SCHED_FAIL".into()));
        assert!(parsed.interrupts.has(COND_SEE_ENEMY));
        assert!(Schedule::parse("X", "Interrupts COND_BOGUS").is_err());
    }

    #[test]
    fn repeated_idle_stand_keeps_the_running_idle() {
        // SCHED_IDLE_STAND repeats after TASK_WAIT 5; its TASK_SET_ACTIVITY ACT_IDLE is
        // SetIdealActivity of the running activity, which must not restart the sequence
        // (owner playtest 2026-10-30: the can cop's head jerked every 5 s).
        let schedules = Schedules::default();
        let mut npc = AiNpc::new(1);
        let mut motor = FakeMotor::default();
        let mut ctx = Context::default();
        let mut base = Base;
        for t in 0..160 {
            ctx.now = f64::from(t) * 0.1;
            npc.maintain(&schedules, &mut base, &ctx, &mut motor);
        }
        assert_eq!(npc.schedule.as_deref(), Some("SCHED_IDLE_STAND"));
        assert_eq!(motor.activities, ["ACT_IDLE"]);
        assert!(motor.reselects >= 3, "{}", motor.reselects);
    }
    #[test]
    fn idle_stand_waits_then_is_interrupted_by_a_new_enemy() {
        let schedules = Schedules::default();
        let mut npc = AiNpc::new(1);
        let mut motor = FakeMotor::default();
        let mut ctx = Context::default();
        let mut base = Base;
        // 15 ms thinks.
        for t in 0..10 {
            ctx.now = f64::from(t) * 0.015;
            npc.maintain(&schedules, &mut base, &ctx, &mut motor);
        }
        assert_eq!(npc.schedule.as_deref(), Some("SCHED_IDLE_STAND"));
        assert_eq!(motor.activity, "ACT_IDLE");
        assert_eq!(npc.task, 2, "waiting in TASK_WAIT 5");
        // COND_NEW_ENEMY interrupts and makes it angry; the base then picks SCHED_WAKE_ANGRY.
        npc.conditions.set(COND_NEW_ENEMY);
        npc.enemy = Some(7);
        npc.enemies
            .update(Some(7), Vec3::X * 100., 0., true, ctx.now);
        ctx.enemy = Some((7, Vec3::X * 100.));
        ctx.now += 0.015;
        npc.maintain(&schedules, &mut base, &ctx, &mut motor);
        assert_eq!(npc.schedule.as_deref(), Some("SCHED_WAKE_ANGRY"));
        assert!(npc.schedule_changes >= 2);
    }

    #[test]
    fn a_new_schedule_drops_the_old_move_before_its_first_task() {
        let schedules = Schedules::default();
        let mut npc = AiNpc::new(1);
        let mut motor = FakeMotor::default();
        let mut ctx = Context::default();
        let mut base = Base;
        npc.maintain(&schedules, &mut base, &ctx, &mut motor);
        let settled = motor.stops;
        assert!(settled >= 1, "the first schedule clears the goal too");
        // Running the same schedule stops nothing.
        for t in 1..5 {
            ctx.now = f64::from(t) * 0.015;
            npc.maintain(&schedules, &mut base, &ctx, &mut motor);
        }
        assert_eq!(motor.stops, settled);
        // SCHED_WAKE_ANGRY has no TASK_STOP_MOVING of its own: SetSchedule's ClearGoal stops it.
        npc.conditions.set(COND_NEW_ENEMY);
        npc.enemy = Some(7);
        npc.enemies
            .update(Some(7), Vec3::X * 100., 0., true, ctx.now);
        ctx.enemy = Some((7, Vec3::X * 100.));
        ctx.now += 0.015;
        npc.maintain(&schedules, &mut base, &ctx, &mut motor);
        assert_eq!(npc.schedule.as_deref(), Some("SCHED_WAKE_ANGRY"));
        assert!(motor.stops > settled);
    }

    #[test]
    fn task_failure_runs_the_fail_schedule() {
        let mut schedules = Schedules::default();
        schedules.0.insert(
            "SCHED_TEST_CHASE".into(),
            Schedule::parse("SCHED_TEST_CHASE", "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_ALERT_STAND TASK_GET_PATH_TO_TARGET 0 Interrupts").unwrap(),
        );
        struct Chase;
        impl Behavior for Chase {
            fn select_schedule(&mut self, _: &mut AiNpc, _: &Context) -> String {
                "SCHED_TEST_CHASE".into()
            }
        }
        let mut npc = AiNpc::new(1);
        let mut motor = FakeMotor::default();
        // No target: TASK_GET_PATH_TO_TARGET fails, the fail schedule takes over.
        npc.maintain(&schedules, &mut Chase, &Context::default(), &mut motor);
        assert_eq!(npc.schedule.as_deref(), Some("SCHED_ALERT_STAND"));
        let ctx = Context {
            target: Some(Vec3::Y * 64.),
            ..Default::default()
        };
        let mut npc = AiNpc::new(1);
        npc.maintain(&schedules, &mut Chase, &ctx, &mut motor);
        assert_eq!(motor.path, Some(Vec3::Y * 64.));
    }
    /// A cop whose chase and then whose line of fire fail uses up a think's steps with the last
    /// failure; the next think acts on it.
    #[test]
    fn a_failure_on_a_thinks_last_step_is_not_forgotten() {
        let mut schedules = Schedules::default();
        let text = "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_ALERT_STAND TASK_WAIT 0 \
                    TASK_WAIT 0 TASK_WAIT 0 TASK_WAIT 0 TASK_WAIT 0 TASK_WAIT 0 \
                    TASK_GET_PATH_TO_TARGET 0 Interrupts";
        let schedule = Schedule::parse("SCHED_TEST_LONG", text).unwrap();
        assert_eq!(schedule.tasks.len(), MAX_TASKS_PER_THINK);
        schedules.0.insert("SCHED_TEST_LONG".into(), schedule);
        struct Long;
        impl Behavior for Long {
            fn select_schedule(&mut self, _: &mut AiNpc, _: &Context) -> String {
                "SCHED_TEST_LONG".into()
            }
        }
        let mut npc = AiNpc::new(1);
        let mut motor = FakeMotor::default();
        npc.maintain(&schedules, &mut Long, &Context::default(), &mut motor);
        assert!(npc.last_failed_task.is_some());
        npc.conditions = npc.unfinished_business();
        npc.maintain(&schedules, &mut Long, &Context::default(), &mut motor);
        assert_eq!(npc.schedule.as_deref(), Some("SCHED_ALERT_STAND"));
    }
}
