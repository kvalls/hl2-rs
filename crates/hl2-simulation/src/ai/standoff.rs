//! CAI_StandoffBehavior and CAI_StandoffGoal (SDK 2013 ai_behavior_standoff.cpp): an
//! ai_goal_standoff makes its actors fight from cover. They shoot in bursts, take cover in
//! between (crouched behind a low cover hint), stand up to look for an enemy they lost, and stay
//! behind the battle lines (ai_battle_line, the player they follow). The runtime resolves the map
//! entities and hands each think's facts over. SDK behavior; retail not compared. Not modeled:
//! lateral cover and crouched walks and runs.
use super::conditions::{
    Conditions, COND_CAN_MELEE_ATTACK1, COND_CAN_RANGE_ATTACK1, COND_ENEMY_OCCLUDED,
    COND_LIGHT_DAMAGE, COND_LOW_PRIMARY_AMMO, COND_NEW_ENEMY, COND_NO_PRIMARY_AMMO,
    COND_TOO_FAR_TO_ATTACK,
};
use super::schedule::{AiNpc, Context, Motor, TaskStatus};
use super::state::NpcState;
use glam::Vec3;
use modkit_core::Entity;
use serde::Serialize;
use std::sync::Arc;

/// HINT_TACTICAL_COVER_LOW: a place that covers a crouched NPC.
pub const HINT_TACTICAL_COVER_LOW: i32 = 101;
/// How long after a change of the tactical constraints the next cover is searched anew
/// (m_TimeForceCoverHint).
const FORCE_COVER_TIME: f64 = 8.;
/// m_RandomCoverChangeTimer: when an NPC looks for another cover than the one it has.
const CHANGE_COVER_TIME: (f64, f64) = (8., 16.);
/// m_TimePreventForceNewEnemy.
const NEW_ENEMY_TIME: f64 = 3.;
/// m_PlayerMoveMonitor: how far the leader walks before the NPC minds.
const LEADER_MOVED: f32 = 60.;
/// The player's battle line runs this far ahead of him (DIST_PLAYER_PLANE).
pub const PLAYER_LINE_AHEAD: f32 = 180.;
/// CoverRadius.
const COVER_RADIUS: f32 = 1024.;

/// AI_HintChangeReaction_t: what a new hint group or battle line does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Reaction {
    /// Nothing special.
    #[default]
    DefaultAi,
    /// The next cover is searched anew.
    MoveOnCover,
    /// The NPC takes a new cover at once.
    MoveImmediate,
}

/// AI_StandoffParams_t.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Params {
    pub reaction: Reaction,
    pub cover_on_reload: bool,
    pub player_is_battle_line: bool,
    /// Seconds between two bursts.
    pub rest: (f32, f32),
    /// Shots in a burst.
    pub shots: (u32, u32),
    /// The chance in percent that a hit makes the current burst the last shot.
    pub odds_cover: u32,
    pub stay_at_cover: bool,
    /// Seconds without the enemy after which the standoff ends; 0: never.
    pub abandon_after: f32,
}

/// AGGR_VERY_LOW to AGGR_VERY_HIGH (g_StandoffParamsByAgression): cover on reload, rest, shots,
/// the odds and the abandon time.
type Preset = (bool, (f32, f32), (u32, u32), u32, f32);
const PRESETS: [Preset; 5] = [
    (true, (4., 8.), (2, 4), 50, 30.),
    (true, (2., 5.), (3, 5), 25, 20.),
    (true, (0.6, 2.5), (3, 6), 25, 10.),
    (true, (0.2, 1.5), (5, 8), 10, 10.),
    (false, (0., 0.), (100, 100), 0, 5.),
];
/// AGGR_CUSTOM: the goal's Custom... keys.
const CUSTOM: i32 = 5;
/// AI_DEFAULT_STANDOFF_PARAMS, under the custom keys.
const DEFAULT: Preset = (true, (2.5, 1.), (3, 25), 0, 0.);

impl Params {
    /// Shots and rests for a shot regulator.
    pub fn bursts(&self) -> ((u32, u32), (f32, f32)) {
        (self.shots, self.rest)
    }
    /// CAI_StandoffGoal::SetBehaviorParams; an `aggressiveness` outside the table takes its
    /// nearest end (ValidateAggression).
    pub fn of(goal: &Entity, aggressiveness: i32) -> Self {
        let number = |key: &str, default: f32| {
            let value = goal.get(key).and_then(|v| v.trim().parse::<f32>().ok());
            value.unwrap_or(default)
        };
        let (cover_on_reload, rest, shots, odds_cover, abandon) = if aggressiveness == CUSTOM {
            let (cover, rest, shots, odds, abandon) = DEFAULT;
            (
                number("CustomCoverOnReload", f32::from(u8::from(cover))) != 0.,
                (
                    number("CustomMinTimeShots", rest.0),
                    number("CustomMaxTimeShots", rest.1),
                ),
                (
                    number("CustomMinShots", shots.0 as f32) as u32,
                    number("CustomMaxShots", shots.1 as f32) as u32,
                ),
                number("CustomOddsCover", odds as f32) as u32,
                abandon,
            )
        } else {
            PRESETS[aggressiveness.clamp(0, 4) as usize]
        };
        Self {
            reaction: match number("HintGroupChangeReaction", 0.) as i32 {
                1 => Reaction::MoveOnCover,
                2 => Reaction::MoveImmediate,
                _ => Reaction::DefaultAi,
            },
            cover_on_reload,
            player_is_battle_line: number("PlayerBattleline", 1.) != 0.,
            rest,
            shots,
            odds_cover,
            stay_at_cover: number("StayAtCover", 0.) != 0.,
            abandon_after: if number("AbandonIfEnemyHides", 0.) != 0. {
                abandon
            } else {
                0.
            },
        }
    }
}

/// A battle line: a point on it, and the flat way to the enemy's side.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Front {
    pub point: Vec3,
    pub ahead: Vec3,
}
/// IsBehindBattleLines: whether `place` lies on this side of every line.
pub fn behind(fronts: &[Front], place: Vec3) -> bool {
    fronts.iter().all(|front| {
        let to = (place - front.point).truncate();
        to.dot(front.ahead.truncate()) <= 0.
    })
}

/// What a search for cover or for a line of fire has to respect.
#[derive(Clone, Debug, Default)]
pub struct Tactics {
    pub fronts: Vec<Front>,
    /// Where a hint says that the place covers a crouched NPC.
    pub low_cover: Arc<[Vec3]>,
    pub posture: Posture,
}
impl Tactics {
    /// A hint node is the node it stands on; the node's floor may lie a little below.
    pub fn covers_low(&self, place: Vec3) -> bool {
        self.low_cover.iter().any(|hint| {
            (hint.truncate() - place.truncate()).length_squared() < 4.
                && (hint.z - place.z).abs() < 72.
        })
    }
}

/// AI_Posture_t.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Posture {
    #[default]
    Standing,
    Crouching,
    Peeking,
}
impl Posture {
    /// CAI_MappedActivityBehavior_Temporary::UpdateTranslateActivityMap: what the posture makes
    /// of an activity, when the model has it. (Crouched walks and runs are not modeled.)
    pub fn translate(self, activity: &str) -> Option<&'static str> {
        use Posture::{Crouching, Peeking};
        Some(match (self, activity) {
            (Crouching, "ACT_IDLE" | "ACT_IDLE_ANGRY") => "ACT_COVER_LOW",
            (Crouching | Peeking, "ACT_RELOAD") => "ACT_RELOAD_LOW",
            (Peeking, "ACT_IDLE" | "ACT_IDLE_ANGRY" | "ACT_COVER_LOW") => "ACT_RANGE_AIM_LOW",
            (Peeking, "ACT_RANGE_ATTACK1") => "ACT_RANGE_ATTACK1_LOW",
            _ => return None,
        })
    }
}

/// What the runtime found out for this think.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// GetActiveWeapon()'s class.
    pub weapon: Option<String>,
    /// m_bHasLowCoverActivity: whether the model can crouch behind low cover with its weapon;
    /// None while it is not known yet.
    pub low_cover: Option<bool>,
    /// The player, when the NPC likes him (PlayerIsLeading).
    pub leader: Option<Vec3>,
    /// The first battle line's place, where cover is searched first without a leader.
    pub line: Option<Vec3>,
    /// The bursts a soldier fires on the move rest (his others do not count).
    pub resting: bool,
    pub tactics: Tactics,
}

/// CAI_StandoffBehavior's state of one NPC (its ai_goal_standoff enabled it).
#[derive(Clone, Debug, Serialize)]
pub struct Standoff {
    /// The ai_goal_standoff entity.
    pub goal: usize,
    pub active: bool,
    pub params: Params,
    /// The behavior selected the current schedule.
    pub running: bool,
    pub posture: Posture,
    /// The cover the NPC holds is a low one (its hint node's type).
    pub low_hint: bool,
    take_cover: bool,
    /// The NPC forgets its enemy and picks one anew (m_fForceNewEnemy).
    pub force_new_enemy: bool,
    new_enemy_after: f64,
    force_cover_until: f64,
    change_cover_at: f64,
    /// Where the leader was when the NPC last looked (m_PlayerMoveMonitor).
    leader_mark: Option<Vec3>,
    /// COND_ABANDON_TIME_EXPIRED.
    pub enemy_lost: bool,
    /// What a metrocop says about it (CNPC_MetroPolice::SpeakStandoffSentence); the others say
    /// nothing.
    #[serde(skip)]
    pub sentences: Vec<&'static str>,
    #[serde(skip)]
    pub facts: Facts,
    seed: u64,
}
impl Standoff {
    /// CAI_StandoffGoal::EnableGoal: SetActive and SetBehaviorParams.
    pub fn new(goal: usize, params: Params, now: f64, seed: u64) -> Self {
        let mut standoff = Self {
            goal,
            active: true,
            params,
            running: false,
            posture: Posture::Standing,
            low_hint: false,
            take_cover: false,
            force_new_enemy: false,
            new_enemy_after: 0.,
            force_cover_until: 0.,
            change_cover_at: 0.,
            leader_mark: None,
            enemy_lost: false,
            sentences: Vec::new(),
            facts: Facts::default(),
            seed: seed | 1,
        };
        standoff.constraints_changed(now);
        standoff
    }
    fn unit(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f64 / f64::from(1u32 << 24)
    }
    /// random->RandomInt(0, 99).
    fn percent(&mut self) -> u32 {
        (self.unit() * 100.) as u32
    }
    fn next_cover_change(&mut self, now: f64) -> f64 {
        let (min, max) = CHANGE_COVER_TIME;
        now + min + (max - min) * self.unit()
    }
    /// OnChangeTacticalConstraints: another hint group, battle line or goal parameters.
    pub fn constraints_changed(&mut self, now: f64) {
        if self.params.reaction != Reaction::DefaultAi {
            self.force_cover_until = now + FORCE_COVER_TIME;
        }
        if self.params.reaction == Reaction::MoveImmediate {
            self.take_cover = true;
        }
    }
    /// SetActive(false): the goal ended or the enemy is lost.
    pub fn stop(&mut self) {
        if std::mem::take(&mut self.active) && self.running {
            self.sentences.push("METROPOLICE_SO_END");
        }
    }
    /// CanSelectSchedule: in combat with a weapon; an NPC that cannot crouch behind low cover
    /// takes no part and leaves the standoff.
    pub fn can_select(&mut self, npc: &AiNpc) -> bool {
        self.active &= self.facts.low_cover != Some(false);
        let ready = self.facts.low_cover == Some(true) && self.facts.weapon.is_some();
        self.active && ready && npc.state == NpcState::Combat
    }
    /// BeginScheduleSelection: cover first, and bursts by the goal's parameters.
    fn begin(&mut self, npc: &mut AiNpc, now: f64) {
        self.running = true;
        self.take_cover = true;
        self.force_cover_until = now + FORCE_COVER_TIME;
        self.change_cover_at = self.next_cover_change(now);
        if let Some(regulator) = &mut npc.shot_regulator {
            regulator.hold(Some(self.params.bursts()));
            regulator.reset(true, now);
        }
    }
    /// EndScheduleSelection: another behavior or the class took over.
    pub fn end(&mut self, npc: &mut AiNpc) {
        self.running = false;
        self.low_hint = false;
        self.posture = Posture::Standing;
        if let Some(regulator) = &mut npc.shot_regulator {
            regulator.hold(None);
        }
    }
    /// SelectSchedule; None defers to CAI_BaseNPC's selection.
    pub fn select(&mut self, npc: &mut AiNpc, now: f64) -> Option<&'static str> {
        if !self.running {
            self.begin(npc, now);
        }
        let c = npc.conditions;
        // SelectScheduleUpdateWeapon.
        if c.has(COND_NO_PRIMARY_AMMO) || c.has(COND_LOW_PRIMARY_AMMO) {
            if !self.params.cover_on_reload {
                return Some("SCHED_RELOAD");
            }
            self.sentences.push(if c.has(COND_NO_PRIMARY_AMMO) {
                "METROPOLICE_COVER_NO_AMMO"
            } else {
                "METROPOLICE_COVER_LOW_AMMO"
            });
            return Some("SCHED_HIDE_AND_RELOAD");
        }
        let on_the_move = self.facts.resting;
        let resting = |npc: &AiNpc| {
            let regulator = npc.shot_regulator.as_ref();
            regulator.map_or(on_the_move, |r| r.is_in_rest_interval(now))
        };
        if c.has(COND_LIGHT_DAMAGE)
            && self.percent() <= self.params.odds_cover
            && npc.enemy.is_some()
            && !resting(npc)
        {
            // Hurt: one more shot before cover.
            if let Some(regulator) = &mut npc.shot_regulator {
                regulator.last_shot();
            }
        }
        // SelectScheduleCheckCover.
        if std::mem::take(&mut self.take_cover) && npc.enemy.is_some() {
            self.sentences.push("METROPOLICE_SO_FORCE_COVER");
            return Some("SCHED_TAKE_COVER_FROM_ENEMY");
        }
        if resting(npc) {
            self.posture = if self.low_hint {
                Posture::Crouching
            } else {
                Posture::Standing
            };
            return Some("SCHED_TAKE_COVER_FROM_ENEMY");
        }
        // SelectScheduleEstablishAim.
        if c.has(COND_ENEMY_OCCLUDED) {
            match self.posture {
                Posture::Crouching => {
                    self.posture = Posture::Peeking;
                    return Some("SCHED_STANDOFF");
                }
                Posture::Peeking if now >= self.new_enemy_after => self.force_new_enemy = true,
                _ => {}
            }
        }
        // SelectScheduleAttack: too far is no reason to advance.
        if self.posture != Posture::Crouching
            && !c.has(COND_CAN_RANGE_ATTACK1)
            && !c.has(COND_CAN_MELEE_ATTACK1)
            && c.has(COND_TOO_FAR_TO_ATTACK)
            && (!c.has(COND_ENEMY_OCCLUDED) || self.percent() < 50)
        {
            return Some("SCHED_RANGE_ATTACK1");
        }
        None
    }
    /// What the motor respects while the standoff runs.
    pub fn tactics(&self) -> Tactics {
        Tactics {
            posture: self.posture,
            ..self.facts.tactics.clone()
        }
    }
    /// GatherConditions' first part: a leader that walked away is a new constraint, once the
    /// time of the last one is over.
    pub fn follow_leader(&mut self, now: f64) {
        let Some(leader) = self.facts.leader.filter(|_| self.running) else {
            return;
        };
        if now < self.force_cover_until {
            return;
        }
        match self.leader_mark {
            Some(mark) if (mark - leader).truncate().length() > LEADER_MOVED => {
                self.constraints_changed(now);
                self.leader_mark = None;
            }
            Some(_) => {}
            None => self.leader_mark = Some(leader),
        }
    }
    /// The next part: the enemy to forget so that another one is chosen.
    pub fn forgets_enemy(&mut self, now: f64) -> bool {
        let forgets = self.running && std::mem::take(&mut self.force_new_enemy);
        if forgets {
            self.new_enemy_after = now + NEW_ENEMY_TIME;
        }
        forgets
    }
    /// GatherConditions' COND_ABANDON_TIME_EXPIRED: the enemy is out of sight for the time
    /// limit, or for twice as long since others told of it and this NPC never saw it.
    pub fn note_enemy(&mut self, npc: &AiNpc, now: f64) {
        let limit = f64::from(self.params.abandon_after);
        let memory = npc.enemy.and_then(|e| npc.enemies.find(Some(e)));
        self.enemy_lost = self.running
            && limit > 0.
            && memory.is_some_and(|m| {
                if m.time_at_first_hand != super::memory::INVALID_TIME {
                    now - m.time_last_seen > limit
                } else {
                    now - m.time_first_seen > limit * 2.
                }
            });
    }
    /// StartTask: TASK_FIND_COVER_FROM_ENEMY, first near the goal position, then near the NPC,
    /// last without the battle lines. The other searches only stay behind the lines.
    pub fn start_task(
        &mut self,
        npc: &AiNpc,
        task: &str,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        let mut tactics = self.tactics();
        if npc.schedule.as_deref() == Some("SCHED_TAKE_COVER_FROM_BEST_SOUND") {
            // IsValidCover: a grenade matters more than the lines.
            tactics.fronts.clear();
        }
        motor.set_tactics(&tactics);
        if task != "TASK_FIND_COVER_FROM_ENEMY" {
            return None;
        }
        let now = ctx.now;
        let threat = ctx.enemy.map_or(ctx.origin, |e| e.1);
        let eye = ctx.enemy_eye.unwrap_or(threat + Vec3::Z * 64.);
        let anew = !self.params.stay_at_cover
            && (now < self.force_cover_until || now >= self.change_cover_at);
        let mut place = None;
        if anew {
            self.force_cover_until = now;
            self.change_cover_at = self.next_cover_change(now);
            // Half the time a follower does not try to be near its leader.
            self.leader_mark = self.facts.leader;
            if self.facts.leader.is_none() || self.percent() >= 50 {
                let near = self.facts.leader.or(self.facts.line).unwrap_or(ctx.origin);
                place = motor
                    .find_cover_near(near, (threat, eye), 0., 180.)
                    .or_else(|| motor.find_cover_near(near, (threat, eye), 179.9, 480.));
            }
        }
        let near_self = |motor: &mut dyn Motor| motor.find_cover(threat, eye, 0., COVER_RADIUS);
        place = place.or_else(|| near_self(motor));
        if place.is_none() && anew {
            // Any cover is better than standing in the open.
            motor.set_tactics(&Tactics {
                fronts: Vec::new(),
                ..tactics.clone()
            });
            place = near_self(motor);
            motor.set_tactics(&tactics);
        }
        let Some(place) = place.filter(|&place| motor.path_to(place, true)) else {
            return Some(TaskStatus::Failed);
        };
        self.low_hint = self.facts.tactics.covers_low(place);
        self.posture = if self.low_hint {
            Posture::Crouching
        } else {
            Posture::Standing
        };
        Some(TaskStatus::Complete)
    }
}

/// The hosted standoff while it is the current behavior.
pub fn running(hosted: &mut Option<Standoff>) -> Option<&mut Standoff> {
    hosted.as_mut().filter(|s| s.running)
}
/// The standoff's turn in BehaviorSelectSchedule: None when it does not run, Some(None) for
/// CAI_BaseNPC's selection.
pub fn turn(
    hosted: &mut Option<Standoff>,
    npc: &mut AiNpc,
    now: f64,
) -> Option<Option<&'static str>> {
    let standoff = hosted.as_mut()?;
    if standoff.can_select(npc) {
        return Some(standoff.select(npc, now));
    }
    make_way(hosted, npc);
    None
}
/// Another behavior took over.
pub fn make_way(hosted: &mut Option<Standoff>, npc: &mut AiNpc) {
    if let Some(standoff) = running(hosted) {
        standoff.end(npc);
    }
}
/// TranslateSchedule after the class's: nobody runs at the enemy.
pub fn translate(hosted: &Option<Standoff>, schedule: String) -> String {
    let runs = hosted.as_ref().is_some_and(|s| s.running);
    if runs && schedule == "SCHED_CHASE_ENEMY" {
        "SCHED_ESTABLISH_LINE_OF_FIRE".into()
    } else {
        schedule
    }
}
/// BuildScheduleTestBits: a new enemy does not keep the NPC from its cover.
pub fn ignored_interrupts(hosted: &Option<Standoff>, npc: &AiNpc) -> Conditions {
    let runs = hosted.as_ref().is_some_and(|s| s.running);
    if runs && npc.schedule.as_deref() == Some("SCHED_TAKE_COVER_FROM_ENEMY") {
        Conditions::of(&[COND_NEW_ENEMY])
    } else {
        Conditions::default()
    }
}

#[cfg(test)]
mod tests;
