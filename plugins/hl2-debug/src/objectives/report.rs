//! Read-only views of a session: the HUD rows, `debug_obj status` and the run report.
use super::condition::{Progress, targetnames};
use super::plan::Node;
use super::runner::{Outcome, Phase, Session, Slot};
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

fn left(deadline: Option<f64>, unlocked: Duration, active: Duration) -> Option<Duration> {
    deadline.map(|d| Duration::from_secs_f64(d).saturating_sub(active.saturating_sub(unlocked)))
}

fn state(slot: Slot) -> Value {
    match slot {
        Slot::Locked => json!("locked"),
        Slot::Active { .. } => json!("active"),
        Slot::Closed { outcome, .. } => json!(outcome),
    }
}

fn open_seconds(slot: Slot, active: Duration) -> Option<f64> {
    match slot {
        Slot::Locked => None,
        Slot::Active { unlocked } => Some(active.saturating_sub(unlocked).as_secs_f64()),
        Slot::Closed { open_for, .. } => Some(open_for.as_secs_f64()),
    }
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
        }
    }
    /// The tasks active now, in plan order.
    pub fn active_tasks(&self, now: Instant) -> impl Iterator<Item = ActiveTask<'_>> + '_ {
        let active = self.active.elapsed(now);
        self.tasks
            .iter()
            .enumerate()
            .filter_map(move |(index, task)| {
                let Slot::Active { unlocked } = task.slot else {
                    return None;
                };
                let node = &self.plan.steps[task.node];
                let spec = &node.tasks()[task.member];
                let group = match (node, self.nodes[task.node].slot) {
                    (Node::Group(g), Slot::Active { unlocked }) => {
                        left(g.deadline_s, unlocked, active)
                    }
                    _ => None,
                };
                let own = left(spec.deadline_s, unlocked, active);
                Some(ActiveTask {
                    index,
                    label: &spec.label,
                    optional: spec.optional,
                    progress: task.progress,
                    remaining: own.into_iter().chain(group).min(),
                })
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
    /// One line for `debug_obj status`.
    pub fn status(&self, now: Instant) -> Value {
        let header = self.header(now);
        json!({
            "title": self.plan.title,
            "phase": header.phase,
            "finish_reason": self.finish_reason(),
            "closed": header.closed,
            "completed": header.completed,
            "total": header.total,
            "session_s": header.session.as_secs_f64(),
            "active_s": self.active_elapsed(now).as_secs_f64(),
            "active": self.active_tasks(now).map(|t| json!({
                "id": self.task_id(t.index),
                "progress": t.progress,
                "remaining_s": t.remaining.map(|r| r.as_secs_f64()),
            })).collect::<Vec<_>>(),
        })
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
