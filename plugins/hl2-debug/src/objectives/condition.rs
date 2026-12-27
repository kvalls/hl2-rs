//! Evaluates a task's condition tree against the snapshot, with per-node state captured when
//! the task unlocks. Transient one-tick events are never tested directly: everything compares
//! monotonic session counters with the task's [`Baseline`].
use super::plan::{Case, Condition, ProjectileKind};
use super::world::{Counters, EntityRef, Pose, WorldSnapshot};
use glam::Vec3;
use std::time::Duration;

/// What a task shows as progress: its first measurable leaf.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Progress {
    #[default]
    None,
    /// Distance from the centre of a reach condition and its completion radius.
    Distance {
        units: f32,
        radius: f32,
    },
    /// Distance from the centre and the radius to leave.
    Away {
        units: f32,
        radius: f32,
    },
    Held {
        seconds: f64,
        of: f64,
    },
    Count {
        done: u64,
        of: u64,
    },
    Moved {
        units: f32,
        degrees: f32,
    },
}

/// The facts a task compares against, captured when it unlocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Baseline {
    pub counters: Counters,
    /// Runtime entities created before the task unlocked.
    pub spawned: usize,
}
impl Baseline {
    pub fn capture(world: &WorldSnapshot<'_>) -> Self {
        Self {
            counters: world.counters,
            spawned: world.spawned.len(),
        }
    }
}

/// Per-node state, in the tree's pre-order.
#[derive(Clone, Debug, PartialEq)]
enum NodeState {
    Stateless,
    Flashlight {
        seen_other: bool,
    },
    Hold {
        since: Option<Duration>,
    },
    Spawned {
        seen: usize,
        matched: u64,
    },
    Moved {
        base: Option<Pose>,
    },
    Kills {
        seen: usize,
        matched: u64,
    },
    EntitiesAlive {
        peak: usize,
    },
    /// Remains the player has held since unlock.
    Deliver {
        carried: Vec<usize>,
        /// Carried remains let go inside the box; each counts once.
        delivered: Vec<usize>,
        available: u64,
    },
}

/// One frame's inputs to an evaluation.
pub struct Eval<'a, 'w> {
    pub world: &'a WorldSnapshot<'w>,
    pub baseline: &'a Baseline,
    /// Objective time now.
    pub active: Duration,
    /// Evaluated by the same task's delivery tracker before fail_if.
    pub delivery_shortfall: bool,
}

/// A condition tree's state for one task.
#[derive(Clone, Debug, PartialEq)]
pub struct Tracker {
    states: Vec<NodeState>,
    cleared: Progress,
    /// A `one_of` condition's first met case, in list order.
    matched: Option<usize>,
    /// Each `one_of` case's own progress.
    cases: Vec<Progress>,
}
impl Tracker {
    pub fn new(condition: &Condition, world: &WorldSnapshot<'_>) -> Self {
        let mut states = Vec::new();
        initial_states(condition, world, &mut states);
        let cases = match condition {
            Condition::OneOf(cases) => vec![Progress::None; cases.len()],
            _ => Vec::new(),
        };
        Self {
            states,
            cleared: Progress::None,
            matched: None,
            cases,
        }
    }
    pub fn cleared(&self) -> Progress {
        self.cleared
    }
    /// The `one_of` case that completed the condition, once one has been met.
    pub fn matched(&self) -> Option<usize> {
        self.matched
    }
    /// Each `one_of` case's progress (empty for other conditions).
    pub fn case_progress(&self) -> &[Progress] {
        &self.cases
    }
    pub fn delivery_shortfall(&self, condition: &Condition) -> bool {
        let (
            Some(NodeState::Deliver {
                delivered,
                available,
                ..
            }),
            Condition::Deliver { count, .. },
        ) = (self.states.first(), condition)
        else {
            return false;
        };
        *available < count.saturating_sub(delivered.len() as u64)
    }
    /// Whether the condition holds now, and its progress. Call only on live frames: holds
    /// neither advance nor reset while the session is paused.
    pub fn evaluate(&mut self, condition: &Condition, eval: &Eval<'_, '_>) -> (bool, Progress) {
        let mut cursor = 0;
        let mut progress = Progress::None;
        self.cleared = Progress::None;
        let met = self.node(condition, eval, &mut cursor, &mut progress);
        (met, progress)
    }
    fn node(
        &mut self,
        condition: &Condition,
        eval: &Eval<'_, '_>,
        cursor: &mut usize,
        progress: &mut Progress,
    ) -> bool {
        let index = *cursor;
        *cursor += 1;
        match condition {
            // Every child is evaluated (no short circuit), so stateful children such as holds
            // and toggles keep their state current.
            Condition::All(list) => {
                let mut met = true;
                for child in list {
                    met &= self.node(child, eval, cursor, progress);
                }
                met
            }
            Condition::Any(list) => {
                let mut met = false;
                for child in list {
                    met |= self.node(child, eval, cursor, progress);
                }
                met
            }
            Condition::OneOf(cases) => self.one_of(cases, eval, cursor),
            Condition::Not(inner) => {
                let mut measured = Progress::None;
                let met = self.node(inner, eval, cursor, &mut measured);
                if matches!(
                    inner.as_ref(),
                    Condition::Reach {
                        yaw: None,
                        pitch: None,
                        ..
                    }
                ) && let Progress::Distance { units, radius } = measured
                    && radius > 0.
                {
                    note(progress, Progress::Away { units, radius });
                }
                !met
            }
            Condition::Hold { seconds, during } => {
                let mut inner = Progress::None;
                let holding = during
                    .as_ref()
                    .is_none_or(|c| self.node(c, eval, cursor, &mut inner));
                let NodeState::Hold { since } = &mut self.states[index] else {
                    unreachable!("hold state")
                };
                let held = if holding {
                    eval.active - *since.get_or_insert(eval.active)
                } else {
                    *since = None;
                    Duration::ZERO
                };
                let shown = if holding || inner == Progress::None {
                    Progress::Held {
                        seconds: held.as_secs_f64(),
                        of: *seconds,
                    }
                } else {
                    inner
                };
                note(progress, shown);
                held.as_secs_f64() >= *seconds
            }
            leaf => self.leaf(leaf, index, eval, progress),
        }
    }
    /// Evaluates every case like `any` (so stateful cases stay current), keeping each case's
    /// progress apart from the task's and remembering the first case met in list order.
    fn one_of(&mut self, cases: &[Case], eval: &Eval<'_, '_>, cursor: &mut usize) -> bool {
        let mut met_any = false;
        for (i, case) in cases.iter().enumerate() {
            self.cleared = Progress::None;
            let mut own = Progress::None;
            let met = self.node(&case.condition, eval, cursor, &mut own);
            if own == Progress::None {
                own = self.cleared;
            }
            self.cases[i] = own;
            if met && self.matched.is_none() {
                self.matched = Some(i);
            }
            met_any |= met;
        }
        self.cleared = Progress::None;
        met_any
    }
    fn flashlight(&mut self, index: usize, current: bool, on: bool, require_change: bool) -> bool {
        let NodeState::Flashlight { seen_other } = &mut self.states[index] else {
            unreachable!("flashlight state")
        };
        *seen_other |= current != on;
        current == on && (!require_change || *seen_other)
    }

    fn leaf(
        &mut self,
        condition: &Condition,
        index: usize,
        eval: &Eval<'_, '_>,
        progress: &mut Progress,
    ) -> bool {
        let world = eval.world;
        let base = &eval.baseline.counters;
        let now = &world.counters;
        let mut count = |done: u64, of: u64| {
            note(progress, Progress::Count { done, of });
            done >= of
        };
        match condition {
            Condition::Manual => false,
            Condition::Reach { .. } => reach(condition, world, progress),
            Condition::Flashlight { on, require_change } => {
                self.flashlight(index, world.flashlight, *on, *require_change)
            }
            Condition::WeaponEquipped { class } => world.active_weapon.eq_ignore_ascii_case(class),
            Condition::LoadoutOwned { min_count } => {
                count(world.owned_weapons as u64, *min_count as u64)
            }
            Condition::ShotsFired { count: of } => count(now.shots.saturating_sub(base.shots), *of),
            Condition::ProjectileSpawned {
                count: of,
                kind,
                by_player,
            } => {
                let pick = |c: &Counters| {
                    let launches = if *by_player {
                        c.player_launches
                    } else {
                        c.launches
                    };
                    kind.map_or(launches.iter().sum(), |k| launches[kind_index(k)])
                };
                count(pick(now).saturating_sub(pick(base)), *of)
            }
            Condition::GibsCreated { count: of } => count(now.gibs.saturating_sub(base.gibs), *of),
            Condition::LaunchImpact { count: of } => {
                count(now.launch_impacts.saturating_sub(base.launch_impacts), *of)
            }
            Condition::EntitySpawned {
                count: of,
                classname,
            } => {
                let matched = self.spawned(index, world, classname.as_deref());
                count(matched, *of)
            }
            Condition::EntityMoved { .. } => self.moved(condition, index, world, progress),
            Condition::Kills {
                count: of,
                classname,
                weapon,
            } => {
                let matched = self.kills(index, world, classname.as_deref(), weapon.as_deref());
                count(matched, *of)
            }
            Condition::EntityKilledBy {
                targetname,
                attacker_targetname,
            } => world.entities.killed_by(targetname, attacker_targetname),
            Condition::EntitiesAlive {
                classname,
                targetname,
                min,
                max,
                require_seen,
            } => self.entities_alive(
                index,
                world,
                (classname.as_deref(), targetname.as_deref()),
                *min,
                *max,
                *require_seen,
            ),
            Condition::Deliver {
                parent_classname,
                mins,
                maxs,
                count,
            } => self.deliver(index, world, parent_classname, (*mins, *maxs), *count),
            Condition::DeliveryShortfall => eval.delivery_shortfall,
            Condition::FpsBelow { max_fps } => {
                world.fps.is_some_and(|fps| fps > 0. && fps < *max_fps)
            }
            Condition::All(_)
            | Condition::Any(_)
            | Condition::Not(_)
            | Condition::Hold { .. }
            | Condition::OneOf(_) => {
                unreachable!("combinators are evaluated by `node`")
            }
        }
    }
}

/// The player's eye within `radius` of `pos` (or inside the `mins`..`maxs` box, at distance 0
/// with radius 0), facing `yaw`/`pitch` within `angle_tol` when given.
fn reach(condition: &Condition, world: &WorldSnapshot<'_>, progress: &mut Progress) -> bool {
    let Condition::Reach {
        pos,
        radius,
        mins,
        maxs,
        yaw,
        pitch,
        angle_tol,
    } = condition
    else {
        unreachable!("reach condition")
    };
    let (units, radius) = match (pos, radius, mins, maxs) {
        (Some(pos), Some(radius), ..) => (world.eye.distance(Vec3::from(*pos)), *radius),
        (_, _, Some(mins), Some(maxs)) => {
            let inside = world.eye.clamp(Vec3::from(*mins), Vec3::from(*maxs));
            (world.eye.distance(inside), 0.)
        }
        _ => unreachable!("validated reach"),
    };
    note(progress, Progress::Distance { units, radius });
    let near = |want: Option<f32>, have: f32| {
        want.is_none_or(|want| angle_difference(want, have) <= *angle_tol)
    };
    units <= radius && near(*yaw, world.yaw) && near(*pitch, world.pitch)
}

impl Tracker {
    /// Runtime entities (of `classname`) created since the task unlocked; reads only the new
    /// entries each frame.
    fn spawned(&mut self, index: usize, world: &WorldSnapshot<'_>, classname: Option<&str>) -> u64 {
        let NodeState::Spawned { seen, matched } = &mut self.states[index] else {
            unreachable!("spawn state")
        };
        let fresh = world.spawned.get(*seen..).unwrap_or_default();
        *matched += fresh
            .iter()
            .filter(|class| classname.is_none_or(|c| c.eq_ignore_ascii_case(class)))
            .count() as u64;
        *seen = world.spawned.len();
        *matched
    }
    /// Displacement or turn from the pose at unlock (taken on the first frame the entity
    /// resolves when it did not at unlock).
    fn moved(
        &mut self,
        condition: &Condition,
        index: usize,
        world: &WorldSnapshot<'_>,
        progress: &mut Progress,
    ) -> bool {
        let Condition::EntityMoved {
            min_dist,
            min_angle,
            ..
        } = condition
        else {
            unreachable!("entity_moved")
        };
        let NodeState::Moved { base } = &mut self.states[index] else {
            unreachable!("moved state")
        };
        let Some(pose) = entity(condition).and_then(|e| world.entities.pose(e)) else {
            return false;
        };
        let start = *base.get_or_insert(pose);
        let units = pose.origin.distance(start.origin);
        let degrees = start.rotation.angle_between(pose.rotation).to_degrees();
        note(progress, Progress::Moved { units, degrees });
        min_dist.is_some_and(|m| units >= m) || min_angle.is_some_and(|m| degrees >= m)
    }
    fn kills(
        &mut self,
        index: usize,
        world: &WorldSnapshot<'_>,
        classname: Option<&str>,
        weapon: Option<&str>,
    ) -> u64 {
        let NodeState::Kills { seen, matched } = &mut self.states[index] else {
            unreachable!("kills state")
        };
        let fresh = world.kills.get(*seen..).unwrap_or_default();
        *matched += fresh
            .iter()
            .filter(|(killed_with, victim)| {
                weapon.is_none_or(|w| w.eq_ignore_ascii_case(killed_with))
                    && classname.is_none_or(|c| c.eq_ignore_ascii_case(victim))
            })
            .count() as u64;
        *seen = world.kills.len();
        *matched
    }
    fn entities_alive(
        &mut self,
        index: usize,
        world: &WorldSnapshot<'_>,
        (classname, targetname): (Option<&str>, Option<&str>),
        min: Option<usize>,
        max: Option<usize>,
        require_seen: bool,
    ) -> bool {
        let NodeState::EntitiesAlive { peak } = &mut self.states[index] else {
            unreachable!("entities_alive state")
        };
        let alive = world.entities.alive_count(classname, targetname);
        *peak = (*peak).max(alive);
        if max == Some(0) && require_seen && *peak > 0 {
            note(
                &mut self.cleared,
                Progress::Count {
                    done: (*peak - alive) as u64,
                    of: *peak as u64,
                },
            );
        }
        min.is_none_or(|m| alive >= m)
            && max.is_none_or(|m| alive <= m && (!require_seen || *peak > m))
    }
    /// Met once a remain the player held since unlock is let go inside the box.
    fn deliver(
        &mut self,
        index: usize,
        world: &WorldSnapshot<'_>,
        parent_classname: &str,
        (mins, maxs): ([f32; 3], [f32; 3]),
        count: u64,
    ) -> bool {
        let NodeState::Deliver {
            carried,
            delivered,
            available,
        } = &mut self.states[index]
        else {
            unreachable!("deliver state")
        };
        *available = 0;
        let (lo, hi) = (glam::Vec3::from_array(mins), glam::Vec3::from_array(maxs));
        world
            .entities
            .for_each_remain(parent_classname, &mut |id, centre, held| {
                let was_carried = carried.contains(&id);
                if was_carried && delivered.contains(&id) {
                    return;
                }
                if !held && was_carried && centre.cmpge(lo).all() && centre.cmple(hi).all() {
                    delivered.push(id);
                } else {
                    *available += 1;
                    if held && !was_carried {
                        carried.push(id);
                    }
                }
            });
        let done = delivered.len() as u64;
        if count > 1 {
            note(&mut self.cleared, Progress::Count { done, of: count });
        }
        done >= count
    }
}

fn initial_states(condition: &Condition, world: &WorldSnapshot<'_>, out: &mut Vec<NodeState>) {
    out.push(match condition {
        Condition::Flashlight { on, .. } => NodeState::Flashlight {
            seen_other: world.flashlight != *on,
        },
        Condition::Hold { .. } => NodeState::Hold { since: None },
        Condition::EntitySpawned { .. } => NodeState::Spawned {
            seen: world.spawned.len(),
            matched: 0,
        },
        Condition::EntityMoved { .. } => NodeState::Moved {
            base: entity(condition).and_then(|e| world.entities.pose(e)),
        },
        Condition::Kills { .. } => NodeState::Kills {
            seen: world.kills.len(),
            matched: 0,
        },
        Condition::EntitiesAlive {
            classname,
            targetname,
            max,
            ..
        } => NodeState::EntitiesAlive {
            peak: max.map_or(0, |_| {
                world
                    .entities
                    .alive_count(classname.as_deref(), targetname.as_deref())
            }),
        },
        Condition::Deliver { .. } => NodeState::Deliver {
            carried: Vec::new(),
            delivered: Vec::new(),
            available: 0,
        },
        _ => NodeState::Stateless,
    });
    match condition {
        Condition::All(list) | Condition::Any(list) => {
            for child in list {
                initial_states(child, world, out);
            }
        }
        Condition::OneOf(cases) => {
            for case in cases {
                initial_states(&case.condition, world, out);
            }
        }
        Condition::Not(inner)
        | Condition::Hold {
            during: Some(inner),
            ..
        } => initial_states(inner, world, out),
        _ => {}
    }
}

/// The entity an `entity_moved` names.
fn entity(condition: &Condition) -> Option<EntityRef<'_>> {
    match condition {
        Condition::EntityMoved {
            targetname: Some(name),
            ..
        } => Some(EntityRef::Name(name)),
        Condition::EntityMoved {
            entity: Some(id), ..
        } => Some(EntityRef::Id(*id)),
        _ => None,
    }
}

/// The names `entity_moved` conditions use, for the adapter's per-map lookup.
pub fn targetnames<'a>(condition: &'a Condition, out: &mut Vec<&'a str>) {
    match condition {
        Condition::All(list) | Condition::Any(list) => {
            list.iter().for_each(|c| targetnames(c, out));
        }
        Condition::OneOf(cases) => {
            cases.iter().for_each(|c| targetnames(&c.condition, out));
        }
        Condition::Not(inner)
        | Condition::Hold {
            during: Some(inner),
            ..
        } => targetnames(inner, out),
        Condition::EntityMoved {
            targetname: Some(name),
            ..
        } => out.push(name),
        Condition::EntityKilledBy {
            targetname,
            attacker_targetname,
        } => {
            out.push(targetname.as_str());
            if attacker_targetname != "!player" {
                out.push(attacker_targetname.as_str());
            }
        }
        _ => {}
    }
}

pub fn kind_index(kind: ProjectileKind) -> usize {
    match kind {
        ProjectileKind::Grenade => 0,
        ProjectileKind::Bolt => 1,
        ProjectileKind::Missile => 2,
        ProjectileKind::Ball => 3,
    }
}

/// The smallest absolute difference between two angles in degrees.
fn angle_difference(a: f32, b: f32) -> f32 {
    ((a - b + 180.).rem_euclid(360.) - 180.).abs()
}

fn note(progress: &mut Progress, value: Progress) {
    if *progress == Progress::None {
        *progress = value;
    }
}
