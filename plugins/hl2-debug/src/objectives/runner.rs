//! The session lifecycle: `idle -> armed -> running <-> paused -> finished`, both clocks, the
//! capture budgets and the commands that steer a session.
use super::clock::{ActiveClock, SessionClock};
use super::condition::{Baseline, Progress, Tracker};
use super::plan::{Group, Node, OnFinish, Plan, StartMode, Task};
use super::timeline::{Entry, Event, Subject, Timeline};
use super::world::{Profiling, Stamp, WorldSnapshot};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Completed,
    TimedOut,
    Failed,
    Skipped,
    /// Still open when its group closed.
    Dropped,
    /// A group that closed without meeting its completion rule.
    Incomplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishReason {
    Completed,
    SessionTimeout,
    /// The trace reached the plan's budget, or the host's size limit finished it.
    DiskLimit,
    Manual,
    /// A task or group closed under the `stop` policy.
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Idle,
    Armed,
    Running,
    Paused,
    Finished,
}

/// Where a task or node is: `unlocked` and `open_for` are objective time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Slot {
    Locked,
    Active {
        unlocked: Duration,
    },
    Closed {
        outcome: Outcome,
        open_for: Duration,
    },
}
impl Slot {
    pub(super) fn closed(self) -> bool {
        matches!(self, Slot::Closed { .. })
    }
    pub(super) fn outcome(self) -> Option<Outcome> {
        match self {
            Slot::Closed { outcome, .. } => Some(outcome),
            _ => None,
        }
    }
}

pub(super) struct TaskState {
    pub spec: Task,
    pub entered_map: String,
    pub node: usize,
    pub parent: Option<usize>,
    pub optional: bool,
    pub slot: Slot,
    pub limit: Option<Duration>,
    pub baseline: Baseline,
    pub condition: Option<Tracker>,
    pub fail: Option<Tracker>,
    pub progress: Progress,
    /// The `one_of` case that completed the task.
    pub case: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Member {
    Task(usize),
    Group(usize),
}

pub(super) struct PendingMap {
    pub member: Member,
    pub map: String,
    pub loaded: bool,
}

pub(super) struct GroupState {
    pub spec: Group,
    pub entered_map: String,
    pub members: Vec<Member>,
    pub parent: Option<usize>,
    pub optional: bool,
    pub slot: Slot,
}

pub(super) struct NodeState {
    pub tasks: std::ops::Range<usize>,
    pub member: Member,
}

#[derive(Default)]
struct Members {
    steps: Vec<NodeState>,
    groups: Vec<GroupState>,
    tasks: Vec<TaskState>,
}

impl Members {
    fn add(&mut self, member: Node, node: usize, parent: Option<usize>) -> Member {
        let optional = member.optional() || parent.is_some_and(|p| self.groups[p].optional);
        match member {
            Node::Group(mut spec) => {
                let index = self.groups.len();
                let children = std::mem::take(&mut spec.tasks);
                self.groups.push(GroupState {
                    entered_map: String::new(),
                    spec,
                    members: Vec::new(),
                    parent,
                    optional,
                    slot: Slot::Locked,
                });
                let mut members = Vec::with_capacity(children.len());
                for (step, child) in children.into_iter().enumerate() {
                    let first = self.tasks.len();
                    let member = self.add(
                        child,
                        if parent.is_none() { step } else { node },
                        Some(index),
                    );
                    if parent.is_none() {
                        self.steps.push(NodeState {
                            member,
                            tasks: first..self.tasks.len(),
                        });
                    }
                    members.push(member);
                }
                self.groups[index].members = members;
                Member::Group(index)
            }
            Node::Task(spec) => {
                let index = self.tasks.len();
                self.tasks.push(TaskState {
                    entered_map: String::new(),
                    spec,
                    node,
                    parent,
                    optional,
                    slot: Slot::Locked,
                    limit: None,
                    baseline: Baseline::default(),
                    condition: None,
                    fail: None,
                    progress: Progress::None,
                    case: None,
                });
                Member::Task(index)
            }
        }
    }
}

/// What the host should do after a runner call; drained by the adapter.
#[derive(Debug, Default, PartialEq)]
pub struct Outputs {
    /// Console lines from `on_start` and `on_complete`.
    pub commands: Vec<String>,
    /// Next map to load before unlocking a sequential child node (`"map"` on a node).
    pub load_map: Option<String>,
    /// Tasks completed since the last drain (the HUD flashes them).
    pub completed: Vec<usize>,
    /// Tasks that failed or timed out since the last drain.
    pub unsuccessful: Vec<(usize, Outcome)>,
    pub log: Vec<String>,
    pub finish: Option<OnFinish>,
}

pub struct Session {
    pub(super) plan: Plan,
    pub(super) root: Member,
    pub(super) nodes: Vec<NodeState>,
    pub(super) groups: Vec<GroupState>,
    pub(super) tasks: Vec<TaskState>,
    pub(super) clock: Option<SessionClock>,
    pub(super) active: ActiveClock,
    pub(super) user_paused: bool,
    pub(super) start_requested: bool,
    pub(super) pending_map: Option<PendingMap>,
    pub(super) finished: Option<FinishReason>,
    pub(super) stopped_by: Option<(Subject, Outcome)>,
    pub(super) trace_seen_recording: bool,
    pub(super) profiling: Profiling,
    pub(super) timeline: Timeline,
    pub(super) outputs: Outputs,
}

impl Session {
    fn new(plan: Plan) -> Self {
        let mut members = Members::default();
        let root = members.add(plan.root.clone(), 0, None);
        if matches!(root, Member::Task(_)) {
            members.steps.push(NodeState {
                member: root,
                tasks: 0..1,
            });
        }
        Self {
            plan,
            root,
            nodes: members.steps,
            tasks: members.tasks,
            groups: members.groups,
            clock: None,
            active: ActiveClock::default(),
            user_paused: false,
            start_requested: false,
            pending_map: None,
            finished: None,
            stopped_by: None,
            trace_seen_recording: false,
            profiling: Profiling::default(),
            timeline: Timeline::default(),
            outputs: Outputs::default(),
        }
    }
    pub fn plan(&self) -> &Plan {
        &self.plan
    }
    pub fn phase(&self) -> Phase {
        match (self.clock, self.finished) {
            (_, Some(_)) => Phase::Finished,
            (None, None) => Phase::Armed,
            _ if self.active.running() => Phase::Running,
            _ => Phase::Paused,
        }
    }
    pub fn finish_reason(&self) -> Option<FinishReason> {
        self.finished
    }
    /// Wall time since the start (the capture budget).
    pub fn session_elapsed(&self, now: std::time::Instant) -> Duration {
        self.clock.map_or(Duration::ZERO, |c| c.elapsed(now))
    }
    pub fn active_elapsed(&self, now: std::time::Instant) -> Duration {
        self.active.elapsed(now)
    }
    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }
    pub(super) fn stamp(&mut self, event: Event, subject: Subject, stamp: Stamp) {
        self.stamp_case(event, subject, stamp, None);
    }
    /// A transition with the `one_of` case that completed the task.
    pub(super) fn stamp_case(
        &mut self,
        event: Event,
        subject: Subject,
        stamp: Stamp,
        case: Option<usize>,
    ) {
        self.timeline.push(Entry {
            event,
            subject,
            case,
            unix_seconds: stamp.unix_seconds,
            frame: stamp.frame,
            stage_sample: self.profiling.stage_sample,
            session_s: self.session_elapsed(stamp.now).as_secs_f64(),
            active_s: self.active.elapsed(stamp.now).as_secs_f64(),
        });
    }
    fn ready_to_start(&self, world: &WorldSnapshot<'_>) -> bool {
        self.start_requested
            || match self.plan.start_mode {
                StartMode::OnGameplay => world.live,
                StartMode::AfterProfileWarmup => {
                    world.live
                        && (!self.profiling.stages_present || self.profiling.stages_recording)
                }
                StartMode::Manual => false,
            }
    }
    fn begin(&mut self, stamp: Stamp, world: &WorldSnapshot<'_>) {
        self.clock = Some(SessionClock::start(stamp.now));
        if world.live && !self.user_paused {
            self.active.resume(stamp.now);
        }
        self.stamp(Event::Start, Subject::Session, stamp);
        self.outputs
            .log
            .push(format!("objectives: started \"{}\"", self.plan.title()));
    }
    /// Folds or starts objective time; pause and resume are stamped.
    pub(super) fn set_running(&mut self, running: bool, stamp: Stamp) {
        if running == self.active.running() {
            return;
        }
        if running {
            self.active.resume(stamp.now);
            self.stamp(Event::Resume, Subject::Session, stamp);
        } else {
            self.active.pause(stamp.now);
            self.stamp(Event::Pause, Subject::Session, stamp);
        }
    }
    fn budget_exceeded(&mut self, stamp: Stamp) -> Option<FinishReason> {
        let elapsed = self.session_elapsed(stamp.now).as_secs_f64();
        if self
            .plan
            .session_deadline_s
            .is_some_and(|limit| elapsed >= limit)
        {
            return Some(FinishReason::SessionTimeout);
        }
        let trace = self.profiling.trace?;
        self.trace_seen_recording |= trace.recording;
        let over = |mb: f64| trace.bytes.is_some_and(|b| b as f64 >= mb * 1024. * 1024.);
        (self.plan.trace_budget_mb.is_some_and(over) || trace.finished && self.trace_seen_recording)
            .then_some(FinishReason::DiskLimit)
    }
    pub(super) fn finish(&mut self, reason: FinishReason, stamp: Stamp) {
        if self.finished.is_some() {
            return;
        }
        self.stamp(Event::Finish, Subject::Session, stamp);
        self.finished = Some(reason);
        if let Some(clock) = self.clock.as_mut() {
            clock.finish(stamp.now);
        }
        self.active.pause(stamp.now);
        self.outputs.finish = Some(self.plan.on_finish);
        let completed = self
            .tasks
            .iter()
            .filter(|t| t.slot.outcome() == Some(Outcome::Completed))
            .count();
        self.outputs.log.push(format!(
            "objectives: finished \"{}\" ({}): {completed}/{} tasks completed, {:.1} s session, {:.1} s active",
            self.plan.title(),
            serde_json::to_value(reason).unwrap_or_default().as_str().unwrap_or("?"),
            self.tasks.len(),
            self.session_elapsed(stamp.now).as_secs_f64(),
            self.active.elapsed(stamp.now).as_secs_f64(),
        ));
    }
    fn update(&mut self, stamp: Stamp, world: Option<&WorldSnapshot<'_>>) {
        if self.finished.is_some() {
            return;
        }
        let Some(world) = world else {
            // Loading or no gameplay: objective time stops.
            if self.clock.is_some() {
                self.set_running(false, stamp);
            }
            return;
        };
        if self.clock.is_none() {
            if !self.ready_to_start(world) {
                return;
            }
            self.begin(stamp, world);
        }
        if self.pending_map.as_ref().is_some_and(|p| !p.loaded) {
            self.set_running(false, stamp);
            return;
        }
        self.set_running(world.live && !self.user_paused, stamp);
        if let Some(reason) = self.budget_exceeded(stamp) {
            return self.finish(reason, stamp);
        }
        let stop = self.close_groups(stamp)
            || (self.active.running() && (self.evaluate(stamp, world) || self.close_groups(stamp)));
        if stop {
            return self.finish(FinishReason::Stopped, stamp);
        }
        self.unlock_ready(stamp, world);
        if self.member_slot(self.root).closed() {
            self.finish(FinishReason::Completed, stamp);
        }
    }
}

/// The plugin's objectives state: no session while idle.
#[derive(Default)]
pub struct Runner {
    session: Option<Session>,
}

impl Runner {
    pub fn is_idle(&self) -> bool {
        self.session.is_none()
    }
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }
    pub fn phase(&self) -> Phase {
        self.session.as_ref().map_or(Phase::Idle, Session::phase)
    }
    pub fn outputs(&mut self) -> Option<&mut Outputs> {
        self.session.as_mut().map(|s| &mut s.outputs)
    }
    /// Replaces any session with an armed one for `plan`.
    pub fn load(&mut self, plan: Plan) -> String {
        let session = Session::new(plan);
        let plan = &session.plan;
        let line = format!(
            "objectives: loaded \"{}\" ({} steps, {} tasks, start {})",
            plan.title(),
            session.nodes.len(),
            session.tasks.len(),
            serde_json::to_value(plan.start_mode)
                .unwrap_or_default()
                .as_str()
                .unwrap_or("?"),
        );
        self.session = Some(session);
        line
    }
    pub fn clear(&mut self) {
        self.session = None;
    }
    /// Starts an armed session on the next frame with gameplay, or restarts a finished one.
    pub fn start(&mut self) -> Result<(), String> {
        let session = self.session.as_mut().ok_or(NO_PLAN)?;
        if session.finished.is_some() {
            *session = Session::new(session.plan.clone());
        } else if session.clock.is_some() {
            return Err("objectives: the session is already running".into());
        }
        session.start_requested = true;
        Ok(())
    }
    /// The user pause; objective time stops on the next frame.
    pub fn set_paused(&mut self, paused: bool) -> Result<(), String> {
        let session = self.live_session()?;
        session.user_paused = paused;
        Ok(())
    }
    /// Skips every active task, or the task or group `target`; returns how many tasks.
    pub fn skip(&mut self, target: Option<&str>, stamp: Stamp) -> Result<usize, String> {
        self.live_session()?.skip(target, stamp)
    }
    pub fn stop(&mut self, stamp: Stamp) -> Result<(), String> {
        let session = self.session.as_mut().ok_or(NO_PLAN)?;
        if session.finished.is_some() {
            return Err("objectives: the session has already finished".into());
        }
        session.pending_map = None;
        session.finish(FinishReason::Manual, stamp);
        Ok(())
    }
    /// Marks a mid-plan map transition as loaded when it matches the pending node's map.
    pub fn map_loaded(&mut self, map: &str) -> bool {
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        let Some(pending) = session.pending_map.as_mut() else {
            return false;
        };
        if !pending.map.eq_ignore_ascii_case(map) {
            return false;
        }
        pending.loaded = true;
        true
    }
    /// Stops the active session when a mid-plan map transition fails to load.
    pub fn map_load_failed(&mut self, map: &str, stamp: Stamp) -> bool {
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        if !session
            .pending_map
            .as_ref()
            .is_some_and(|p| p.map.eq_ignore_ascii_case(map))
        {
            return false;
        }
        session.pending_map = None;
        session.outputs.log.push(format!(
            "objectives: {map} did not load; stopping \"{}\"",
            session.plan.title()
        ));
        session.finish(FinishReason::Stopped, stamp);
        true
    }
    /// One frame. `world` is `None` while no gameplay map is installed or one is loading.
    pub fn update(
        &mut self,
        stamp: Stamp,
        world: Option<&WorldSnapshot<'_>>,
        profiling: &Profiling,
    ) {
        if let Some(session) = self.session.as_mut() {
            session.profiling = *profiling;
            session.update(stamp, world);
        }
    }
    pub(super) fn live_session(&mut self) -> Result<&mut Session, String> {
        match self.session.as_mut() {
            None => Err(NO_PLAN.into()),
            Some(s) if s.clock.is_none() => Err("objectives: the session has not started".into()),
            Some(s) if s.finished.is_some() => Err("objectives: the session has finished".into()),
            Some(s) => Ok(s),
        }
    }
}
const NO_PLAN: &str = "objectives: no plan loaded (objectives load <path>)";
