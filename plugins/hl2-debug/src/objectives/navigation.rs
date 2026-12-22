//! Revisit a step without rewriting the session's recorded history.
use super::condition::Progress;
use super::runner::{Member, Runner, Session, Slot};
use super::timeline::{Event, Subject};
use super::world::Stamp;

impl Runner {
    pub fn previous(&mut self, stamp: Stamp) -> Result<(), String> {
        let session = self.live_session()?;
        if session.pending_map.is_some() {
            return Err("objectives: waiting for a map".into());
        }
        let Some((previous, current)) = session.previous_pair() else {
            return Err("objectives: no previous step".into());
        };
        session.reset_member(current);
        session.reset_member(previous);
        let subject = match previous {
            Member::Group(i) => Subject::Group(i),
            Member::Task(i) => Subject::Task(i),
        };
        session.stamp(Event::Previous, subject, stamp);
        Ok(())
    }

    /// The map was rebuilt. Preserve the clock, closed steps and accumulated counters.
    pub fn respawn(&mut self, map: &str, stamp: Stamp) -> bool {
        let Ok(s) = self.live_session() else {
            return false;
        };
        if s.pending_map.is_some()
            || !s.tasks.iter().any(|t| {
                matches!(t.slot, Slot::Active { .. }) && t.entered_map.eq_ignore_ascii_case(map)
            })
        {
            return false;
        }
        s.set_running(false, stamp);
        s.stamp(Event::Respawn, Subject::Session, stamp);
        for group in &s.groups {
            if matches!(group.slot, Slot::Active { .. })
                && group.entered_map.eq_ignore_ascii_case(map)
            {
                s.outputs
                    .commands
                    .extend(group.spec.on_start.iter().cloned());
            }
        }
        for task in &s.tasks {
            if matches!(task.slot, Slot::Active { .. }) {
                s.outputs
                    .commands
                    .extend(task.spec.on_start.iter().cloned());
            }
        }
        true
    }
}

impl Session {
    // A parallel group is one step. Never pick an arbitrary branch inside it.
    fn previous_pair(&self) -> Option<(Member, Member)> {
        let mut member = self.root;
        let mut pair = None;
        while let Member::Group(i) = member {
            let group = &self.groups[i];
            if !group.spec.sequential {
                break;
            }
            let Some(index) = group
                .members
                .iter()
                .position(|&m| !self.member_slot(m).closed())
            else {
                break;
            };
            member = group.members[index];
            if index > 0 {
                pair = Some((group.members[index - 1], member));
            }
        }
        pair
    }

    fn reset_member(&mut self, member: Member) {
        match member {
            Member::Group(i) => {
                self.groups[i].slot = Slot::Locked;
                for child in 0..self.groups[i].members.len() {
                    self.reset_member(self.groups[i].members[child]);
                }
            }
            Member::Task(i) => {
                let task = &mut self.tasks[i];
                task.slot = Slot::Locked;
                task.limit = None;
                task.condition = None;
                task.fail = None;
                task.case = None;
                task.progress = Progress::None;
            }
        }
    }
}
