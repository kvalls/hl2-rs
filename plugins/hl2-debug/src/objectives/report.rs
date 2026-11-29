//! Read-only views of a session: the HUD rows, `objectives status` and the run report.
use super::condition::{Progress, targetnames};
use super::plan::Node;
use super::runner::{FinishReason, Outcome, Phase, Session, Slot};
use super::timeline::Subject;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// The HUD header's facts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Header {
    pub phase: Phase,
    pub closed: usize,
    /// Tasks completed: skipped, dropped, failed and timed-out ones are closed but not done.
    pub completed: usize,
    pub total: usize,
    /// The capture budget's wall time.
    pub session: Duration,
    pub deadline: Option<Duration>,
    pub outcome: Option<Outcome>,
}

/// A task that can be completed now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActiveTask<'a> {
    pub index: usize,
    pub label: &'a str,
    pub optional: bool,
    pub progress: Progress,
    /// Objective time left before the task's (or its group's) deadline.
    pub remaining: Option<Duration>,
}

#[derive(Clone, Copy)]
pub(super) struct TaskTime {
    pub open: Duration,
    pub limit: Option<Duration>,
}

impl TaskTime {
    pub fn left(self) -> Option<Duration> {
        self.limit.map(|limit| limit.saturating_sub(self.open))
    }
}

fn state(slot: Slot) -> Value {
    match slot {
        Slot::Locked => json!("locked"),
        Slot::Active { .. } => json!("active"),
        Slot::Closed { outcome, .. } => json!(outcome),
    }
}

fn open_time(slot: Slot, active: Duration) -> Option<Duration> {
    match slot {
        Slot::Locked => None,
        Slot::Active { unlocked } => Some(active.saturating_sub(unlocked)),
        Slot::Closed { open_for, .. } => Some(open_for),
    }
}

fn open_seconds(slot: Slot, active: Duration) -> Option<f64> {
    open_time(slot, active).map(|open| open.as_secs_f64())
}

impl Session {
    /// A task by its index in plan order (as [`ActiveTask::index`] and `Outputs::completed`).
    pub fn task(&self, index: usize) -> &super::plan::Task {
        let state = &self.tasks[index];
        &self.plan.steps[state.node].tasks()[state.member]
    }
    pub fn header(&self, now: Instant) -> Header {
        Header {
            phase: self.phase(),
            closed: self.tasks.iter().filter(|t| t.slot.closed()).count(),
            completed: self
                .tasks
                .iter()
                .filter(|t| t.slot.outcome() == Some(Outcome::Completed))
                .count(),
            total: self.tasks.len(),
            session: self.session_elapsed(now),
            deadline: self.plan.session_deadline_s.map(Duration::from_secs_f64),
            outcome: self.outcome(),
        }
    }
    fn outcome(&self) -> Option<Outcome> {
        match self.finished? {
            FinishReason::Stopped => self.stopped_by.map(|(_, outcome)| outcome),
            FinishReason::SessionTimeout => Some(Outcome::TimedOut),
            FinishReason::Completed
                if self.tasks.iter().enumerate().all(|(index, state)| {
                    self.task(index).optional || state.slot.outcome() == Some(Outcome::Completed)
                }) && self
                    .plan
                    .steps
                    .iter()
                    .zip(&self.nodes)
                    .all(|(node, state)| {
                        !matches!(node, Node::Group(_))
                            || state.slot.outcome() == Some(Outcome::Completed)
                    }) =>
            {
                Some(Outcome::Completed)
            }
            _ => Some(Outcome::Incomplete),
        }
    }
    pub(super) fn task_time(&self, index: usize, active: Duration) -> Option<TaskTime> {
        let task = &self.tasks[index];
        let open = open_time(task.slot, active)?;
        let node = &self.plan.steps[task.node];
        // All members unlock on the same objective tick as their group.
        let group = match node {
            Node::Group(group) => group.deadline_s,
            Node::Task(_) => None,
        };
        let own = node.tasks()[task.member].deadline_s;
        let limit = own
            .into_iter()
            .chain(group)
            .filter_map(|seconds| Duration::try_from_secs_f64(seconds).ok())
            .min();
        Some(TaskTime { open, limit })
    }
    /// The tasks active now, in plan order.
    pub fn active_tasks(&self, now: Instant) -> impl Iterator<Item = ActiveTask<'_>> + '_ {
        let active = self.active.elapsed(now);
        self.tasks
            .iter()
            .enumerate()
            .filter_map(move |(index, task)| {
                if !matches!(task.slot, Slot::Active { .. }) {
                    return None;
                }
                let spec = self.task(index);
                Some(ActiveTask {
                    index,
                    label: &spec.label,
                    optional: spec.optional,
                    progress: task.progress,
                    remaining: self.task_time(index, active).and_then(TaskTime::left),
                })
            })
    }
    /// Final rows use required tasks that actually closed, in plan order.
    pub fn final_tasks(&self) -> impl Iterator<Item = (usize, Outcome)> + '_ {
        self.tasks.iter().enumerate().filter_map(|(index, state)| {
            if self.task(index).optional {
                return None;
            }
            state.slot.outcome().map(|outcome| (index, outcome))
        })
    }
    /// Every `entity_moved` targetname in the plan, for the adapter's per-map lookup.
    pub fn targetnames(&self) -> Vec<&str> {
        let mut names = Vec::new();
        for task in self.plan.steps.iter().flat_map(Node::tasks) {
            targetnames(&task.condition, &mut names);
            if let Some(fail) = &task.fail_if {
                targetnames(fail, &mut names);
            }
        }
        names.sort_unstable();
        names.dedup();
        names
    }
    fn subject(&self, subject: Subject) -> Option<String> {
        match subject {
            Subject::Session => None,
            Subject::Task(t) => Some(self.task_id(t).to_owned()),
            Subject::Group(n) => Some(self.plan.steps[n].id().to_owned()),
        }
    }
    /// `render.simulation.debug_objectives` in the run report.
    pub fn report(&self, now: Instant) -> Value {
        let active = self.active_elapsed(now);
        let tasks: Vec<Value> = self
            .tasks
            .iter()
            .enumerate()
            .map(|(index, task)| {
                let node = &self.plan.steps[task.node];
                json!({
                    "id": self.task_id(index),
                    "group": matches!(node, Node::Group(_)).then(|| node.id()),
                    "optional": node.tasks()[task.member].optional,
                    "state": state(task.slot),
                    "open_s": open_seconds(task.slot, active),
                })
            })
            .collect();
        let groups: Vec<Value> = self
            .plan
            .steps
            .iter()
            .zip(&self.nodes)
            .filter(|(node, _)| matches!(node, Node::Group(_)))
            .map(|(node, state_)| {
                json!({"id": node.id(), "state": state(state_.slot), "open_s": open_seconds(state_.slot, active)})
            })
            .collect();
        json!({
            "title": self.plan.title,
            "phase": self.phase(),
            "finish_reason": self.finish_reason(),
            "start_mode": self.plan.start_mode,
            "on_finish": self.plan.on_finish,
            "session_s": self.session_elapsed(now).as_secs_f64(),
            "active_s": active.as_secs_f64(),
            "tasks": tasks,
            "groups": groups,
            "timeline": self.timeline.report(|s| self.subject(s)),
        })
    }
}
