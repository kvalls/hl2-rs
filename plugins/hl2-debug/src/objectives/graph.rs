//! The objective tree: unlocking ready children, evaluating active tasks and closing groups.
use super::condition::{Baseline, Eval, Progress, Tracker};
use super::plan::{Condition, Policy, map_to_load};
use super::runner::{Member, Outcome, PendingMap, Session, Slot};
use super::timeline::{Event, Subject};
use super::world::{Stamp, WorldSnapshot};
use std::time::Duration;

fn event(outcome: Outcome) -> Event {
    match outcome {
        Outcome::Completed => Event::Complete,
        Outcome::TimedOut => Event::Timeout,
        Outcome::Failed => Event::Fail,
        Outcome::Skipped => Event::Skip,
        Outcome::Dropped => Event::Drop,
        Outcome::Incomplete => Event::Incomplete,
    }
}

impl Session {
    pub(super) fn task_id(&self, task: usize) -> &str {
        &self.tasks[task].spec.id
    }
    pub(super) fn member_slot(&self, member: Member) -> Slot {
        match member {
            Member::Task(task) => self.tasks[task].slot,
            Member::Group(group) => self.groups[group].slot,
        }
    }
    fn member_optional(&self, member: Member) -> bool {
        match member {
            Member::Task(task) => self.tasks[task].spec.optional,
            Member::Group(group) => self.groups[group].spec.optional,
        }
    }
    fn member_title(&self, member: Member) -> &str {
        match member {
            Member::Task(task) => &self.tasks[task].spec.label,
            Member::Group(group) => &self.groups[group].spec.label,
        }
    }
    fn wait_for_member_map(&mut self, member: Member, stamp: Stamp, current_map: &str) -> bool {
        if member == self.root {
            return false;
        }
        if self
            .pending_map
            .as_ref()
            .is_some_and(|pending| pending.member == member && pending.loaded)
        {
            self.pending_map = None;
            return false;
        }
        let (map, force_reload, entered) = match member {
            Member::Task(task) => {
                let state = &self.tasks[task];
                (
                    state.spec.map.as_deref(),
                    state.spec.map_force_reload,
                    &state.entered_map,
                )
            }
            Member::Group(group) => {
                let state = &self.groups[group];
                (
                    state.spec.map.as_deref(),
                    state.spec.map_force_reload,
                    &state.entered_map,
                )
            }
        };
        let map = map.or_else(|| (!entered.is_empty()).then_some(entered.as_str()));
        let Some(map) = map_to_load(map, force_reload, Some(current_map)) else {
            return false;
        };
        if self.pending_map.is_none() {
            let map = map.to_owned();
            self.outputs.load_map = Some(map.clone());
            self.outputs.log.push(format!(
                "objectives: loading map {map} for \"{}\"",
                self.member_title(member)
            ));
            self.pending_map = Some(PendingMap {
                member,
                map,
                loaded: false,
            });
            self.set_running(false, stamp);
        }
        true
    }
    /// Unlocks the root and its ready descendants, capturing each new task's baseline.
    pub(super) fn unlock_ready(&mut self, stamp: Stamp, world: &WorldSnapshot<'_>) {
        self.unlock_member(self.root, None, stamp, world);
    }
    fn unlock_member(
        &mut self,
        member: Member,
        deadline: Option<Duration>,
        stamp: Stamp,
        world: &WorldSnapshot<'_>,
    ) {
        let slot = self.member_slot(member);
        if slot.closed() {
            return;
        }
        if matches!(slot, Slot::Locked) && self.wait_for_member_map(member, stamp, world.map) {
            return;
        }
        let Member::Group(index) = member else {
            if let Member::Task(task) = member {
                self.unlock_task(task, deadline, stamp, world);
            }
            return;
        };
        let unlocked = match slot {
            Slot::Active { unlocked } => unlocked,
            Slot::Locked => {
                let unlocked = self.active.elapsed(stamp.now);
                let group = &mut self.groups[index];
                world.map.clone_into(&mut group.entered_map);
                group.slot = Slot::Active { unlocked };
                self.outputs
                    .commands
                    .extend(group.spec.on_start.iter().cloned());
                self.stamp(Event::Unlock, Subject::Group(index), stamp);
                unlocked
            }
            Slot::Closed { .. } => return,
        };
        let group = &self.groups[index];
        let deadline = group
            .spec
            .deadline_s
            .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
            .map(|limit| unlocked.saturating_add(limit))
            .into_iter()
            .chain(deadline)
            .min();
        let sequential = group.spec.sequential;
        for child in 0..group.members.len() {
            let child = self.groups[index].members[child];
            if !self.member_slot(child).closed() {
                self.unlock_member(child, deadline, stamp, world);
                if sequential {
                    break;
                }
            }
        }
    }
    fn unlock_task(
        &mut self,
        task: usize,
        deadline: Option<Duration>,
        stamp: Stamp,
        world: &WorldSnapshot<'_>,
    ) {
        let state = &mut self.tasks[task];
        if state.slot != Slot::Locked {
            return;
        }
        let spec = &state.spec;
        let active = self.active.elapsed(stamp.now);
        world.map.clone_into(&mut state.entered_map);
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
            state.case = tracker.matched();
            self.close_task(task, Outcome::Completed, stamp);
            return;
        }
        state.limit = spec
            .deadline_s
            .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
            .into_iter()
            .chain(deadline.map(|d| d.saturating_sub(active)))
            .min();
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
        for task in 0..self.tasks.len() {
            let Slot::Active { unlocked } = self.tasks[task].slot else {
                continue;
            };
            let state = &mut self.tasks[task];
            let spec = &state.spec;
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
                state.case = tracker.matched();
                (Outcome::Completed, Policy::Advance)
            } else if failed {
                (Outcome::Failed, spec.on_fail)
            } else if expired {
                (Outcome::TimedOut, spec.on_timeout)
            } else {
                continue;
            };
            self.close_task(task, outcome, stamp);
            if policy == Policy::Stop {
                self.stopped_by = Some((Subject::Task(task), outcome));
                return true;
            }
        }
        false
    }
    /// Closes a task; a single-task node closes with it.
    pub(super) fn close_task(&mut self, task: usize, outcome: Outcome, stamp: Stamp) {
        let case = self.tasks[task]
            .case
            .filter(|_| outcome == Outcome::Completed);
        let open_for = match self.tasks[task].slot {
            Slot::Active { unlocked } => self.active.elapsed(stamp.now).saturating_sub(unlocked),
            Slot::Locked => {
                self.tasks[task].slot = Slot::Closed {
                    outcome,
                    open_for: std::time::Duration::ZERO,
                };
                self.stamp_case(event(outcome), Subject::Task(task), stamp, case);
                return;
            }
            Slot::Closed { .. } => return,
        };
        let state = &mut self.tasks[task];
        state.slot = Slot::Closed { outcome, open_for };
        let spec = &state.spec;
        let lines = match outcome {
            Outcome::Completed => &spec.on_complete,
            Outcome::Failed => &spec.on_failed,
            Outcome::TimedOut => &spec.on_timed_out,
            Outcome::Dropped => &spec.on_dropped,
            _ => &Vec::new(),
        };
        self.outputs.commands.extend(lines.iter().cloned());
        if let (Some(case), Condition::OneOf(cases)) = (case, &spec.condition) {
            let lines = &cases[case].on_complete;
            self.outputs.commands.extend(lines.iter().cloned());
        }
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
        self.stamp_case(event(outcome), Subject::Task(task), stamp, case);
    }
    fn close_subtree(&mut self, member: Member, outcome: Outcome, stamp: Stamp) -> usize {
        if self.member_slot(member).closed() {
            return 0;
        }
        match member {
            Member::Task(task) => {
                let was_open = matches!(self.tasks[task].slot, Slot::Active { .. });
                self.close_task(task, outcome, stamp);
                usize::from(was_open)
            }
            Member::Group(group) => {
                let mut count = 0;
                for child in 0..self.groups[group].members.len() {
                    count += self.close_subtree(self.groups[group].members[child], outcome, stamp);
                }
                self.close_group(group, outcome, stamp);
                count
            }
        }
    }
    fn close_group(&mut self, index: usize, outcome: Outcome, stamp: Stamp) {
        let group = &mut self.groups[index];
        let open_for = match group.slot {
            Slot::Locked => Duration::ZERO,
            Slot::Active { unlocked } => {
                let lines = match outcome {
                    Outcome::Completed => &group.spec.on_complete,
                    Outcome::TimedOut => &group.spec.on_timed_out,
                    Outcome::Incomplete | Outcome::Failed => &group.spec.on_failed,
                    _ => &Vec::new(),
                };
                self.outputs.commands.extend(lines.iter().cloned());
                self.active.elapsed(stamp.now).saturating_sub(unlocked)
            }
            Slot::Closed { .. } => return,
        };
        group.slot = Slot::Closed { outcome, open_for };
        self.stamp(event(outcome), Subject::Group(index), stamp);
    }
    /// Checks children before their enclosing group.
    pub(super) fn close_groups(&mut self, stamp: Stamp) -> bool {
        self.close_ready_group(self.root, stamp)
    }
    fn close_ready_group(&mut self, member: Member, stamp: Stamp) -> bool {
        let Member::Group(index) = member else {
            return false;
        };
        let Slot::Active { unlocked } = self.groups[index].slot else {
            return false;
        };
        for child in 0..self.groups[index].members.len() {
            if self.close_ready_group(self.groups[index].members[child], stamp) {
                return true;
            }
        }
        let group = &self.groups[index];
        let (mut completed, mut all_closed) = (0, true);
        let (mut required_closed, mut required_completed) = (true, true);
        let mut interrupted = false;
        for &child in &group.members {
            let outcome = self.member_slot(child).outcome();
            completed += usize::from(outcome == Some(Outcome::Completed));
            all_closed &= outcome.is_some();
            let manual_skip = outcome == Some(Outcome::Skipped)
                && matches!(child, Member::Task(i) if matches!(self.tasks[i].spec.condition, Condition::Manual));
            interrupted |= group.spec.sequential
                && !manual_skip
                && !group.spec.continue_on_failure
                && outcome.is_some_and(|o| o != Outcome::Completed);
            if !self.member_optional(child) {
                required_closed &= outcome.is_some();
                required_completed &= outcome == Some(Outcome::Completed);
            }
        }
        let (done, met) = match group.spec.min_completed {
            _ if interrupted => (true, false),
            Some(n) => (completed >= n || all_closed, completed >= n),
            None => (required_closed, required_completed),
        };
        let expired = group.spec.deadline_s.is_some_and(|d| {
            self.active
                .elapsed(stamp.now)
                .saturating_sub(unlocked)
                .as_secs_f64()
                >= d
        });
        if !done && !expired {
            return false;
        }
        let (outcome, leftover) = match (met, done) {
            (true, _) => (Outcome::Completed, Outcome::Dropped),
            (false, true) => (Outcome::Incomplete, Outcome::Dropped),
            (false, false) => (Outcome::TimedOut, Outcome::TimedOut),
        };
        let stop = outcome == Outcome::TimedOut && group.spec.on_timeout == Policy::Stop;
        for child in 0..group.members.len() {
            self.close_subtree(self.groups[index].members[child], leftover, stamp);
        }
        self.close_group(index, outcome, stamp);
        if stop {
            self.stopped_by = Some((Subject::Group(index), outcome));
        }
        stop
    }
    /// `objectives skip`: every active task, or one task or group by id.
    pub(super) fn skip(&mut self, target: Option<&str>, stamp: Stamp) -> Result<usize, String> {
        let active = |slot: Slot| matches!(slot, Slot::Active { .. });
        if let Some(id) = target
            && let Some(index) = self
                .groups
                .iter()
                .position(|g| g.spec.group.eq_ignore_ascii_case(id) && active(g.slot))
        {
            return Ok(self.close_subtree(Member::Group(index), Outcome::Skipped, stamp));
        }
        let mut count = 0;
        for task in 0..self.tasks.len() {
            if active(self.tasks[task].slot)
                && target.is_none_or(|id| self.task_id(task).eq_ignore_ascii_case(id))
            {
                self.close_task(task, Outcome::Skipped, stamp);
                count += 1;
            }
        }
        if count == 0 {
            return Err(match target {
                Some(id) => format!("objectives: no active task or group {id:?}"),
                None => "objectives: no active task".into(),
            });
        }
        Ok(count)
    }
}
