//! The declarative plan: session settings and an objective graph of tasks and parallel groups.
use serde::{Deserialize, Serialize};

/// Largest plan file `objectives load` reads.
pub const MAX_PLAN_BYTES: u64 = 256 * 1024;
const MAX_NODES: usize = 256;
const MAX_TASKS: usize = 1024;
const MAX_GROUP_DEPTH: usize = 16;
const MAX_CONDITION_DEPTH: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartMode {
    /// The first live gameplay frame.
    #[default]
    OnGameplay,
    /// Once `--profile` stage samples record (after their warm-up); like `OnGameplay` when no
    /// profiler runs.
    AfterProfileWarmup,
    /// Only `objectives start`.
    Manual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnFinish {
    #[default]
    KeepOpen,
    /// Finish the trace file so it stops growing; the game stays open.
    FinishTrace,
    /// Quit cleanly, which writes the report and finishes the trace.
    AutoExit,
}

/// What a missed deadline or a `fail_if` does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    /// Close it and unlock what waits for it.
    #[default]
    Advance,
    /// End the session.
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectileKind {
    /// SMG grenades, frags and bug bait.
    Grenade,
    Bolt,
    Missile,
    Ball,
}

/// A predicate over the world snapshot, composable with `all`, `any` and `not`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    /// An omitted leaf condition waits for explicit navigation.
    #[serde(skip)]
    Manual,
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Not(Box<Condition>),
    /// The eye within `radius` units of `pos`, or inside the world box `mins`..`maxs` (one form
    /// or the other); `yaw`/`pitch` (Source degrees) within `angle_tol`.
    Reach {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pos: Option<[f32; 3]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        radius: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mins: Option<[f32; 3]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        maxs: Option<[f32; 3]>,
        #[serde(default)]
        yaw: Option<f32>,
        #[serde(default)]
        pitch: Option<f32>,
        #[serde(default = "default_angle_tol")]
        angle_tol: f32,
    },
    /// `seconds` of objective time, while `while` holds (always without it); a break resets it.
    Hold {
        seconds: f64,
        #[serde(default, rename = "while")]
        during: Option<Box<Condition>>,
    },
    /// The flashlight in state `on`; `require_change` needs the other state seen since the task
    /// unlocked, so an already-on flashlight does not complete a toggle task.
    Flashlight {
        on: bool,
        #[serde(default)]
        require_change: bool,
    },
    WeaponEquipped {
        class: String,
    },
    LoadoutOwned {
        min_count: usize,
    },
    /// Player rounds fired since the task unlocked.
    ShotsFired {
        count: u64,
    },
    /// Projectiles launched since the task unlocked: the player's only unless `by_player` is false.
    ProjectileSpawned {
        count: u64,
        #[serde(default)]
        kind: Option<ProjectileKind>,
        #[serde(default = "yes")]
        by_player: bool,
    },
    /// Prop break gibs since the task unlocked.
    GibsCreated {
        count: u64,
    },
    /// First collisions of gravity gun launches since the task unlocked.
    LaunchImpact {
        count: u64,
    },
    /// Runtime entities created since the task unlocked, optionally of one class.
    EntitySpawned {
        count: u64,
        #[serde(default)]
        classname: Option<String>,
    },
    /// An entity (by `targetname` or map `entity` id) moved `min_dist` units or turned
    /// `min_angle` degrees from its pose when the task unlocked; either threshold suffices.
    EntityMoved {
        #[serde(default)]
        targetname: Option<String>,
        #[serde(default)]
        entity: Option<usize>,
        #[serde(default)]
        min_dist: Option<f32>,
        #[serde(default)]
        min_angle: Option<f32>,
    },
    /// Player bullet or melee kills since the task unlocked, optionally filtered by victim
    /// `classname` and `weapon`.
    Kills {
        count: u64,
        #[serde(default)]
        classname: Option<String>,
        #[serde(default)]
        weapon: Option<String>,
    },
    /// An NPC killed by another named entity's damage. `!player` matches the player.
    EntityKilledBy {
        targetname: String,
        attacker_targetname: String,
    },
    /// Living entities (optionally of one `classname`) currently in the world.
    EntitiesAlive {
        #[serde(default)]
        classname: Option<String>,
        /// Only entities with this targetname (case-insensitive), e.g. one named boss.
        #[serde(default)]
        targetname: Option<String>,
        #[serde(default)]
        min: Option<usize>,
        #[serde(default)]
        max: Option<usize>,
        /// For `max`: require seeing strictly more than `max` alive at least once since unlock.
        #[serde(default)]
        require_seen: bool,
    },
    /// A remain (gib) of an entity of `parent_classname` that the player carried (by hand or
    /// gravity gun) since unlock, then let go, now inside the world box `mins`..`maxs`.
    Deliver {
        parent_classname: String,
        mins: [f32; 3],
        maxs: [f32; 3],
        /// Distinct remains to deliver; each counts once, even if it is picked up again.
        #[serde(default = "one_remain")]
        count: u64,
    },
    /// In a delivery task's fail_if, the live undelivered supply cannot cover the remainder.
    DeliveryShortfall,
    /// Triggers when the HUD's rolling 1 s FPS is positive and strictly below `max_fps`; composes
    /// with `Hold` (`while`) to catch sustained frame-rate dips.
    FpsBelow {
        max_fps: f64,
    },
    /// Mutually exclusive ways to complete the task; only as a task's whole condition. The
    /// first case in list order met on the completing frame is credited.
    OneOf(Vec<Case>),
}

/// One way to complete a `one_of` task.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    /// Raw text or an installed `#token`, with `%command%` keys.
    #[serde(rename = "title")]
    pub label: String,
    pub condition: Condition,
    /// Console lines run after the task's own `on_complete` when this case completes it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_complete: Vec<String>,
}
fn manual() -> Condition {
    Condition::Manual
}
fn is_manual(condition: &Condition) -> bool {
    matches!(condition, Condition::Manual)
}
fn one_remain() -> u64 {
    1
}
fn default_angle_tol() -> f32 {
    15.
}
fn yes() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: String,
    /// Raw text, an installed `#token`, with `%command%` keys.
    #[serde(rename = "title")]
    pub label: String,
    /// Optional text following a progress value in the console status.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress_label: Option<String>,
    /// Map to load before unlocking this node (sequential/root nodes only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<String>,
    /// Reload even if the requested gameplay map is already installed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub map_force_reload: bool,
    /// Never blocks its group (unless `min_completed` needs it) and is not required.
    #[serde(default)]
    pub optional: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_start: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_complete: Vec<String>,
    /// Console lines run when the task fails (`on_fail` says what happens next).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_failed: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_timed_out: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_dropped: Vec<String>,
    #[serde(default = "manual", skip_serializing_if = "is_manual")]
    pub condition: Condition,
    /// Credit a condition already met at unlock without starting or displaying the task.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub complete_if_met_on_unlock: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail_if: Option<Box<Condition>>,
    /// Objective seconds from unlocking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_s: Option<f64>,
    #[serde(default)]
    pub on_timeout: Policy,
    #[serde(default)]
    pub on_fail: Policy,
}

/// Tasks that share one numbered step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    /// The group's node id.
    #[serde(rename = "id")]
    pub group: String,
    #[serde(rename = "title")]
    pub label: String,
    #[serde(skip)]
    pub tasks: Vec<Node>,
    /// Never blocks the parent unless its `min_completed` needs it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// Map to load before unlocking this node (sequential/root nodes only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<String>,
    /// Reload even if the requested gameplay map is already installed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub map_force_reload: bool,
    /// Unlock one child at a time in list order. An unsuccessful child ends the sequence.
    #[serde(skip)]
    pub sequential: bool,
    /// Move to the next child after an unsuccessful outcome.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub continue_on_failure: bool,
    /// Close once this many tasks (optional ones count) are completed; otherwise once every
    /// required task is closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_completed: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_start: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_complete: Vec<String>,
    /// Console lines run when the group closes with a required task not completed, or when its
    /// deadline passes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_failed: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_timed_out: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_s: Option<f64>,
    #[serde(default)]
    pub on_timeout: Policy,
}

/// One node of the objective graph: a single task or a parallel group.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Group(Group),
    Task(Task),
}
mod wire;
impl Node {
    pub fn id(&self) -> &str {
        match self {
            Node::Group(group) => &group.group,
            Node::Task(task) => &task.id,
        }
    }
    pub fn title(&self) -> &str {
        match self {
            Node::Group(group) => &group.label,
            Node::Task(task) => &task.label,
        }
    }
    pub fn optional(&self) -> bool {
        match self {
            Node::Group(group) => group.optional,
            Node::Task(task) => task.optional,
        }
    }
    pub fn map(&self) -> Option<&str> {
        match self {
            Node::Group(group) => group.map.as_deref(),
            Node::Task(task) => task.map.as_deref(),
        }
    }
}

pub(crate) fn map_to_load<'a>(
    map: Option<&'a str>,
    force_reload: bool,
    current_map: Option<&str>,
) -> Option<&'a str> {
    map.filter(|map| {
        force_reload || !current_map.is_some_and(|name| map.eq_ignore_ascii_case(name))
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// Wall-clock seconds from the start; it never pauses (traces keep writing in menus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_deadline_s: Option<f64>,
    /// End the session once the trace file reaches this many MiB.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trace_budget_mb: Option<f64>,
    #[serde(default)]
    pub start_mode: StartMode,
    #[serde(default)]
    pub on_finish: OnFinish,
    #[serde(flatten)]
    pub root: Node,
}

impl Plan {
    /// Parses and validates a plan.
    pub fn parse(text: &str) -> Result<Self, String> {
        let plan: Plan = serde_json::from_str(text).map_err(|e| e.to_string())?;
        plan.validate()?;
        Ok(plan)
    }
    pub fn title(&self) -> &str {
        self.root.title()
    }
    pub fn map(&self) -> Option<&str> {
        self.root.map()
    }
    pub fn map_to_load(&self, current_map: Option<&str>) -> Option<&str> {
        let force_reload = match &self.root {
            Node::Group(group) => group.map_force_reload,
            Node::Task(task) => task.map_force_reload,
        };
        map_to_load(self.map(), force_reload, current_map)
    }
    pub fn validate(&self) -> Result<(), String> {
        if matches!(&self.root, Node::Group(group) if group.tasks.len() > MAX_NODES) {
            return Err(format!("a plan needs 1..={MAX_NODES} steps"));
        }
        let mut ids = PlanIds::default();
        ids.visit(&self.root, 0, false)?;
        unique(&ids.names)?;
        positive(self.session_deadline_s, "session_deadline_s")?;
        positive(self.trace_budget_mb, "trace_budget_mb")
    }
}

fn unique(ids: &[String]) -> Result<(), String> {
    for (i, id) in ids.iter().enumerate() {
        if id.trim().is_empty() {
            return Err("every task and group needs an id".into());
        }
        if ids[..i].iter().any(|other| other.eq_ignore_ascii_case(id)) {
            return Err(format!("duplicate id {id:?}"));
        }
    }
    Ok(())
}

#[derive(Default)]
struct PlanIds {
    names: Vec<String>,
    tasks: usize,
    groups: usize,
}

impl PlanIds {
    fn visit(&mut self, node: &Node, depth: usize, in_parallel: bool) -> Result<(), String> {
        if node.title().trim().is_empty() {
            return Err(format!("{:?} needs a nonempty title", node.id()));
        }
        if let Some(map) = node.map() {
            if in_parallel {
                return Err(format!(
                    "{:?}: map is not allowed inside a parallel group",
                    node.id()
                ));
            }
            if map.is_empty()
                || map
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || matches!(c, ';' | '"' | '\''))
            {
                return Err("map must be a single nonempty map name".into());
            }
        }
        self.names.push(node.id().to_owned());
        match node {
            Node::Task(task) => {
                self.tasks += 1;
                if self.tasks > MAX_TASKS {
                    return Err(format!("a plan has at most {MAX_TASKS} tasks"));
                }
                validate_task(task)
            }
            Node::Group(group) => {
                self.groups += 1;
                if self.groups > MAX_NODES + 1 || depth > MAX_GROUP_DEPTH {
                    return Err(format!(
                        "a plan has at most {MAX_NODES} groups and {MAX_GROUP_DEPTH} group levels"
                    ));
                }
                validate_group(group)?;
                for child in &group.tasks {
                    self.visit(child, depth + 1, in_parallel || !group.sequential)?;
                }
                Ok(())
            }
        }
    }
}

fn validate_group(group: &Group) -> Result<(), String> {
    if group.tasks.is_empty() {
        return Err(format!("group {:?} has no tasks", group.group));
    }
    if group.continue_on_failure && !group.sequential {
        return Err(format!(
            "{:?}: continue_on_failure requires sequence",
            group.group
        ));
    }
    if group.min_completed.is_none() && group.tasks.iter().all(Node::optional) {
        return Err(format!(
            "group {:?} has only optional tasks: give it min_completed",
            group.group
        ));
    }
    if group
        .min_completed
        .is_some_and(|n| n == 0 || n > group.tasks.len())
    {
        return Err(format!(
            "group {:?}: min_completed must be 1..={}",
            group.group,
            group.tasks.len()
        ));
    }
    positive(group.deadline_s, "deadline_s")
}

fn validate_task(task: &Task) -> Result<(), String> {
    let context = |e: String| format!("task {:?}: {e}", task.id);
    if task
        .progress_label
        .as_deref()
        .is_some_and(|label| label.trim().is_empty() || label.chars().any(char::is_control))
    {
        return Err(context(
            "progress_label needs nonempty single-line text".into(),
        ));
    }
    if is_manual(&task.condition) && (task.fail_if.is_some() || task.deadline_s.is_some()) {
        return Err(context(
            "manual tasks cannot have a deadline or fail_if".into(),
        ));
    }
    positive(task.deadline_s, "deadline_s").map_err(context)?;
    match &task.condition {
        Condition::OneOf(cases) => validate_cases(cases),
        condition => validate_condition(condition, 0, false),
    }
    .map_err(context)?;
    if let Some(fail) = &task.fail_if {
        validate_condition(fail, 0, matches!(task.condition, Condition::Deliver { .. }))
            .map_err(context)?;
    }
    Ok(())
}

/// A task's `one_of` cases: at least two, each with a unique id, a label and a valid condition.
fn validate_cases(cases: &[Case]) -> Result<(), String> {
    if cases.len() < 2 {
        return Err("one_of needs at least two cases".into());
    }
    for (i, case) in cases.iter().enumerate() {
        if case.id.trim().is_empty() || case.label.trim().is_empty() {
            return Err("every one_of case needs an id and a title".into());
        }
        if cases[..i]
            .iter()
            .any(|c| c.id.eq_ignore_ascii_case(&case.id))
        {
            return Err(format!("duplicate one_of case id {:?}", case.id));
        }
        validate_condition(&case.condition, 1, false)
            .map_err(|e| format!("case {:?}: {e}", case.id))?;
    }
    Ok(())
}

/// A reach takes one complete form: a finite `pos` with a positive `radius`, or finite `mins`
/// no greater than `maxs`.
fn validate_reach(condition: &Condition) -> Result<(), String> {
    let Condition::Reach {
        pos,
        radius,
        mins,
        maxs,
        angle_tol,
        ..
    } = condition
    else {
        unreachable!("reach condition")
    };
    let finite = |values: &[f32]| values.iter().all(|v| v.is_finite());
    let sphere = match (pos, radius) {
        (Some(pos), Some(radius)) => finite(pos) && radius.is_finite() && *radius > 0.,
        (None, None) => false,
        _ => return Err("reach needs both pos and radius".into()),
    };
    let area = match (mins, maxs) {
        (Some(mins), Some(maxs)) => {
            finite(mins) && finite(maxs) && (0..3).all(|i| mins[i] <= maxs[i])
        }
        (None, None) => false,
        _ => return Err("reach needs both mins and maxs".into()),
    };
    if pos.is_some() == mins.is_some() {
        Err("reach needs either pos and radius or mins and maxs".into())
    } else if !(sphere || area) || !angle_tol.is_finite() {
        Err(
            "reach needs a finite pos and a positive radius, or finite mins no greater than maxs"
                .into(),
        )
    } else {
        Ok(())
    }
}

fn validate_condition(
    condition: &Condition,
    depth: usize,
    delivery_failure: bool,
) -> Result<(), String> {
    if depth > MAX_CONDITION_DEPTH {
        return Err(format!(
            "conditions nest at most {MAX_CONDITION_DEPTH} deep"
        ));
    }
    match condition {
        Condition::OneOf(_) => Err("one_of is allowed only as a task's whole condition".into()),
        Condition::All(list) | Condition::Any(list) if list.is_empty() => {
            Err("`all` and `any` need at least one condition".into())
        }
        Condition::All(list) | Condition::Any(list) => list
            .iter()
            .try_for_each(|c| validate_condition(c, depth + 1, delivery_failure)),
        Condition::Not(inner) => validate_condition(inner, depth + 1, delivery_failure),
        Condition::Reach { .. } => validate_reach(condition),
        Condition::Hold { seconds, .. } if !(seconds.is_finite() && *seconds >= 0.) => {
            Err("hold needs seconds >= 0".into())
        }
        Condition::Hold {
            during: Some(inner),
            ..
        } => validate_condition(inner, depth + 1, delivery_failure),
        Condition::EntityMoved {
            targetname,
            entity,
            min_dist,
            min_angle,
        } => {
            if targetname.is_some() == entity.is_some() {
                return Err("entity_moved needs exactly one of targetname and entity".into());
            }
            if min_dist.is_none() && min_angle.is_none() {
                return Err("entity_moved needs min_dist or min_angle".into());
            }
            Ok(())
        }
        Condition::EntitiesAlive { min, max, .. } => {
            if min.is_none() && max.is_none() {
                return Err("entities_alive needs min or max".into());
            }
            if let (Some(lo), Some(hi)) = (min, max)
                && lo > hi
            {
                return Err("entities_alive min cannot exceed max".into());
            }
            Ok(())
        }
        Condition::Deliver {
            parent_classname,
            mins,
            maxs,
            count,
        } => {
            if parent_classname.trim().is_empty() {
                return Err("deliver needs a parent_classname".into());
            }
            if *count == 0 {
                return Err("deliver count must be at least 1".into());
            }
            if mins.iter().chain(maxs).any(|v| !v.is_finite()) || (0..3).any(|i| mins[i] > maxs[i])
            {
                return Err("deliver needs finite mins no greater than maxs".into());
            }
            Ok(())
        }
        Condition::DeliveryShortfall if !delivery_failure => {
            Err("delivery_shortfall requires fail_if on a task with a deliver condition".into())
        }
        Condition::FpsBelow { max_fps } if !(max_fps.is_finite() && *max_fps > 0.) => {
            Err("fps_below needs max_fps > 0".into())
        }
        Condition::EntityKilledBy {
            targetname,
            attacker_targetname,
        } if targetname.trim().is_empty() || attacker_targetname.trim().is_empty() => {
            Err("entity_killed_by needs a victim and attacker targetname".into())
        }
        _ => Ok(()),
    }
}

fn positive(value: Option<f64>, name: &str) -> Result<(), String> {
    match value {
        Some(v) if !(v.is_finite() && v > 0.) => Err(format!("{name} must be positive")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod bundled {
    /// Every plan the repository ships parses and validates: the scenarios in `cfg/` (the HL2
    /// walkthrough among them) and the test plans in `test-inputs/objectives`.
    #[test]
    fn every_bundled_plan_parses() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("repository root");
        let mut checked = Vec::new();
        for folder in ["cfg", "test-inputs/objectives"] {
            for entry in std::fs::read_dir(root.join(folder)).expect(folder) {
                let path = entry.expect("entry").path();
                if path.extension().is_some_and(|e| e == "json") {
                    let text = std::fs::read_to_string(&path).expect("plan text");
                    if let Err(error) = super::Plan::parse(&text) {
                        panic!("{}: {error}", path.display());
                    }
                    checked.push(path.file_name().expect("name").to_owned());
                }
            }
        }
        for shipped in ["hl2_walkthrough.json", "manhack_trilogy.json", "smoke.json"] {
            assert!(
                checked.iter().any(|name| name == shipped),
                "{shipped} not checked"
            );
        }
    }
}
