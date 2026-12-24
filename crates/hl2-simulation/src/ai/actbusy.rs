//! ai_goal_actbusy and CAI_ActBusyBehavior (hl2/ai_behavior_actbusy.cpp), the
//! non-combat subset: an enabled (Activate) or forced (ForceNPCToActBusy) NPC finds a
//! HINT_WORLD_WORK_POSITION hint node of its hint group within the busy search range
//! (random, or the nearest), walks there, faces along the hint, plays the hint's busy
//! activity from scripts/actbusy.txt for U(min_time, max_time) seconds (forever without a
//! max time) and then searches again. A forced leave (ForceActBusyLeave) walks to a random
//! HINT_NPC_EXIT_POINT and removes the NPC there. SDK behavior; entry and exit activities play
//! when actbusy.txt and the model have them. Sounds,
//! see entities, queues, combat actbusies, teleports and the exit hint's hull-clear check are
//! not reconstructed.
use super::conditions::COND_PROVOKED;
use super::schedule::{
    AiNpc, Behavior, Context, Goal, Motor, Schedule, Schedules, TaskArg, TaskStatus,
};
use glam::Vec3;
use serde::Serialize;

/// ai_actbusy_search_time.
pub const SEARCH_TIME: f64 = 10.;
/// ai_hint.h HINT_WORLD_WORK_POSITION.
pub const HINT_WORLD_WORK_POSITION: i32 = 12;
/// ai_hint.h HINT_NPC_EXIT_POINT.
pub const HINT_NPC_EXIT_POINT: i32 = 903;
/// SelectScheduleForLeaving: an NPC this near its exit point is done.
const EXIT_REACHED_DISTANCE: f32 = 64.;

const SCHEDULES: &[(&str, &str)] = &[
    (
        "SCHED_ACTBUSY_START_BUSYING",
        "Tasks TASK_SET_TOLERANCE_DISTANCE 4 TASK_ACTBUSY_GET_PATH_TO_ACTBUSY 0 \
         TASK_ACTBUSY_WALK_PATH_TO_BUSY 0 TASK_WAIT_FOR_MOVEMENT 0 TASK_STOP_MOVING 0 \
         TASK_FACE_HINTNODE 0 TASK_ACTBUSY_PLAY_ENTRY 0 TASK_SET_SCHEDULE SCHEDULE:SCHED_ACTBUSY_BUSY \
         Interrupts",
    ),
    (
        "SCHED_ACTBUSY_BUSY",
        "Tasks TASK_ACTBUSY_PLAY_BUSY_ANIM 0 Interrupts COND_PROVOKED",
    ),
    (
        "SCHED_ACTBUSY_LEAVE",
        "Tasks TASK_SET_TOLERANCE_DISTANCE 4 TASK_ACTBUSY_GET_PATH_TO_ACTBUSY 0 \
         TASK_ACTBUSY_WALK_PATH_TO_BUSY 0 TASK_WAIT_FOR_MOVEMENT 0 Interrupts COND_PROVOKED",
    ),
    (
        "SCHED_ACTBUSY_STOP_BUSYING",
        "Tasks TASK_ACTBUSY_VERIFY_EXIT 0 TASK_ACTBUSY_PLAY_EXIT 0 TASK_WAIT 0.1 Interrupts",
    ),
];
pub fn add_schedules(schedules: &mut Schedules) {
    for (name, text) in SCHEDULES {
        let schedule = Schedule::parse(name, text).expect("actbusy schedule");
        schedules.0.insert((*name).into(), schedule);
    }
}

/// A busy animation from scripts/actbusy.txt (busyanim_t's entry, busy, and exit parts).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct BusyAnim {
    pub name: String,
    /// "busy_anim" (empty without one).
    pub activity: String,
    /// "busy_sequence" (empty without one).
    pub sequence: String,
    /// "entry_anim" (empty without one).
    pub entry_activity: String,
    /// "entry_sequence" (empty without one).
    pub entry_sequence: String,
    /// "exit_anim" (empty without one).
    pub exit_activity: String,
    /// "exit_sequence" (empty without one).
    pub exit_sequence: String,
    pub min_time: f32,
    pub max_time: f32,
}
impl BusyAnim {
    /// PlayAnimForActBusy(BA_BUSY): the sequence first, the activity second.
    pub fn busy_label(&self) -> &str {
        if self.sequence.is_empty() {
            &self.activity
        } else {
            &self.sequence
        }
    }
    /// PlayAnimForActBusy(BA_ENTRY): the sequence first, the activity second.
    pub fn entry_label(&self) -> Option<&str> {
        non_empty(&self.entry_sequence).or_else(|| non_empty(&self.entry_activity))
    }
    /// PlayAnimForActBusy(BA_EXIT): the sequence first, the activity second.
    pub fn exit_label(&self) -> Option<&str> {
        non_empty(&self.exit_sequence).or_else(|| non_empty(&self.exit_activity))
    }
}
fn non_empty(s: &str) -> Option<&str> {
    (!s.is_empty()).then_some(s)
}
/// CActBusyAnimData::ParseAnimDataFile: every entry with a busy sequence ("busy_sequence")
/// or activity ("busy_anim"); an entry with neither can never be played (HasAnimForActBusy).
pub fn parse_busy_anims(text: &str) -> Vec<BusyAnim> {
    let Ok(root) = source_assets::keyvalues::parse(text) else {
        return Vec::new();
    };
    let mut anims = Vec::new();
    for block in root.iter().flat_map(|r| r.children()) {
        let name = block.key.as_str();
        let get = |k: &str| {
            block
                .get(k)
                .and_then(|e| e.text())
                .map(str::trim)
                .filter(|v| !v.is_empty())
        };
        let (activity, sequence) = (get("busy_anim"), get("busy_sequence"));
        if activity.is_none() && sequence.is_none() {
            continue;
        }
        let time = |k: &str| get(k).and_then(|v| v.parse().ok()).unwrap_or(0.);
        anims.push(BusyAnim {
            name: name.to_owned(),
            activity: activity.unwrap_or_default().to_owned(),
            sequence: sequence.unwrap_or_default().to_owned(),
            entry_activity: get("entry_anim").unwrap_or_default().to_owned(),
            entry_sequence: get("entry_sequence").unwrap_or_default().to_owned(),
            exit_activity: get("exit_anim").unwrap_or_default().to_owned(),
            exit_sequence: get("exit_sequence").unwrap_or_default().to_owned(),
            min_time: time("min_time"),
            max_time: time("max_time"),
        });
    }
    anims
}
/// scripts/actbusy.txt through the VFS (none when it is missing).
pub fn load_busy_anims(vfs: &source_assets::vpk::Vfs) -> Vec<BusyAnim> {
    vfs.read("scripts/actbusy.txt")
        .ok()
        .flatten()
        .map(|text| parse_busy_anims(&String::from_utf8_lossy(&text)))
        .unwrap_or_default()
}
/// The busy/entry/exit sequences (and entry/exit activities) the map's hints can play,
/// lowercase, for the NPC models' clip preload.
pub fn hint_sequences(
    world: &modkit_core::World,
    anims: &[BusyAnim],
) -> std::collections::BTreeSet<String> {
    world
        .entities
        .iter()
        .filter(|e| e.class() == "info_node_hint")
        .filter_map(|e| find_busy_anim(anims, e.get("hintactivity")?.trim()))
        .flat_map(|anim| {
            [
                anim.sequence.as_str(),
                anim.entry_sequence.as_str(),
                anim.exit_sequence.as_str(),
                anim.entry_activity.as_str(),
                anim.exit_activity.as_str(),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase)
        })
        .collect()
}
/// FindBusyAnim: the first entry named like the hint's activity or sequence, or whose busy
/// activity is the hint's activity.
pub fn find_busy_anim<'a>(anims: &'a [BusyAnim], hint_activity: &str) -> Option<&'a BusyAnim> {
    anims.iter().find(|a| {
        a.name.eq_ignore_ascii_case(hint_activity)
            || (!a.activity.is_empty() && a.activity.eq_ignore_ascii_case(hint_activity))
    })
}

/// A locked hint node and its busy animation.
#[derive(Clone, Debug, Serialize)]
pub struct BusyHint {
    pub entity: usize,
    pub origin: Vec3,
    pub yaw: f32,
    pub anim: BusyAnim,
    /// A HINT_NPC_EXIT_POINT: no animation, never locked.
    pub exit: bool,
}

/// CAI_ActBusyBehavior state.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ActBusy {
    /// The ai_goal_actbusy that enabled it.
    pub goal: Option<usize>,
    pub enabled: bool,
    pub forced: bool,
    pub use_nearest: bool,
    /// The forced max time (None: NO_MAX_TIME, the animation's own times).
    pub forced_max_time: Option<f32>,
    pub busy: bool,
    pub moving_to_busy: bool,
    pub search_range: f32,
    pub next_search: f64,
    pub end_busy_at: f64,
    pub hint: Option<BusyHint>,
    /// A hint the host found for this think's selection (FindActBusyHintNode).
    #[serde(skip)]
    pub candidate: Option<BusyHint>,
    /// The hint to release (the host unlocks it).
    #[serde(skip)]
    pub released: Vec<usize>,
    /// ai_goal_actbusy outputs for the host to fire (OnNPCStartedBusy, ...).
    #[serde(skip)]
    pub outputs: Vec<&'static str>,
    /// The hint node's own outputs for the host to fire, with the hint (CAI_Hint::NPCStartedUsing
    /// and NPCStoppedUsing).
    #[serde(skip)]
    pub hint_outputs: Vec<(usize, &'static str)>,
    /// The behavior selected the current schedule.
    pub running: bool,
    /// m_bLeaving: ForceActBusyLeave.
    pub leaving: bool,
    /// ForceNPCToActBusy's named hint node: taken without a search while it is free.
    pub forced_hint: Option<usize>,
    /// The NPC reached its exit: the host removes it.
    #[serde(skip)]
    pub remove: bool,
}
impl ActBusy {
    /// Enable(goal, range, visible only).
    pub fn enable(&mut self, goal: Option<usize>, range: f32, now: f64) {
        self.release_hint();
        if goal.is_some() {
            self.goal = goal;
        }
        self.forced_hint = None;
        self.enabled = true;
        self.busy = false;
        self.moving_to_busy = false;
        self.leaving = false;
        self.next_search = now + SEARCH_TIME;
        self.end_busy_at = 0.;
        self.search_range = range;
    }
    /// ForceActBusy (no hint node, teleport, see entity or forced activity).
    pub fn force(
        &mut self,
        goal: Option<usize>,
        range: f32,
        max_time: Option<f32>,
        nearest: bool,
        npc: &mut AiNpc,
        now: f64,
    ) {
        self.enable(goal, range, now);
        self.forced = true;
        self.forced_max_time = max_time;
        self.use_nearest = nearest;
        npc.conditions.set(COND_PROVOKED);
    }
    /// ForceActBusyLeave: find an exit node and leave. Enable(NULL) keeps any earlier goal.
    pub fn force_leave(&mut self, range: f32, npc: &mut AiNpc, now: f64) {
        self.enable(None, range, now);
        self.forced = true;
        self.leaving = true;
        npc.conditions.set(COND_PROVOKED);
    }
    /// SelectScheduleForLeaving.
    fn select_leaving(&mut self, origin: Vec3) -> &'static str {
        if self.hint.as_ref().is_some_and(|h| !h.exit) {
            self.release_hint();
        }
        if self.hint.is_none() {
            self.hint = self.candidate.take();
        }
        let Some(exit) = &self.hint else {
            return "SCHED_IDLE_STAND";
        };
        if exit.origin.distance(origin) < EXIT_REACHED_DISTANCE {
            self.remove = true;
            self.outputs.push("OnNPCLeft");
            return "SCHED_IDLE_STAND";
        }
        "SCHED_ACTBUSY_LEAVE"
    }
    /// Disable.
    pub fn disable(&mut self, npc: &mut AiNpc, now: f64) {
        if self.enabled {
            npc.conditions.set(COND_PROVOKED);
        }
        self.stop_busying(npc, now);
        self.enabled = false;
    }
    /// StopBusying.
    pub fn stop_busying(&mut self, npc: &mut AiNpc, now: f64) {
        if self.busy || self.moving_to_busy {
            npc.conditions.set(COND_PROVOKED);
        }
        self.end_busy_at = now;
        self.forced = false;
        self.use_nearest = false;
        self.moving_to_busy = false;
        self.leaving = false;
    }
    /// EndScheduleSelection's NotifyBusyEnding, when the behavior stops being the one that
    /// selects: the hint is unlocked and dropped (a failed path or a missed hint must not keep
    /// it), a busy NPC stops being busy, and the next search waits 10-20 s. `was_running` and
    /// `running` are the host's flag before and after this selection.
    pub fn end_selection(&mut self, was_running: bool, running: bool, ctx: &Context) {
        if !was_running || running {
            return;
        }
        let was_moving = std::mem::take(&mut self.moving_to_busy);
        if let Some(hint) = self.hint.as_ref().filter(|_| self.busy || was_moving) {
            self.hint_outputs.push((hint.entity, "OnNPCStoppedUsing"));
        }
        self.release_hint();
        if std::mem::take(&mut self.busy) {
            self.outputs.push("OnNPCFinishedBusy");
        }
        self.end_busy_at = 0.;
        self.next_search = ctx.now + SEARCH_TIME * (1. + f64::from(ctx.random));
    }
    fn release_hint(&mut self) {
        if let Some(hint) = self.hint.take() {
            self.released.push(hint.entity);
        }
    }
    /// Whether the host should look for a hint this think.
    pub fn wants_hint(&self, now: f64) -> bool {
        self.enabled && !self.busy && self.hint.is_none() && (self.forced || self.next_search < now)
    }
    /// IsCurScheduleOverridable (non-combat): idle stand or no schedule.
    fn overridable(npc: &AiNpc) -> bool {
        matches!(npc.schedule.as_deref(), None | Some("SCHED_IDLE_STAND"))
    }
    /// CanSelectSchedule.
    pub fn can_select(&self, npc: &AiNpc, now: f64) -> bool {
        if self.busy || self.forced {
            return true;
        }
        self.enabled && Self::overridable(npc) && self.next_search < now
    }
    /// SelectSchedule. `base` is the NPC's own selection; actbusy acts only when it would
    /// idle (or when forced). None: keep the base schedule.
    pub fn select(&mut self, npc: &mut AiNpc, ctx: &Context, base: &str) -> Option<&'static str> {
        if !self.forced && base != "SCHED_IDLE_STAND" {
            if self.busy {
                return Some("SCHED_ACTBUSY_STOP_BUSYING");
            }
            return None;
        }
        if self.leaving {
            return Some(self.select_leaving(ctx.origin));
        }
        if !self.enabled {
            return Some("SCHED_ACTBUSY_STOP_BUSYING");
        }
        if self.busy {
            if self.end_busy_at > 0. && ctx.now >= self.end_busy_at {
                self.stop_busying(npc, ctx.now);
                return Some("SCHED_ACTBUSY_STOP_BUSYING");
            }
            return Some("SCHED_ACTBUSY_BUSY");
        }
        // SelectScheduleWhileNotBusy.
        if self.forced || self.next_search < ctx.now {
            self.next_search = if self.forced {
                ctx.now + 2.
            } else {
                ctx.now + SEARCH_TIME * (1. + f64::from(ctx.random))
            };
            if self.hint.is_none() {
                self.hint = self.candidate.take();
            }
            if self.hint.is_some() {
                self.moving_to_busy = true;
                return Some("SCHED_ACTBUSY_START_BUSYING");
            }
        }
        None
    }
}
impl ActBusy {
    fn start_entry_task(
        &mut self,
        npc: &mut AiNpc,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> TaskStatus {
        let Some(hint) = &self.hint else {
            return TaskStatus::Failed;
        };
        if self.moving_to_busy && hint.origin.truncate().distance(ctx.origin.truncate()) > 16. {
            self.end_busy_at = ctx.now;
            return TaskStatus::Failed;
        }
        self.moving_to_busy = false;
        if let Some(label) = hint.anim.entry_label().map(str::to_owned) {
            if motor.try_set_activity(&label) {
                npc.activity = label;
                return TaskStatus::Running;
            }
        }
        TaskStatus::Complete
    }
    fn start_busy_anim_task(
        &mut self,
        npc: &mut AiNpc,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> TaskStatus {
        if !self.enabled {
            return TaskStatus::Complete;
        }
        let Some(hint) = &self.hint else {
            return TaskStatus::Failed;
        };
        if self.moving_to_busy && hint.origin.truncate().distance(ctx.origin.truncate()) > 16. {
            self.end_busy_at = ctx.now;
            return TaskStatus::Failed;
        }
        self.moving_to_busy = false;
        if !self.busy {
            self.busy = true;
            self.hint_outputs.push((hint.entity, "OnNPCStartedUsing"));
            self.outputs.push("OnNPCStartedBusy");
            let (mut min, mut max) = (hint.anim.min_time, hint.anim.max_time);
            if self.forced {
                if let Some(forced) = self.forced_max_time {
                    max = forced;
                    if max > 0. && max < min {
                        min = max;
                    }
                }
            }
            self.end_busy_at = if max <= 0. {
                0.
            } else {
                ctx.now + f64::from(min + (max - min) * ctx.random)
            };
        }
        npc.activity = hint.anim.busy_label().to_owned();
        motor.set_activity(hint.anim.busy_label());
        self.forced = false;
        self.use_nearest = false;
        TaskStatus::Running
    }
    fn start_exit_task(&mut self, npc: &mut AiNpc, motor: &mut dyn Motor) -> TaskStatus {
        let exit_label = self
            .hint
            .as_ref()
            .and_then(|h| h.anim.exit_label())
            .map(str::to_owned);
        if let Some(label) = exit_label {
            if motor.try_set_activity(&label) {
                npc.activity = label;
                return TaskStatus::Running;
            }
        }
        self.finish_exit();
        TaskStatus::Complete
    }
    fn finish_exit(&mut self) {
        if self.busy {
            self.outputs.push("OnNPCFinishedBusy");
            if let Some(hint) = &self.hint {
                self.hint_outputs.push((hint.entity, "OnNPCStoppedUsing"));
            }
        }
        self.busy = false;
        self.release_hint();
    }
}
impl Behavior for ActBusy {
    fn start_task(
        &mut self,
        npc: &mut AiNpc,
        task: &str,
        arg: &TaskArg,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        let _ = arg;
        Some(match task {
            "TASK_ACTBUSY_GET_PATH_TO_ACTBUSY" => match &self.hint {
                Some(hint) if motor.path_to(hint.origin, false) => TaskStatus::Complete,
                _ => TaskStatus::Failed,
            },
            "TASK_ACTBUSY_WALK_PATH_TO_BUSY" => {
                npc.activity = "ACT_WALK".into();
                motor.set_activity("ACT_WALK");
                TaskStatus::Complete
            }
            "TASK_FACE_HINTNODE" => match &self.hint {
                Some(hint) => {
                    if motor.face(Goal::Yaw(hint.yaw)) {
                        TaskStatus::Complete
                    } else {
                        npc.set_turn_activity(motor);
                        TaskStatus::Running
                    }
                }
                None => TaskStatus::Failed,
            },
            "TASK_ACTBUSY_VERIFY_EXIT" => TaskStatus::Complete,
            "TASK_ACTBUSY_PLAY_ENTRY" => self.start_entry_task(npc, ctx, motor),
            "TASK_ACTBUSY_PLAY_BUSY_ANIM" => self.start_busy_anim_task(npc, ctx, motor),
            "TASK_ACTBUSY_PLAY_EXIT" => self.start_exit_task(npc, motor),
            _ => return None,
        })
    }
    fn run_task(
        &mut self,
        _npc: &mut AiNpc,
        task: &str,
        _arg: &TaskArg,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        match task {
            "TASK_FACE_HINTNODE" => Some(match &self.hint {
                Some(hint) if motor.face(Goal::Yaw(hint.yaw)) => TaskStatus::Complete,
                Some(_) => TaskStatus::Running,
                None => TaskStatus::Failed,
            }),
            "TASK_ACTBUSY_PLAY_ENTRY" => Some(if motor.activity_finished() {
                motor.auto_movement(true);
                TaskStatus::Complete
            } else {
                motor.auto_movement(false);
                TaskStatus::Running
            }),
            "TASK_ACTBUSY_PLAY_BUSY_ANIM" => Some(
                if !self.enabled || self.end_busy_at > 0. && ctx.now >= self.end_busy_at {
                    TaskStatus::Complete
                } else {
                    motor.auto_movement(false);
                    TaskStatus::Running
                },
            ),
            "TASK_ACTBUSY_PLAY_EXIT" => Some(if motor.activity_finished() {
                motor.auto_movement(true);
                self.finish_exit();
                TaskStatus::Complete
            } else {
                motor.auto_movement(false);
                TaskStatus::Running
            }),
            _ => None,
        }
    }
}

/// CAI_HintManager::FindHint(npc, HINT_WORLD_WORK_POSITION, USE_GROUP | RANDOM or
/// NEAREST, range): the hints of the NPC's hint group (exact match) that are enabled,
/// unlocked, within range and allow the NPC's state (1 idle .. 3 combat).
pub struct HintCandidate {
    pub entity: usize,
    pub origin: Vec3,
    pub yaw: f32,
    pub hint_type: i32,
    pub group: String,
    pub activity: String,
    pub disabled: bool,
    pub min_state: i32,
    pub max_state: i32,
}
impl HintCandidate {
    fn usable(&self, kind: i32, group: &str, state: i32) -> bool {
        self.hint_type == kind
            && !self.disabled
            && self.group.eq_ignore_ascii_case(group)
            && (self.min_state == 0 || state >= self.min_state)
            && (self.max_state == 0 || state <= self.max_state)
    }
}
/// SelectScheduleForLeaving's FindHintRandom: any enabled exit point at any range, whatever its
/// hint group (the search asks for a group match but never names the group).
pub fn find_exit_hint(hints: &[HintCandidate], state: i32, random: f32) -> Option<BusyHint> {
    let exits: Vec<&HintCandidate> = hints
        .iter()
        .filter(|h| h.usable(HINT_NPC_EXIT_POINT, &h.group, state))
        .collect();
    let index = (random * exits.len() as f32) as usize;
    let pick = exits.get(index.min(exits.len().saturating_sub(1)))?;
    Some(BusyHint {
        entity: pick.entity,
        origin: pick.origin,
        yaw: pick.yaw,
        anim: BusyAnim::default(),
        exit: true,
    })
}
/// ForceActBusy's named hint: the hint `entity` with its busy animation, whatever its group,
/// range or state.
pub fn named_hint(hints: &[HintCandidate], anims: &[BusyAnim], entity: usize) -> Option<BusyHint> {
    let hint = hints.iter().find(|h| h.entity == entity)?;
    Some(BusyHint {
        entity,
        origin: hint.origin,
        yaw: hint.yaw,
        anim: find_busy_anim(anims, &hint.activity)?.clone(),
        exit: false,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn find_hint(
    hints: &[HintCandidate],
    anims: &[BusyAnim],
    group: &str,
    origin: Vec3,
    range: f32,
    state: i32,
    locked: impl Fn(usize) -> bool,
    nearest: bool,
    random: f32,
) -> Option<BusyHint> {
    let valid: Vec<(&HintCandidate, &BusyAnim)> = hints
        .iter()
        .filter(|h| {
            h.usable(HINT_WORLD_WORK_POSITION, group, state)
                && h.origin.distance(origin) <= range
                && !locked(h.entity)
        })
        .filter_map(|h| Some((h, find_busy_anim(anims, &h.activity)?)))
        .collect();
    let pick = if nearest {
        valid.iter().min_by(|a, b| {
            a.0.origin
                .distance_squared(origin)
                .total_cmp(&b.0.origin.distance_squared(origin))
        })
    } else if valid.is_empty() {
        None
    } else {
        valid.get(((random * valid.len() as f32) as usize).min(valid.len() - 1))
    }?;
    Some(BusyHint {
        entity: pick.0.entity,
        origin: pick.0.origin,
        yaw: pick.0.yaw,
        anim: pick.1.clone(),
        exit: false,
    })
}

#[cfg(test)]
mod tests {
    use super::super::schedule::tests::FakeMotor;
    use super::*;

    fn stand() -> Vec<BusyAnim> {
        parse_busy_anims(
            "\"ActBusy.txt\" { \"ACT_BUSY_STAND\" { \"busy_anim\" \"ACT_BUSY_STAND\" \
             \"min_time\" \"10.0\" \"max_time\" \"20.0\" \"interrupts\" \"BA_INT_DANGER\" } \
             \"seq_only\" { \"busy_sequence\" \"x\" } }",
        )
    }
    fn hints() -> Vec<HintCandidate> {
        [(-3876., -1008.), (-4000., -1536.), (-4064., -1968.)]
            .into_iter()
            .enumerate()
            .map(|(i, (x, y))| HintCandidate {
                entity: 824 + i,
                origin: Vec3::new(x, y, 72.),
                yaw: 284.,
                hint_type: 12,
                group: "terminal_cop_nodes".into(),
                activity: "ACT_BUSY_STAND".into(),
                disabled: false,
                min_state: 1,
                max_state: 3,
            })
            .collect()
    }

    #[test]
    fn a_named_hint_is_taken_whatever_its_group_and_range() {
        // CAI_ActBusyGoal::InputForceNPCToActBusy with a hint node name: no search.
        let (anims, h) = (stand(), hints());
        let hint = named_hint(&h, &anims, 826).expect("named hint");
        assert_eq!((hint.entity, hint.origin.y), (826, -1968.));
        assert!(named_hint(&h, &anims, 9).is_none());
        let mut busy = ActBusy {
            forced_hint: Some(826),
            ..Default::default()
        };
        busy.enable(None, 100., 0.);
        assert_eq!(busy.forced_hint, None);
    }

    #[test]
    fn busy_anims_and_hint_search() {
        let anims = stand();
        assert_eq!(anims.len(), 2);
        assert_eq!(anims[0].max_time, 20.);
        // A sequence-only entry (d1_trainstation_01's LineIdle01 hints) is found by its name
        // and plays its sequence; an activity entry plays its activity.
        let seq = find_busy_anim(&anims, "SEQ_ONLY").expect("sequence entry");
        assert_eq!((seq.busy_label(), seq.activity.as_str()), ("x", ""));
        assert_eq!(anims[0].busy_label(), "ACT_BUSY_STAND");
        assert!(find_busy_anim(&anims, "").is_none());
        // Hints naming the sequence entry preload its clip; activity hints need none.
        let hint = |activity: &str| modkit_core::Entity {
            properties: vec![
                ("classname".into(), "info_node_hint".into()),
                ("hintactivity".into(), activity.into()),
            ],
        };
        let world = modkit_core::World {
            entities: vec![hint("seq_only"), hint("ACT_BUSY_STAND")],
            ..Default::default()
        };
        assert_eq!(hint_sequences(&world, &anims), ["x".to_string()].into());
        let origin = Vec3::new(-3740., -932., 72.);
        let h = hints();
        // Nearest picks the closest; random spreads over the three; locks and groups apply.
        let near = find_hint(
            &h,
            &anims,
            "terminal_cop_nodes",
            origin,
            9999.,
            2,
            |_| false,
            true,
            0.9,
        );
        assert_eq!(near.unwrap().entity, 824);
        let far = find_hint(
            &h,
            &anims,
            "terminal_cop_nodes",
            origin,
            9999.,
            2,
            |_| false,
            false,
            0.9,
        );
        assert_eq!(far.unwrap().entity, 826);
        let unlocked = find_hint(
            &h,
            &anims,
            "terminal_cop_nodes",
            origin,
            9999.,
            2,
            |e| e != 825,
            false,
            0.,
        );
        assert_eq!(unlocked.unwrap().entity, 825);
        assert!(find_hint(&h, &anims, "", origin, 9999., 2, |_| false, false, 0.).is_none());
        assert!(find_hint(
            &h,
            &anims,
            "terminal_cop_nodes",
            origin,
            100.,
            2,
            |_| false,
            false,
            0.
        )
        .is_none());
    }

    #[test]
    fn a_forced_leave_walks_to_an_exit_point_and_asks_for_removal() {
        let mut exits = hints();
        exits[0].hint_type = HINT_NPC_EXIT_POINT;
        exits[1].hint_type = HINT_NPC_EXIT_POINT;
        exits[1].disabled = true;
        let mut npc = AiNpc::new(0);
        let mut a = ActBusy {
            goal: Some(7),
            ..Default::default()
        };
        a.force_leave(9999., &mut npc, 0.);
        let at = |origin: Vec3| Context {
            origin,
            ..Default::default()
        };
        // Nowhere to go yet: it stands, and keeps asking.
        assert_eq!(
            a.select(&mut npc, &at(Vec3::ZERO), ""),
            Some("SCHED_IDLE_STAND")
        );
        assert!(a.wants_hint(0.));
        a.candidate = find_exit_hint(&exits, 1, 0.9);
        let exit = a.candidate.clone().unwrap();
        assert_eq!((exit.entity, exit.exit), (824, true));
        assert_eq!(
            a.select(&mut npc, &at(Vec3::ZERO), ""),
            Some("SCHED_ACTBUSY_LEAVE")
        );
        assert!(!a.remove);
        // Whatever the base schedule, it keeps walking until 64 units from the exit.
        let near = exit.origin + Vec3::X * 63.;
        assert_eq!(
            a.select(&mut npc, &at(near), "SCHED_CHASE_ENEMY"),
            Some("SCHED_IDLE_STAND")
        );
        assert!(a.remove);
        assert_eq!(a.outputs, vec!["OnNPCLeft"]);
        // The hints' groups do not matter; a disabled exit does.
        exits[0].disabled = true;
        assert!(find_exit_hint(&exits, 1, 0.).is_none());
    }

    #[test]
    fn forced_actbusy_walks_faces_and_busies() {
        let mut s = Schedules::default();
        add_schedules(&mut s);
        let anims = stand();
        let mut npc = AiNpc::new(0);
        let mut a = ActBusy::default();
        let ctx = |now: f64| Context {
            now,
            random: 0.5,
            origin: Vec3::new(-3876., -1008., 72.),
            ..Default::default()
        };
        a.force(Some(823), 9999., None, false, &mut npc, 0.);
        assert!(a.can_select(&npc, 0.));
        a.candidate = find_hint(
            &hints(),
            &anims,
            "terminal_cop_nodes",
            Vec3::ZERO,
            1e5,
            1,
            |_| false,
            true,
            0.,
        );
        assert_eq!(
            a.select(&mut npc, &ctx(0.), "SCHED_IDLE_STAND"),
            Some("SCHED_ACTBUSY_START_BUSYING")
        );
        let mut m = FakeMotor::default();
        npc.schedule = Some("SCHED_ACTBUSY_BUSY".into());
        assert_eq!(
            a.start_task(
                &mut npc,
                "TASK_ACTBUSY_PLAY_BUSY_ANIM",
                &TaskArg::Number(0.),
                &ctx(1.),
                &mut m
            ),
            Some(TaskStatus::Running)
        );
        assert!(a.busy && !a.forced);
        // ACT_BUSY_STAND: 10-20 s (random 0.5: 15 s).
        assert!((a.end_busy_at - 16.).abs() < 1e-6);
        assert_eq!(a.outputs, vec!["OnNPCStartedBusy"]);
        let hint = a.hint.as_ref().unwrap().entity;
        assert_eq!(a.hint_outputs, vec![(hint, "OnNPCStartedUsing")]);
        assert_eq!(
            a.select(&mut npc, &ctx(5.), "SCHED_IDLE_STAND"),
            Some("SCHED_ACTBUSY_BUSY")
        );
        assert_eq!(
            a.select(&mut npc, &ctx(16.5), "SCHED_IDLE_STAND"),
            Some("SCHED_ACTBUSY_STOP_BUSYING")
        );
        a.start_task(
            &mut npc,
            "TASK_ACTBUSY_PLAY_EXIT",
            &TaskArg::Number(0.),
            &ctx(16.6),
            &mut m,
        );
        assert!(!a.busy && a.hint.is_none());
        assert_eq!(a.released, vec![824]);
        // The next search waits for the search time set at the forced selection (now + 2).
        assert!(a.wants_hint(16.7));
        // A base schedule other than idle (e.g. combat) leaves actbusy alone.
        assert_eq!(a.select(&mut npc, &ctx(17.), "SCHED_CHASE_ENEMY"), None);
    }

    fn search_ctx(now: f64) -> Context {
        Context {
            now,
            random: 0.5,
            ..Default::default()
        }
    }
    /// The behavior took `hints()[index]` for this search.
    fn offer(a: &mut ActBusy, index: usize) {
        a.candidate = named_hint(&hints(), &stand(), 824 + index);
    }

    #[test]
    fn a_failed_path_drops_the_hint_when_actbusy_stops_selecting() {
        // The post-finale rebel: its hint is out of reach, TASK_ACTBUSY_GET_PATH_TO_ACTBUSY
        // fails and SCHED_FAIL runs. The next selection does not choose actbusy (SCHED_FAIL
        // is not overridable), so EndScheduleSelection -> NotifyBusyEnding unlocks the hint;
        // the search after 10-20 s may take another one instead of retrying it forever.
        let mut npc = AiNpc::new(0);
        let mut a = ActBusy::default();
        a.enable(Some(9), 9999., 0.);
        offer(&mut a, 2);
        assert!(a.can_select(&npc, 11.));
        assert_eq!(
            a.select(&mut npc, &search_ctx(11.), "SCHED_IDLE_STAND"),
            Some("SCHED_ACTBUSY_START_BUSYING")
        );
        let mut m = FakeMotor {
            no_route: true,
            ..Default::default()
        };
        let path = a.start_task(
            &mut npc,
            "TASK_ACTBUSY_GET_PATH_TO_ACTBUSY",
            &TaskArg::Number(0.),
            &search_ctx(11.),
            &mut m,
        );
        assert_eq!(path, Some(TaskStatus::Failed));
        npc.schedule = Some("SCHED_FAIL".into());
        assert!(!a.can_select(&npc, 13.));
        // Still the running behavior: nothing changes.
        a.end_selection(true, true, &search_ctx(13.));
        assert_eq!(a.hint.as_ref().map(|h| h.entity), Some(826));
        a.end_selection(true, false, &search_ctx(13.));
        assert!(a.hint.is_none() && !a.busy && !a.moving_to_busy);
        assert_eq!(a.released, vec![826]);
        assert_eq!(a.hint_outputs, vec![(826, "OnNPCStoppedUsing")]);
        assert!(a.outputs.is_empty(), "{:?}", a.outputs);
        // ai_actbusy_search_time 10: RandomFloat(10, 20), 15 with the draw 0.5.
        assert!((a.next_search - 28.).abs() < 1e-9);
        assert!(!a.wants_hint(27.) && a.wants_hint(28.5));
        npc.schedule = Some("SCHED_IDLE_STAND".into());
        offer(&mut a, 0);
        assert_eq!(
            a.select(&mut npc, &search_ctx(28.5), "SCHED_IDLE_STAND"),
            Some("SCHED_ACTBUSY_START_BUSYING")
        );
        assert_eq!(a.hint.as_ref().map(|h| h.entity), Some(824));
    }

    #[test]
    fn leaving_selection_while_busy_finishes_busy_once() {
        let mut npc = AiNpc::new(0);
        let mut a = ActBusy::default();
        a.enable(Some(9), 9999., 0.);
        offer(&mut a, 1);
        a.select(&mut npc, &search_ctx(11.), "SCHED_IDLE_STAND");
        a.moving_to_busy = false;
        a.busy = true;
        a.end_selection(true, false, &search_ctx(12.));
        assert!(!a.busy && a.hint.is_none());
        assert_eq!(a.outputs, vec!["OnNPCFinishedBusy"]);
        assert_eq!(a.hint_outputs, vec![(825, "OnNPCStoppedUsing")]);
        // After its exit animation released everything, ending adds no outputs.
        a.outputs.clear();
        a.hint_outputs.clear();
        a.end_selection(true, false, &search_ctx(30.));
        assert!(a.outputs.is_empty() && a.hint_outputs.is_empty() && a.released == vec![825]);
    }

    #[test]
    fn alert_npcs_wait_for_idle_before_acting_busy() {
        // CAI_ActBusyBehavior::SelectSchedule acts only when the base selection is
        // SCHED_IDLE_STAND (unless forced); an alert NPC's SCHED_ALERT_STAND runs its 20 s
        // wait and suggests idle first. A busy NPC whose base turns alert stops busying.
        let mut npc = AiNpc::new(0);
        let mut a = ActBusy::default();
        a.enable(Some(9), 9999., 0.);
        offer(&mut a, 0);
        assert_eq!(
            a.select(&mut npc, &search_ctx(11.), "SCHED_ALERT_STAND"),
            None
        );
        npc.schedule = Some("SCHED_ALERT_STAND".into());
        assert!(!a.can_select(&npc, 11.));
        a.busy = true;
        assert_eq!(
            a.select(&mut npc, &search_ctx(12.), "SCHED_ALERT_STAND"),
            Some("SCHED_ACTBUSY_STOP_BUSYING")
        );
    }

    #[derive(Default)]
    struct EntryExitMotor {
        finished: bool,
        tried: Vec<String>,
        auto_moves: Vec<bool>,
    }
    impl Motor for EntryExitMotor {
        fn set_activity(&mut self, _activity: &str) {}
        fn try_set_activity(&mut self, activity: &str) -> bool {
            self.tried.push(activity.to_owned());
            true
        }
        fn auto_movement(&mut self, finish: bool) -> bool {
            self.auto_moves.push(finish);
            true
        }
        fn activity_finished(&self) -> bool {
            self.finished
        }
        fn stop_moving(&mut self) -> bool {
            true
        }
        fn face(&mut self, _goal: Goal) -> bool {
            true
        }
        fn path_to(&mut self, _goal: Vec3, _run: bool) -> bool {
            true
        }
        fn movement(&self) -> super::super::schedule::MoveStatus {
            super::super::schedule::MoveStatus::Arrived
        }
    }

    #[test]
    fn entry_and_exit_anims_parse_preload_and_drive_auto_movement() {
        let anims = parse_busy_anims(
            "\"ActBusy.txt\" { \"sit_bench\" { \
             \"entry_anim\" \"ACT_BUSY_SIT_CHAIR_ENTRY\" \
             \"entry_sequence\" \"enter_bench\" \
             \"busy_anim\" \"ACT_BUSY_SIT_CHAIR\" \
             \"busy_sequence\" \"sit_idle\" \
             \"exit_anim\" \"ACT_BUSY_SIT_CHAIR_EXIT\" \
             \"exit_sequence\" \"exit_bench\" \
             \"min_time\" \"5.0\" \"max_time\" \"5.0\" } }",
        );
        assert_eq!(anims.len(), 1);
        assert_eq!(anims[0].entry_label(), Some("enter_bench"));
        assert_eq!(anims[0].busy_label(), "sit_idle");
        assert_eq!(anims[0].exit_label(), Some("exit_bench"));
        let world = modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "info_node_hint".into()),
                    ("hintactivity".into(), "sit_bench".into()),
                ],
            }],
            ..Default::default()
        };
        assert_eq!(
            hint_sequences(&world, &anims),
            [
                "act_busy_sit_chair_entry",
                "act_busy_sit_chair_exit",
                "enter_bench",
                "exit_bench",
                "sit_idle",
            ]
            .into_iter()
            .map(String::from)
            .collect()
        );
        let hint_origin = Vec3::new(-2237., -1472., 19.);
        let mut a = ActBusy {
            enabled: true,
            moving_to_busy: true,
            hint: Some(BusyHint {
                entity: 10,
                origin: hint_origin,
                yaw: 180.,
                anim: anims[0].clone(),
                exit: false,
            }),
            ..Default::default()
        };
        let ctx_at = |now, origin| Context {
            now,
            origin,
            ..Default::default()
        };
        let mut npc = AiNpc::new(1);
        let mut motor = EntryExitMotor::default();
        assert_eq!(
            a.start_task(
                &mut npc,
                "TASK_ACTBUSY_PLAY_ENTRY",
                &TaskArg::Number(0.),
                &ctx_at(1., hint_origin),
                &mut motor
            ),
            Some(TaskStatus::Running)
        );
        assert!(!a.moving_to_busy);
        assert_eq!(
            a.run_task(
                &mut npc,
                "TASK_ACTBUSY_PLAY_ENTRY",
                &TaskArg::Number(0.),
                &ctx_at(1.5, hint_origin),
                &mut motor
            ),
            Some(TaskStatus::Running)
        );
        motor.finished = true;
        assert_eq!(
            a.run_task(
                &mut npc,
                "TASK_ACTBUSY_PLAY_ENTRY",
                &TaskArg::Number(0.),
                &ctx_at(2., hint_origin),
                &mut motor
            ),
            Some(TaskStatus::Complete)
        );
        // Entry moved the NPC > 16 units onto the bench; PLAY_BUSY_ANIM must still succeed.
        let seated_origin = hint_origin + Vec3::X * 24.69;
        assert_eq!(
            a.start_task(
                &mut npc,
                "TASK_ACTBUSY_PLAY_BUSY_ANIM",
                &TaskArg::Number(0.),
                &ctx_at(2., seated_origin),
                &mut motor
            ),
            Some(TaskStatus::Running)
        );
        assert!(a.busy);
        motor.finished = false;
        assert_eq!(
            a.start_task(
                &mut npc,
                "TASK_ACTBUSY_PLAY_EXIT",
                &TaskArg::Number(0.),
                &ctx_at(8., seated_origin),
                &mut motor
            ),
            Some(TaskStatus::Running)
        );
        assert!(a.busy);
        motor.finished = true;
        assert_eq!(
            a.run_task(
                &mut npc,
                "TASK_ACTBUSY_PLAY_EXIT",
                &TaskArg::Number(0.),
                &ctx_at(9., hint_origin),
                &mut motor
            ),
            Some(TaskStatus::Complete)
        );
        assert!(!a.busy && a.hint.is_none());
        assert_eq!(a.released, vec![10]);
        assert_eq!(
            a.hint_outputs,
            [(10, "OnNPCStartedUsing"), (10, "OnNPCStoppedUsing")]
        );
        assert_eq!(motor.tried, vec!["enter_bench", "exit_bench"]);
        assert_eq!(motor.auto_moves, vec![false, true, true]);
    }
}
