//! `objectives status`: the session in plain console lines, a header and then every step,
//! group and group member with its latest state, progress and objective time.
use super::condition::Progress;
use super::hud_text::{self, Words};
use super::plan::{Condition, Task};
use super::report::TaskTime;
use super::runner::{FinishReason, Member, Outcome, Phase, Session, Slot};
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
    #[cfg(test)]
    pub fn status_lines(&self, now: Instant) -> Vec<String> {
        self.localized_status_lines(now, &test_words())
    }

    /// The status lines, first the plan's own.
    pub fn localized_status_lines(&self, now: Instant, words: &Words) -> Vec<String> {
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
        let active = self.active_elapsed(now);
        let mut progress = String::new();
        let mut task_line = |lines: &mut Vec<String>, index: usize, spec: &Task, indent: &str| {
            let mut line = format!("{indent}{} — {}", spec.id, spec.label);
            if self.tasks[index].optional {
                line.push_str(" (optional)");
            }
            let task = &self.tasks[index];
            let slot = task.slot;
            let timed_out = slot.outcome() == Some(Outcome::TimedOut);
            let description = match slot {
                Slot::Active { .. } if header.phase == Phase::Finished => "incomplete",
                Slot::Active { .. } => &words.in_progress,
                _ if timed_out => "failed",
                _ => state(slot),
            };
            let _ = write!(line, ": {description}");
            if let Some(case) = self.case_id(index) {
                let _ = write!(line, " ({case})");
            }
            if let Some(time) = self.task_time(index, active) {
                progress.clear();
                if let Progress::Count { done, of } = task.progress {
                    let _ = write!(progress, "{}/{of}", done.min(of));
                } else {
                    hud_text::progress(&mut progress, task.progress, None);
                }
                if !progress.is_empty()
                    && let Some(label) = &spec.progress_label
                {
                    let _ = write!(progress, " {}", label.trim());
                }
                line.push_str(" (");
                if !progress.is_empty() {
                    let _ = write!(line, "{progress}, ");
                }
                task_clock(&mut line, time, slot, words);
                line.push(')');
            }
            lines.push(line);
            self.case_lines(index, spec, indent.chars().count(), lines);
        };
        for (n, node) in self.nodes.iter().enumerate() {
            self.member_lines(
                node.member,
                &format!("{}. ", n + 1),
                0,
                &mut lines,
                &mut task_line,
            );
        }
        lines
    }

    fn member_lines(
        &self,
        member: Member,
        prefix: &str,
        depth: usize,
        lines: &mut Vec<String>,
        task_line: &mut impl FnMut(&mut Vec<String>, usize, &Task, &str),
    ) {
        match member {
            Member::Task(index) => task_line(lines, index, self.task(index), prefix),
            Member::Group(index) => {
                let group = &self.groups[index];
                let label = group.spec.label.as_deref().unwrap_or("");
                let optional = if group.optional { " (optional)" } else { "" };
                lines.push(format!(
                    "{prefix}{} (group){optional} — {label}: {}",
                    group.spec.group,
                    state(group.slot)
                ));
                let prefix = format!("{:width$}- ", "", width = 5 + depth * 2);
                for &child in &group.members {
                    self.member_lines(child, &prefix, depth + 1, lines, task_line);
                }
            }
        }
    }

    /// An open `one_of` task's cases, one line each beneath it.
    fn case_lines(&self, index: usize, spec: &Task, indent: usize, lines: &mut Vec<String>) {
        let Condition::OneOf(cases) = &spec.condition else {
            return;
        };
        if !matches!(self.tasks[index].slot, Slot::Active { .. }) {
            return;
        }
        for case in cases {
            lines.push(format!("{:indent$}  * {} — {}", "", case.id, case.label));
        }
    }
}

#[cfg(test)]
fn test_words() -> Words {
    Words::resolve(|token| {
        hud_text::PLACEHOLDERS
            .iter()
            .find(|(name, _)| *name == &token[1..])
            .expect("objective status placeholder")
            .1
            .to_owned()
    })
}

fn task_clock(line: &mut String, time: TaskTime, slot: Slot, words: &Words) {
    if slot.outcome() == Some(Outcome::TimedOut) {
        hud_text::full_clock(line, time.limit.unwrap_or(time.open));
        let _ = write!(line, " {}", words.timeout);
    } else if let (Some(remaining), Some(limit)) = (time.left(), time.limit) {
        hud_text::full_clock(line, remaining);
        line.push('/');
        hud_text::full_clock(line, limit);
        let suffix = if slot.closed() {
            &words.remained
        } else {
            &words.left
        };
        let _ = write!(line, " {suffix}");
    } else {
        hud_text::full_clock(line, time.open);
    }
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
