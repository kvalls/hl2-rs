//! `objectives status`: the session in plain console lines, a header and then every step,
//! group and group member with its state (and, while active, its progress).
use super::hud_text;
use super::plan::{Node, Task};
use super::runner::{FinishReason, Outcome, Phase, Session, Slot};
use std::fmt::Write;
use std::time::Instant;

fn phase(phase: Phase) -> &'static str {
    match phase {
        Phase::Idle => "idle",
        Phase::Armed => "waiting for gameplay",
        Phase::Running => "running",
        Phase::Paused => "paused",
        Phase::Finished => "finished",
    }
}

fn finish(reason: FinishReason) -> &'static str {
    match reason {
        FinishReason::Completed => "all steps closed",
        FinishReason::SessionTimeout => "session deadline",
        FinishReason::DiskLimit => "trace size limit",
        FinishReason::Manual => "stopped by command",
        FinishReason::Stopped => "a task or group stopped the plan",
    }
}

fn state(slot: Slot) -> &'static str {
    match slot {
        Slot::Locked => "locked",
        Slot::Active { .. } => "active",
        Slot::Closed { outcome, .. } => match outcome {
            Outcome::Completed => "done",
            Outcome::TimedOut => "timed out",
            Outcome::Failed => "failed",
            Outcome::Skipped => "skipped",
            Outcome::Dropped => "dropped",
            Outcome::Incomplete => "incomplete",
        },
    }
}

impl Session {
    /// The status lines, first the plan's own.
    pub fn status_lines(&self, now: Instant) -> Vec<String> {
        let header = self.header(now);
        let mut line = format!(
            "objectives: {} · {} · {}/{} done · ",
            self.plan.title,
            phase(header.phase),
            header.completed,
            header.total
        );
        hud_text::clock(&mut line, header.session);
        if let Some(deadline) = header.deadline {
            line.push_str(" / ");
            hud_text::clock(&mut line, deadline);
        }
        if let Some(reason) = self.finish_reason() {
            let _ = write!(line, " · {}", finish(reason));
        }
        let mut lines = vec![line];
        let active: Vec<_> = self.active_tasks(now).collect();
        let mut progress = String::new();
        let mut task_line = |index: usize, spec: &Task, indent: &str| {
            let mut line = format!("{indent}{} — {}", spec.id, spec.label);
            if spec.optional {
                line.push_str(" (optional)");
            }
            let _ = write!(line, ": {}", state(self.tasks[index].slot));
            if let Some(task) = active.iter().find(|t| t.index == index) {
                hud_text::progress(&mut progress, task.progress, task.remaining);
                if !progress.is_empty() {
                    let _ = write!(line, " · {progress}");
                }
            }
            line
        };
        for (n, node) in self.plan.steps.iter().enumerate() {
            let members = self.tasks.iter().enumerate().filter(|(_, t)| t.node == n);
            match node {
                Node::Task(spec) => {
                    let (index, _) = members.clone().next().expect("a task step has its task");
                    lines.push(task_line(index, spec, &format!("{}. ", n + 1)));
                }
                Node::Group(group) => {
                    let label = group.label.as_deref().unwrap_or("");
                    lines.push(format!(
                        "{}. {} (group) — {label}: {}",
                        n + 1,
                        group.group,
                        state(self.nodes[n].slot)
                    ));
                    for (index, task) in members {
                        lines.push(task_line(index, &group.tasks[task.member], "     - "));
                    }
                }
            }
        }
        lines
    }
}
