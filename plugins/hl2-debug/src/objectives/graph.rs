//! The objective graph: unlocking nodes whose predecessors closed, evaluating active tasks and
//! closing groups by their completion rule.
use super::condition::{Baseline, Eval, Progress, Tracker};
use super::plan::{Node, Policy};
use super::runner::{Outcome, Session, Slot};
use super::timeline::{Event, Subject};
use super::world::{Stamp, WorldSnapshot};

fn event(outcome: Outcome) -> Event {
    match outcome {
        Outcome::Completed => Event::Complete,
        Outcome::TimedOut => Event::Timeout,
        Outcome::Failed => Event::Fail,
        Outcome::Skipped => Event::Skip,
        Outcome::Dropped => Event::Drop,
        Outcome::NotApplicable => Event::NotApplicable,
        Outcome::Incomplete => Event::Incomplete,
    }
}

impl Session {
    pub(super) fn task_id(&self, task: usize) -> &str {
        let state = &self.tasks[task];
        &self.plan.steps[state.node].tasks()[state.member].id
    }
    /// Unlocks every locked node whose predecessors are all closed, capturing each new task's
    /// baseline from this frame's snapshot. Sequential groups also unlock their next task once
    /// the previous one closes.
    pub(super) fn unlock_ready(&mut self, stamp: Stamp, world: &WorldSnapshot<'_>) {
        let active = self.active.elapsed(stamp.now);
        for node in 0..self.nodes.len() {
            let ready = self.nodes[node].slot == Slot::Locked
                && self.nodes[node]
                    .predecessors
                    .iter()
                    .all(|&p| self.nodes[p].slot.closed());
            if ready {
                self.nodes[node].slot = Slot::Active { unlocked: active };
                if let Node::Group(group) = &self.plan.steps[node] {
                    self.outputs.commands.extend(group.on_start.iter().cloned());
                    self.stamp(Event::Unlock, Subject::Group(node), stamp);
                }
            }
            let members = self.nodes[node].tasks.clone();
            if matches!(&self.plan.steps[node], Node::Group(group) if group.sequential)
                && matches!(self.nodes[node].slot, Slot::Active { .. })
            {
                if let Some(next) = members.into_iter().find(|&i| !self.tasks[i].slot.closed())
                    && self.tasks[next].slot == Slot::Locked
                {
                    self.unlock_task(next, stamp, world);
                }
            } else if ready {
                for task in members {
                    self.unlock_task(task, stamp, world);
                }
            }
        }
    }
    fn unlock_task(&mut self, task: usize, stamp: Stamp, world: &WorldSnapshot<'_>) {
        let state = &mut self.tasks[task];
        if state.slot != Slot::Locked {
            return;
        }
        let spec = &self.plan.steps[state.node].tasks()[state.member];
        let active = self.active.elapsed(stamp.now);
        state.baseline = Baseline::capture(world);
        let mut tracker = Tracker::new(&spec.condition, world);
        if spec.complete_if_met_on_unlock
            && tracker
                .evaluate(
                    &spec.condition,
                    &Eval {
                        world,
                        baseline: &state.baseline,
                        active,
                        delivery_shortfall: false,
                    },
                )
                .0
        {
            self.close_task(task, Outcome::Completed, stamp);
            self.close_alternatives(task, stamp, false);
            return;
        }
        let Slot::Active { unlocked } = self.nodes[state.node].slot else {
            unreachable!("a task only starts within an active step")
        };
        state.group_delay = active.saturating_sub(unlocked);
        state.slot = Slot::Active { unlocked: active };
        state.condition = Some(tracker);
        state.fail = spec.fail_if.as_ref().map(|c| Tracker::new(c, world));
        state.progress = Progress::None;
        self.outputs.commands.extend(spec.on_start.iter().cloned());
        self.stamp(Event::Unlock, Subject::Task(task), stamp);
    }
    /// Evaluates every active task on a live frame; true when one closed under `stop`.
    pub(super) fn evaluate(&mut self, stamp: Stamp, world: &WorldSnapshot<'_>) -> bool {
        let active = self.active.elapsed(stamp.now);
        let completed_before = self.outputs.completed.len();
        for task in 0..self.tasks.len() {
            let Slot::Active { unlocked } = self.tasks[task].slot else {
                continue;
            };
            let state = &mut self.tasks[task];
            let spec = &self.plan.steps[state.node].tasks()[state.member];
            let eval = Eval {
                world,
                baseline: &state.baseline,
                active,
                delivery_shortfall: false,
            };
            let tracker = state.condition.as_mut().expect("active task tracker");
            let (met, progress) = tracker.evaluate(&spec.condition, &eval);
            state.progress = progress;
            let failed = match (&spec.fail_if, state.fail.as_mut()) {
                (Some(condition), Some(fail)) => {
                    fail.evaluate(
                        condition,
                        &Eval {
                            delivery_shortfall: tracker.delivery_shortfall(&spec.condition),
                            ..eval
                        },
                    )
                    .0
                }
                _ => false,
            };
            let expired = spec
                .deadline_s
                .is_some_and(|d| active.saturating_sub(unlocked).as_secs_f64() >= d);
            let (outcome, policy) = if met {
                (Outcome::Completed, Policy::Advance)
            } else if failed {
                (Outcome::Failed, spec.on_fail)
            } else if expired {
                (Outcome::TimedOut, spec.on_timeout)
            } else {
                continue;
            };
            self.close_task(task, outcome, stamp);
            if outcome == Outcome::Completed {
                self.close_alternatives(task, stamp, true);
            }
            if policy == Policy::Stop {
                self.stopped_by = Some((Subject::Task(task), outcome));
                return true;
            }
        }
        for i in completed_before..self.outputs.completed.len() {
            self.close_alternatives(self.outputs.completed[i], stamp, false);
        }
        false
    }
    fn close_alternatives(&mut self, completed: usize, stamp: Stamp, sibling: bool) {
        let node = self.tasks[completed].node;
        let spec = self.task(completed);
        if sibling != spec.alternative_for.is_some() {
            return;
        }
        for alternative in self.nodes[node].tasks.clone() {
            let spec = self.task(completed);
            let parent = spec.alternative_for.as_deref().unwrap_or(&spec.id);
            if alternative != completed
                && self.task(alternative).alternative_for.as_deref() == Some(parent)
            {
                self.close_task(alternative, Outcome::NotApplicable, stamp);
            }
        }
    }
    /// Closes a task; a single-task node closes with it.
    pub(super) fn close_task(&mut self, task: usize, outcome: Outcome, stamp: Stamp) {
        let open_for = match self.tasks[task].slot {
            Slot::Active { unlocked } => self.active.elapsed(stamp.now).saturating_sub(unlocked),
            Slot::Locked => {
                self.tasks[task].slot = Slot::Closed {
                    outcome,
                    open_for: std::time::Duration::ZERO,
                };
                if matches!(self.plan.steps[self.tasks[task].node], Node::Task(_)) {
                    self.nodes[self.tasks[task].node].slot = self.tasks[task].slot;
                }
                self.stamp(event(outcome), Subject::Task(task), stamp);
                return;
            }
            Slot::Closed { .. } => return,
        };
        let state = &mut self.tasks[task];
        state.slot = Slot::Closed { outcome, open_for };
        let node = state.node;
        let spec = &self.plan.steps[node].tasks()[state.member];
        let lines = match outcome {
            Outcome::Completed => &spec.on_complete,
            Outcome::Failed => &spec.on_failed,
            Outcome::TimedOut => &spec.on_timed_out,
            Outcome::Dropped => &spec.on_dropped,
            _ => &Vec::new(),
        };
        self.outputs.commands.extend(lines.iter().cloned());
        if outcome == Outcome::Completed {
            self.outputs.completed.push(task);
        } else if matches!(outcome, Outcome::Failed | Outcome::TimedOut) {
            self.outputs.unsuccessful.push((task, outcome));
        }
        self.outputs.log.push(format!(
            "objectives: {} {} after {:.1} s",
            spec.id,
            serde_json::to_value(outcome)
                .unwrap_or_default()
                .as_str()
                .unwrap_or("?"),
            open_for.as_secs_f64()
        ));
        self.stamp(event(outcome), Subject::Task(task), stamp);
        if matches!(self.plan.steps[node], Node::Task(_)) {
            self.nodes[node].slot = Slot::Closed { outcome, open_for };
        }
    }
    fn close_group(&mut self, node: usize, outcome: Outcome, stamp: Stamp) {
        let Slot::Active { unlocked } = self.nodes[node].slot else {
            return;
        };
        let open_for = self.active.elapsed(stamp.now).saturating_sub(unlocked);
        self.nodes[node].slot = Slot::Closed { outcome, open_for };
        if let Node::Group(group) = &self.plan.steps[node] {
            let lines = match outcome {
                Outcome::Completed => &group.on_complete,
                Outcome::TimedOut => &group.on_timed_out,
                Outcome::Incomplete | Outcome::Failed => &group.on_failed,
                _ => &Vec::new(),
            };
            self.outputs.commands.extend(lines.iter().cloned());
        }
        self.stamp(event(outcome), Subject::Group(node), stamp);
    }
    /// Closes each active group whose rule is met or whose deadline passed; open members close
    /// as dropped (or timed out with the group). True when a group timed out under `stop`.
    pub(super) fn close_groups(&mut self, stamp: Stamp) -> bool {
        let active = self.active.elapsed(stamp.now);
        for node in 0..self.nodes.len() {
            let (Slot::Active { unlocked }, Node::Group(group)) =
                (self.nodes[node].slot, &self.plan.steps[node])
            else {
                continue;
            };
            let members = self.nodes[node].tasks.clone();
            let (mut completed, mut all_closed) = (0, true);
            let (mut required_closed, mut required_completed) = (true, true);
            let mut interrupted = false;
            for (task, spec) in members.clone().zip(&group.tasks) {
                let outcome = self.tasks[task].slot.outcome();
                completed += usize::from(outcome == Some(Outcome::Completed));
                all_closed &= outcome.is_some();
                interrupted |= group.sequential
                    && outcome
                        .is_some_and(|o| !matches!(o, Outcome::Completed | Outcome::NotApplicable));
                if !spec.optional {
                    required_closed &= outcome.is_some();
                    required_completed &= outcome == Some(Outcome::Completed);
                }
            }
            let (done, met) = match group.min_completed {
                _ if interrupted => (true, false),
                Some(n) => (completed >= n || all_closed, completed >= n),
                None => (required_closed, required_completed),
            };
            let expired = group
                .deadline_s
                .is_some_and(|d| active.saturating_sub(unlocked).as_secs_f64() >= d);
            if !done && !expired {
                continue;
            }
            let (outcome, leftover) = match (met, done) {
                (true, _) => (Outcome::Completed, Outcome::Dropped),
                (false, true) => (Outcome::Incomplete, Outcome::Dropped),
                (false, false) => (Outcome::TimedOut, Outcome::TimedOut),
            };
            let stop = outcome == Outcome::TimedOut && group.on_timeout == Policy::Stop;
            for task in members {
                self.close_task(task, leftover, stamp);
            }
            self.close_group(node, outcome, stamp);
            if stop {
                self.stopped_by = Some((Subject::Group(node), outcome));
                return true;
            }
        }
        false
    }
    /// `objectives skip`: every active task, or one task or group by id.
    pub(super) fn skip(&mut self, target: Option<&str>, stamp: Stamp) -> Result<usize, String> {
        let active = |slot: Slot| matches!(slot, Slot::Active { .. });
        let group = target.and_then(|id| {
            (0..self.nodes.len()).find(|&n| {
                matches!(&self.plan.steps[n], Node::Group(g) if g.group.eq_ignore_ascii_case(id))
                    && active(self.nodes[n].slot)
            })
        });
        let tasks: Vec<usize> = match (target, group) {
            (_, Some(node)) => self.nodes[node].tasks.clone().collect(),
            (Some(id), None) => (0..self.tasks.len())
                .filter(|&t| self.task_id(t).eq_ignore_ascii_case(id))
                .collect(),
            (None, None) => (0..self.tasks.len()).collect(),
        };
        let tasks: Vec<usize> = tasks
            .into_iter()
            .filter(|&t| active(self.tasks[t].slot))
            .collect();
        if tasks.is_empty() && group.is_none() {
            return Err(match target {
                Some(id) => format!("objectives: no active task or group {id:?}"),
                None => "objectives: no active task".into(),
            });
        }
        for &task in &tasks {
            self.close_task(task, Outcome::Skipped, stamp);
        }
        if let Some(node) = group {
            for task in self.nodes[node].tasks.clone() {
                self.close_task(task, Outcome::Skipped, stamp);
            }
            self.close_group(node, Outcome::Skipped, stamp);
        }
        Ok(tasks.len())
    }
}
