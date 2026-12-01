//! Read-only views of a session: the HUD rows, `objectives status` and the run report.
use super::condition::{Progress, Tracker, targetnames};
use super::plan::{Condition, Group};
use super::runner::{FinishReason, Member, Outcome, Phase, Session, Slot};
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
    /// One-based current step, or the furthest step reached after finishing.
    pub step: usize,
    pub steps: usize,
}

/// The task details used by the objectives card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaskRow<'a> {
    pub index: usize,
    pub step: usize,
    pub label: &'a str,
    pub optional: bool,
    /// Completed through one of several `one_of` cases, listed beneath it.
    pub one_of: bool,
    pub progress: Progress,
    /// Objective time left before the task's (or its group's) deadline.
    pub remaining: Option<Duration>,
    pub outcome: Option<Outcome>,
}

/// One way to complete a `one_of` task, shown beneath it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaseRow<'a> {
    pub label: &'a str,
    pub progress: Progress,
}

/// Heading for a group of tasks on the current step.
pub struct StepRow<'a> {
    pub label: &'a str,
    pub completed: usize,
    pub total: usize,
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

fn group_label(group: &Group) -> &str {
    group
        .label
        .as_deref()
        .filter(|label| !label.trim().is_empty())
        .unwrap_or(&group.group)
}

impl Session {
    /// A task by its index in plan order (as [`TaskRow::index`] and `Outputs::completed`).
    pub fn task(&self, index: usize) -> &super::plan::Task {
        &self.tasks[index].spec
    }
    pub fn header(&self, now: Instant) -> Header {
        let phase = self.phase();
        let step = if phase == Phase::Finished {
            self.nodes
                .iter()
                .rposition(|node| self.member_slot(node.member) != Slot::Locked)
        } else {
            self.nodes
                .iter()
                .position(|node| matches!(self.member_slot(node.member), Slot::Active { .. }))
        };
        let (closed, completed) = self.tasks.iter().fold((0, 0), |(closed, completed), task| {
            (
                closed + usize::from(task.slot.closed()),
                completed + usize::from(task.slot.outcome() == Some(Outcome::Completed)),
            )
        });
        Header {
            phase,
            closed,
            completed,
            total: self.tasks.len(),
            session: self.session_elapsed(now),
            deadline: self.plan.session_deadline_s.map(Duration::from_secs_f64),
            outcome: self.outcome(),
            step: step.map_or(0, |index| index + 1),
            steps: self.nodes.len(),
        }
    }
    fn outcome(&self) -> Option<Outcome> {
        match self.finished? {
            FinishReason::Stopped => self.stopped_by.map(|(_, outcome)| outcome),
            FinishReason::SessionTimeout => Some(Outcome::TimedOut),
            FinishReason::Completed
                if self.tasks.iter().all(|task| {
                    task.optional || task.slot.outcome() == Some(Outcome::Completed)
                }) && self.groups.iter().all(|group| {
                    group.optional || group.slot.outcome() == Some(Outcome::Completed)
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
        Some(TaskTime {
            open,
            limit: task.limit,
        })
    }
    /// The tasks active now, in plan order.
    pub fn active_tasks(&self, now: Instant) -> impl Iterator<Item = TaskRow<'_>> + '_ {
        let active = self.active.elapsed(now);
        self.tasks
            .iter()
            .enumerate()
            .filter_map(move |(index, task)| {
                if !matches!(task.slot, Slot::Active { .. }) {
                    return None;
                }
                Some(self.task_row(index, active))
            })
    }
    pub fn step_row(&self, step: usize) -> Option<StepRow<'_>> {
        let index = step.checked_sub(1)?;
        let Member::Group(group) = self.nodes.get(index)?.member else {
            return None;
        };
        let mut row = StepRow {
            label: group_label(&self.groups[group].spec),
            completed: 0,
            total: 0,
        };
        for task in self.nodes[index].tasks.clone() {
            let state = &self.tasks[task];
            if !state.spec.complete_if_met_on_unlock || state.condition.is_some() {
                row.total += 1;
                row.completed += usize::from(state.slot.outcome() == Some(Outcome::Completed));
            }
        }
        Some(row)
    }
    pub fn step_tasks(
        &self,
        step: usize,
        now: Instant,
        optional: bool,
    ) -> impl Iterator<Item = TaskRow<'_>> + '_ {
        let active = self.active.elapsed(now);
        let members = step
            .checked_sub(1)
            .and_then(|i| self.nodes.get(i))
            .map_or(0..0, |node| node.tasks.clone());
        members
            .filter(move |&index| {
                self.tasks[index].condition.is_some() && self.tasks[index].optional == optional
            })
            .map(move |index| self.task_row(index, active))
    }
    pub fn task_row(&self, index: usize, active: Duration) -> TaskRow<'_> {
        let spec = self.task(index);
        let task = &self.tasks[index];
        TaskRow {
            index,
            step: task.node + 1,
            label: &spec.label,
            optional: task.optional,
            one_of: matches!(spec.condition, Condition::OneOf(_)),
            progress: if task.progress == Progress::None {
                task.condition
                    .as_ref()
                    .map_or(Progress::None, super::condition::Tracker::cleared)
            } else {
                task.progress
            },
            remaining: matches!(task.slot, Slot::Active { .. })
                .then(|| self.task_time(index, active).and_then(TaskTime::left))
                .flatten(),
            outcome: task.slot.outcome(),
        }
    }
    /// A `one_of` task's cases to show: every case while it is open, only the case that
    /// completed it afterwards (none for other outcomes or other conditions).
    pub fn case_rows(&self, index: usize) -> impl Iterator<Item = CaseRow<'_>> + '_ {
        let state = &self.tasks[index];
        let cases = match &self.task(index).condition {
            Condition::OneOf(cases) => cases.as_slice(),
            _ => &[],
        };
        let progress = state
            .condition
            .as_ref()
            .map_or(&[][..], Tracker::case_progress);
        let shown = move |case: usize| match state.slot.outcome() {
            None => true,
            Some(Outcome::Completed) => state.case == Some(case),
            Some(_) => false,
        };
        cases
            .iter()
            .enumerate()
            .filter(move |&(case, _)| shown(case))
            .map(move |(case, spec)| CaseRow {
                label: &spec.label,
                progress: progress.get(case).copied().unwrap_or_default(),
            })
    }
    /// The id of the `one_of` case that completed task `index`.
    pub fn case_id(&self, index: usize) -> Option<&str> {
        self.case_spec_id(index, self.tasks[index].case?)
    }
    fn case_spec_id(&self, index: usize, case: usize) -> Option<&str> {
        match &self.task(index).condition {
            Condition::OneOf(cases) => cases.get(case).map(|c| c.id.as_str()),
            _ => None,
        }
    }
    pub fn stop_cause(&self) -> Option<(&str, Progress)> {
        match self.stopped_by?.0 {
            Subject::Task(index) => Some((&self.task(index).label, self.tasks[index].progress)),
            Subject::Group(index) => Some((group_label(&self.groups[index].spec), Progress::None)),
            Subject::Session => None,
        }
    }
    /// Final rows use required tasks that were started and closed, in plan order.
    pub fn final_tasks(&self) -> impl Iterator<Item = (usize, Outcome)> + '_ {
        self.tasks.iter().enumerate().filter_map(|(index, state)| {
            if state.optional || state.condition.is_none() {
                return None;
            }
            state.slot.outcome().map(|outcome| (index, outcome))
        })
    }
    /// Every `entity_moved` targetname in the plan, for the adapter's per-map lookup.
    pub fn targetnames(&self) -> Vec<&str> {
        let mut names = Vec::new();
        for task in self.tasks.iter().map(|state| &state.spec) {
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
            Subject::Group(n) => Some(self.groups[n].spec.group.clone()),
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
                let mut row = json!({
                    "id": self.task_id(index),
                    "group": task.parent.map(|p| &self.groups[p].spec.group),
                    "optional": task.optional,
                    "state": state(task.slot),
                    "open_s": open_seconds(task.slot, active),
                });
                if let Some(case) = self.case_id(index) {
                    row["case"] = case.into();
                }
                row
            })
            .collect();
        let groups: Vec<Value> = self
            .groups
            .iter()
            .map(|group| {
                let mut row = json!({"id": group.spec.group, "state": state(group.slot),
                    "open_s": open_seconds(group.slot, active)});
                if let Some(parent) = group.parent {
                    row["group"] = self.groups[parent].spec.group.as_str().into();
                }
                row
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
            "timeline": self.timeline.report(|s| self.subject(s), |s, case| match s {
                Subject::Task(t) => self.case_spec_id(t, case).map(str::to_owned),
                _ => None,
            }),
        })
    }
}
