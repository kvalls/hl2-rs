//! `--route FILE`: plays a map the way a person does, for playtests beside the retail game. The
//! player walks from place to place with the movement keys, turns the view with a mouse's eased
//! turns, strafes while the view rests on something else, uses things and waits for events of
//! the map. Nothing is teleported or snapped.

use anyhow::{Result, bail};
use glam::{Vec2, Vec3};
use modkit_core::movement::TICK;
use serde::Deserialize;
use std::path::Path;

mod fight;
mod past;
pub use fight::{Arms, Foe};

/// How far ahead on the way the walker aims.
const LOOK_AHEAD: f32 = 72.;
/// The keys are let go this far before a stop; friction takes the rest of the way.
const BRAKING: f32 = 26.;
/// A place on the way counts as passed this near to it.
const PASSING: f32 = 40.;
/// Turning: the speed asked for per degree of error (1/s), its limit (degrees/s) and how fast
/// the hand speeds up or slows down (degrees/s^2).
const TURN_GAIN: f32 = 5.5;
const TURN_SPEED: f32 = 230.;
const TURN_FORCE: f32 = 1500.;
/// How far before a thing somebody stops who walks up to it: within the reach of Use, also when
/// it lies on the floor.
const REACH: f32 = 34.;
/// The view rests on its target within this many degrees.
const ON_TARGET: f32 = 3.;
/// Other movement keys have to fit the way this much better (degrees) before they are pressed.
const KEY_HOLD: f32 = 9.;
/// How long he stands in the next map before the route is done, so that the map's first moments
/// are in the run's log too.
const NEXT_MAP: f64 = 3.;
/// With nobody to fight for this long (s) he fills up the magazine he shot from.
const LULL: f64 = 0.3;
/// Where shots and blows go: from a character's face down to its chest.
const CHEST: Vec3 = Vec3::new(0., 0., -14.);
/// Half as wide as somebody's chest: the view is on him when it is no further off.
const CHEST_WIDTH: f32 = 9.;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Look {
    Place([f32; 3]),
    /// Yaw and pitch (positive up) in degrees, where places move: on a train.
    Direction([f32; 2]),
    /// An entity by its name or class.
    Entity(String),
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Go {
    Place([f32; 2]),
    /// Up to an entity, by its name or class, where it is when the step begins.
    Entity(String),
}

fn patience() -> f64 {
    60.
}

/// One thing to do. The parts apply together: walk to `go` with the view on `look`; once there
/// press Use on it, stay for `wait` seconds and until the event `until` came.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Step {
    pub label: Option<String>,
    pub go: Option<Go>,
    pub look: Option<Look>,
    /// Movement keys (forward, side) held while the step lasts, where places mean nothing: on
    /// a train.
    pub keys: Option<[f32; 2]>,
    #[serde(rename = "use")]
    pub press_use: bool,
    /// Keeps Use pressed for so many seconds: at a wall charger.
    pub hold: f64,
    pub wait: f64,
    /// Part of an entity I/O line, in lower case: `scene_name.start`.
    pub until: Option<String>,
    /// With `use` and `until`: presses Use again after so many seconds without the event, on a
    /// thing that somebody may stand before. Not for what a second press takes back.
    pub again: f64,
    /// Seconds after which a step that does not get done is given up.
    #[serde(default = "patience")]
    pub timeout: f64,
    pub jump: bool,
    /// The jump key stays down for the whole step: up in the water.
    pub rise: bool,
    /// Jumps again and again on the way, until he is up somewhere.
    pub hop: bool,
    /// Strikes or shoots as long as the step lasts.
    pub attack: bool,
    /// Holds the second attack as long as the step lasts: the gravity gun's pull.
    pub attack2: bool,
    /// Fights this character, by its name or class, until it is dead: aims at it and strikes
    /// or shoots. With the same name in `go`, or without a round left, he goes after it.
    pub fight: Option<String>,
    /// Keeps to the route whoever is in sight.
    pub calm: bool,
    /// He stays at the mounted gun he took, and shoots with it at everybody in its range. Without
    /// it (somebody was in the way) he fights as everywhere.
    pub mounted: bool,
    pub crouch: bool,
    pub sprint: bool,
    pub slow: bool,
    /// Puts the player's feet there at once. Only for a stretch that this game cannot walk yet
    /// (a ladder): a playtest walks everything else.
    pub set: Option<[f32; 3]>,
    /// Takes this weapon in hand when the step begins, if he has it.
    pub weapon: Option<String>,
    pub actions: Vec<crate::gameplay::Action>,
}

impl Step {
    /// The place to walk to, as far as it is known.
    fn place(&self) -> Option<Vec2> {
        match self.go {
            Some(Go::Place(place)) => Some(place.into()),
            _ => None,
        }
    }

    /// Whom he goes after, wherever it moves.
    fn chased(&self) -> Option<&String> {
        match &self.go {
            Some(Go::Entity(name)) => self.fight.as_ref().filter(|f| *f == name),
            _ => None,
        }
    }

    /// What he does at once when the step begins.
    pub fn begins_with(&self) -> Vec<crate::gameplay::Action> {
        let take = |name: &String| crate::gameplay::Action::Weapon { name: name.clone() };
        let weapon = self.weapon.iter().map(take);
        self.actions.iter().cloned().chain(weapon).collect()
    }
}

/// What the walker knows about the world this tick.
pub struct Seen<'a> {
    pub map: &'a str,
    pub time: f64,
    pub feet: Vec3,
    pub eye: Vec3,
    pub velocity: Vec3,
    /// Degrees.
    pub yaw: f32,
    pub pitch: f32,
    pub place_of: &'a dyn Fn(&str) -> Option<Vec3>,
    /// Explicit named gaze follows an actor's eyes independently of interaction points.
    pub look_at: &'a dyn Fn(&str) -> Option<Vec3>,
    /// Everybody in sight who could shoot him, nearest first, and whether none of them sees
    /// somebody who stands at a place.
    pub foes: &'a [Foe],
    pub hidden: &'a dyn Fn(Vec3) -> bool,
    /// Whether there is a floor under a place, about as high.
    pub floor: &'a dyn Fn(Vec3) -> bool,
    pub arms: Arms,
    /// Whether he has a mounted gun in his hands.
    pub at_gun: bool,
}

/// What the player's hands do this tick (angles in degrees, side positive to the right).
#[derive(Clone, Debug, Default)]
pub struct Hands {
    pub yaw: f32,
    pub pitch: f32,
    pub forward: f32,
    pub side: f32,
    pub press_use: bool,
    /// Use stays down.
    pub hold_use: bool,
    pub attack: bool,
    pub attack2: bool,
    pub reload: bool,
    pub jump: bool,
    pub crouch: bool,
    /// The weapon he takes in hand.
    pub takes: Option<String>,
    /// The step that starts with this tick.
    pub starts: Option<usize>,
}

/// Walks a route. [`Walker::hear`] takes the map's I/O lines as they come.
pub struct Walker {
    steps: Vec<Step>,
    at: usize,
    /// The map he is in: places mean nothing in another one.
    map: Option<String>,
    /// When the current step began, and when its place was reached.
    since: Option<f64>,
    arrived: Option<f64>,
    from: Vec2,
    /// When Use was pressed in this step.
    used: Option<f64>,
    heard: bool,
    /// Whether he shot or struck since he last reloaded, and when he last did or had somebody
    /// to fight.
    shot: bool,
    busy: f64,
    turning: Vec2,
    keys: (i8, i8),
    past: past::Past,
    fight: fight::Fight,
    /// The weapon his route wants, whether a fight changed what he holds, and when he last
    /// reached for another weapon.
    wanted: Option<String>,
    fought: bool,
    asked: f64,
    /// What went wrong, for the log.
    pub troubles: Vec<String>,
}

pub fn read(path: &Path) -> Result<Walker> {
    let steps: Vec<Step> = serde_json::from_slice(&std::fs::read(path)?)?;
    Walker::new(steps)
}

fn wrap(degrees: f32) -> f32 {
    (degrees + 180.).rem_euclid(360.) - 180.
}

impl Walker {
    pub fn new(steps: Vec<Step>) -> Result<Self> {
        if steps.is_empty() {
            bail!("a route needs at least one step");
        }
        let finite = |v: &[f32]| v.iter().all(|n| n.is_finite());
        for (index, step) in steps.iter().enumerate() {
            let look = match &step.look {
                Some(Look::Place(place)) => finite(place),
                Some(Look::Direction(angles)) => finite(angles),
                Some(Look::Entity(name)) => !name.is_empty(),
                None => true,
            };
            if !look
                || step.place().is_some_and(|place| !place.is_finite())
                || step.set.is_some_and(|set| !finite(&set))
                || step.keys.is_some_and(|k| !k.iter().all(|k| k.abs() <= 1.))
                || step.actions.iter().any(|a| !a.valid())
            {
                bail!("route step {index} is invalid");
            }
        }
        Ok(Self {
            steps,
            at: 0,
            map: None,
            since: None,
            arrived: None,
            from: Vec2::ZERO,
            used: None,
            heard: false,
            shot: false,
            busy: 0.,
            turning: Vec2::ZERO,
            keys: (0, 0),
            past: Default::default(),
            fight: Default::default(),
            wanted: None,
            fought: false,
            asked: 0.,
            troubles: Vec::new(),
        })
    }

    pub fn done(&self) -> bool {
        self.at >= self.steps.len()
    }

    /// The current step and its number.
    pub fn step(&self) -> Option<(usize, &Step)> {
        self.steps.get(self.at).map(|step| (self.at, step))
    }

    /// How far away somebody may be whom he takes on; `at_gun`: he has a mounted gun.
    pub fn range(&self, at_gun: bool) -> f32 {
        let mounted = at_gun && self.step().is_some_and(|(_, step)| step.mounted);
        [fight::FAR, fight::MOUNTED_FAR][usize::from(mounted)]
    }

    /// Leaves the rest of the way out.
    pub fn end(&mut self, why: &str) {
        if !self.done() {
            self.trouble(format!("step {}: {why}", self.at));
            self.at = self.steps.len();
        }
    }

    /// What did not go as the route says, in the run's log too.
    fn trouble(&mut self, what: String) {
        eprintln!("Route: {what}");
        self.troubles.push(what);
    }

    /// I/O lines of the map since the last tick.
    pub fn hear(&mut self, lines: &[String]) {
        let Some(event) = self.steps.get(self.at).and_then(|s| s.until.as_deref()) else {
            return;
        };
        self.heard |= self.since.is_some()
            && lines
                .iter()
                .any(|line| line.to_ascii_lowercase().contains(event));
    }

    /// Past a level change nothing of the route counts any more, and the map's clock starts anew.
    fn arrives(&mut self, seen: &Seen) {
        if self.map.as_deref() == Some(seen.map) {
            return;
        }
        let first = self.map.replace(seen.map.to_owned()).is_none();
        if first || self.done() {
            return;
        }
        self.steps.truncate(self.at);
        self.steps.push(Step {
            label: Some("next map".to_owned()),
            wait: NEXT_MAP,
            timeout: 2. * NEXT_MAP,
            ..Step::default()
        });
        self.since = None;
    }

    /// The next tick's input; `None` once the route is done.
    pub fn tick(&mut self, seen: &Seen) -> Option<Hands> {
        let mut hands = Hands::default();
        self.arrives(seen);
        if self.since.is_none() && !self.done() {
            self.begin(seen);
            hands.starts = Some(self.at);
        }
        while !self.done() && self.finished(seen) {
            self.at += 1;
            if self.done() {
                break;
            }
            self.begin(seen);
            hands.starts = Some(self.at);
        }
        let step = self.steps.get(self.at)?.clone();
        let mounted = Seen {
            arms: Arms::mounted(),
            ..*seen
        };
        let stays = step.mounted && seen.at_gun;
        let seen = if stays { &mounted } else { seen };
        let act = self.reflex(seen, &step);
        hands.takes = self.reaches_for(seen, &step, act.is_some());
        // Without a round left he has to walk up to whomever the step names, on his own floor.
        let on_his_floor = |place: &Vec3| (place.z - seen.feet.z).abs() < fight::CHARGE_UP;
        let dry = || {
            let named = step.fight.as_ref().filter(|_| seen.arms.gun.is_none())?;
            (seen.place_of)(named).filter(on_his_floor)
        };
        let chased = match step.chased() {
            Some(name) => (seen.place_of)(name),
            None => dry(),
        };
        let way = match (act, chased) {
            (Some(act), _) if act.walks_on => act.way.or_else(|| self.way(seen.feet.truncate())),
            (Some(act), _) => act.way,
            (None, Some(place)) => {
                let to = place.truncate() - seen.feet.truncate();
                (to.length() > REACH + 6.).then(|| to.normalize())
            }
            (None, None) => self.way(seen.feet.truncate()),
        };
        hands.attack = step.attack && act.is_none();
        hands.attack2 = step.attack2 && act.is_none();
        self.turn(seen, (&step, act), way, &mut hands);
        if act.is_some_and(|act| !act.walks_on) {
            self.past.rests(seen.time);
        }
        self.press_keys(seen, way, &mut hands);
        if let Some([forward, side]) = step.keys {
            (hands.forward, hands.side) = (forward, side);
        }
        let resting = self.turning.length() < 25.;
        let again = |at: f64| step.again > 0. && !self.heard && seen.time - at >= step.again;
        let due = step.press_use && self.used.is_none_or(again) && act.is_none();
        hands.press_use = due && self.arrived.is_some() && resting;
        self.used = hands.press_use.then_some(seen.time).or(self.used);
        hands.hold_use = self.used.is_some_and(|at| seen.time - at < step.hold);
        let shoots = hands.attack || act.is_some_and(|act| act.shoots);
        hands.reload = self.reloads(seen, &step, shoots);
        Some(hands)
    }

    /// Whoever stands in sight and could shoot him comes before the route, whose step waits.
    fn reflex(&mut self, seen: &Seen, step: &Step) -> Option<fight::Act> {
        let jumps = step.jump || step.hop || step.rise;
        let busy = step.keys.is_some() || step.set.is_some() || jumps || step.calm;
        if busy || step.chased().is_some() {
            return None;
        }
        let here = (seen.time, seen.feet);
        let act = (self.fight).tick(here, seen.foes, (seen.hidden, seen.floor), &seen.arms)?;
        let waits = |at: f64| at + f64::from(TICK);
        self.since = self.since.map(waits);
        self.arrived = self.arrived.map(waits);
        // Back to the charger afterwards.
        self.used = self.used.filter(|_| step.hold <= 0.);
        Some(act)
    }

    /// What he takes in hand now: a gun for a fight, and what his route wants again once he
    /// strikes or fights with it.
    fn reaches_for(&mut self, seen: &Seen, step: &Step, fights: bool) -> Option<String> {
        const AGAIN: f64 = 0.7;
        let stays = step.mounted && seen.at_gun;
        self.fought |= fights && !stays;
        if stays || !fights && !step.attack && step.fight.is_none() {
            return None;
        }
        let gun = || (seen.arms.gun.clone()).or_else(|| Some("weapon_crowbar".into()));
        let want = if fights { gun() } else { self.wanted.clone() };
        let want = want.filter(|_| self.fought);
        let Some(want) = want.filter(|want| *want != seen.arms.weapon) else {
            self.fought &= fights;
            return None;
        };
        let now = seen.time - self.asked >= AGAIN;
        self.asked = if now { seen.time } else { self.asked };
        now.then_some(want)
    }

    /// Whether he reloads now: he shot, and nobody he fights has been there for a moment (a
    /// step without `fight` takes him behind cover). A full magazine ignores the key.
    fn reloads(&mut self, seen: &Seen, step: &Step, attacks: bool) -> bool {
        let foe = (step.fight.as_ref()).is_some_and(|name| (seen.place_of)(name).is_some());
        self.shot |= attacks;
        if attacks || foe {
            self.busy = seen.time;
        }
        let empty = seen.arms.rounds == Some(0);
        let now = self.shot && (seen.time - self.busy > LULL || empty);
        self.shot &= !now;
        now
    }

    fn begin(&mut self, seen: &Seen) {
        self.since = Some(seen.time);
        self.arrived = None;
        self.from = seen.feet.truncate();
        self.used = None;
        self.heard = false;
        if let Some(weapon) = &self.steps[self.at].weapon {
            (self.wanted, self.fought) = (Some(weapon.clone()), false);
        }
        if self.steps[self.at].chased().is_some() {
            return;
        }
        if let Some(Go::Entity(name)) = &self.steps[self.at].go {
            if let Some(thing) = (seen.place_of)(name).map(|place| place.truncate()) {
                let before = (thing - self.from).normalize_or_zero() * REACH;
                self.steps[self.at].go = Some(Go::Place((thing - before).into()));
            } else {
                let what = format!("step {}: there is no {name}", self.at);
                self.trouble(what);
            }
        }
    }

    /// Whether the way goes on after the current step without a stop.
    fn passes(&self) -> bool {
        let step = &self.steps[self.at];
        step.wait <= 0.
            && step.until.is_none()
            && !step.press_use
            && step.fight.is_none()
            && (self.steps.get(self.at + 1)).is_some_and(|s| s.place().is_some())
    }

    fn finished(&mut self, seen: &Seen) -> bool {
        let step = &self.steps[self.at];
        let since = self.since.unwrap_or(seen.time);
        if let (Some(go), None) = (step.place(), self.arrived) {
            let left = go - seen.feet.truncate();
            let near = if self.passes() { PASSING } else { BRAKING };
            // Past the place, square to the way there, counts too: nobody turns back for it.
            let way = go - self.from;
            let past = self.passes() && way.dot(left) <= 0. && left.length() < 3. * PASSING;
            if left.length() < near || past {
                self.arrived = Some(seen.time);
            }
        } else if self.arrived.is_none() {
            self.arrived = Some(seen.time);
        }
        let late = seen.time - since > step.timeout;
        let there = self.arrived.is_some_and(|at| seen.time - at >= step.wait);
        let done = there
            && (!step.press_use || self.used.is_some_and(|at| seen.time - at >= step.hold))
            && (step.until.is_none() || self.heard)
            && (step.fight.as_ref()).is_none_or(|name| (seen.place_of)(name).is_none());
        if late && !done {
            let name = step.label.clone().unwrap_or_default();
            self.trouble(format!(
                "step {} {name} given up after {} s at {:.0} {:.0}",
                self.at, step.timeout, seen.feet.x, seen.feet.y
            ));
        }
        done || late
    }

    /// The direction to walk: along the way a little ahead, over the next places if it goes on.
    fn way(&self, feet: Vec2) -> Option<Vec2> {
        if self.arrived.is_some() {
            return None;
        }
        let mut from = self.from;
        let mut ahead = LOOK_AHEAD;
        for (index, step) in self.steps.iter().enumerate().skip(self.at) {
            let to = step.place()?;
            let line = to - from;
            let length = line.length();
            let along = if index == self.at && length > 0. {
                ((feet - from).dot(line) / length).clamp(0., length)
            } else {
                0.
            };
            let last =
                step.wait > 0. || step.until.is_some() || step.press_use || step.fight.is_some();
            let goes_on = (self.steps.get(index + 1)).is_some_and(|s| s.place().is_some());
            if along + ahead <= length || last || !goes_on {
                let point = from + line.normalize_or_zero() * (along + ahead).min(length);
                return Some((point - feet).normalize_or_zero());
            }
            ahead -= length - along;
            from = to;
        }
        None
    }

    /// Turns the view like a hand on a mouse: quicker the further off it is, never at once.
    fn turn(
        &mut self,
        seen: &Seen,
        (step, act): (&Step, Option<fight::Act>),
        way: Option<Vec2>,
        hands: &mut Hands,
    ) {
        let towards = |target: Vec3| {
            let to = target - seen.eye;
            let flat = to.truncate().length();
            // Something underfoot has no direction.
            (flat > 4.).then(|| {
                Vec2::new(
                    to.y.atan2(to.x).to_degrees(),
                    to.z.atan2(flat).to_degrees().clamp(-89., 89.),
                )
            })
        };
        let ahead = way.map(|way| Vec2::new(way.y.atan2(way.x).to_degrees(), 0.));
        let foe = step.fight.as_ref().and_then(|name| (seen.place_of)(name));
        let foe = match act {
            Some(act) => act.shoots.then_some(act.look - CHEST),
            None => foe,
        };
        let wanted = match &step.look {
            _ if act.is_some() => act.and_then(|act| towards(act.look)),
            Some(Look::Place(place)) => towards(Vec3::from(*place)),
            Some(Look::Direction(angles)) => Some(Vec2::from(*angles)),
            Some(Look::Entity(name)) => (seen.look_at)(name).map_or(ahead, towards),
            None => foe.map_or(ahead, |place| towards(place + CHEST)),
        };
        let error = wanted.map_or(Vec2::ZERO, |w| {
            Vec2::new(wrap(w.x - seen.yaw), w.y - seen.pitch)
        });
        let asked = (error * TURN_GAIN).clamp_length_max(TURN_SPEED);
        self.turning += (asked - self.turning).clamp_length_max(TURN_FORCE * TICK);
        let resting = error.length() < 0.05 && self.turning.length() < 0.5;
        if resting {
            self.turning = Vec2::ZERO;
        }
        hands.yaw = wrap(seen.yaw + self.turning.x * TICK);
        hands.pitch = (seen.pitch + self.turning.y * TICK).clamp(-89., 89.);
        if let Some(foe) = foe {
            let wide = (CHEST_WIDTH / foe.distance(seen.eye)).atan().to_degrees();
            let aimed = error.length() < wide.max(ON_TARGET / 2.);
            let (often, down) = fight::trigger(&seen.arms);
            hands.attack |= aimed && (seen.time * often).fract() < down;
        }
        // Someone who wants to use a thing looks at it first.
        if step.press_use && error.length() > ON_TARGET {
            self.turning = self.turning.clamp_length_min(26.);
        }
    }

    /// The movement keys nearest to the way as the view stands, held as long as they fit.
    fn press_keys(&mut self, seen: &Seen, way: Option<Vec2>, hands: &mut Hands) {
        let Some(way) = way else {
            self.keys = (0, 0);
            self.past.rests(seen.time);
            return;
        };
        let angle = wrap(way.y.atan2(way.x).to_degrees() - hands.yaw);
        let off = |keys: (i8, i8)| {
            let pressed = f32::from(-keys.1).atan2(f32::from(keys.0)).to_degrees();
            wrap(angle - pressed).abs()
        };
        const KEYS: [(i8, i8); 8] = [
            (1, 0),
            (1, -1),
            (0, -1),
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ];
        let best = KEYS
            .into_iter()
            .min_by(|a, b| off(*a).total_cmp(&off(*b)))
            .expect("eight directions");
        if self.keys == (0, 0) || off(best) + KEY_HOLD < off(self.keys) {
            self.keys = best;
        }
        let speed = seen.velocity.truncate().length();
        let (tries, held_up) = self.past.tick(seen.time, seen.feet.truncate(), speed);
        if held_up {
            self.trouble(format!(
                "held up at {:.0} {:.0}, step {}",
                seen.feet.x, seen.feet.y, self.at
            ));
        }
        hands.forward = f32::from(self.keys.0);
        hands.side = f32::from(self.keys.1);
        match tries {
            Some(past::Try::Side(side)) => (hands.forward, hands.side) = (0., f32::from(side)),
            Some(past::Try::Over { jump, crouch }) => (hands.jump, hands.crouch) = (jump, crouch),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(json: serde_json::Value, seconds: f32, event: (f64, &str)) -> Vec<(Vec2, Hands)> {
        walk_on(json, seconds, event, f64::MAX)
    }

    /// Runs a route on an open floor at the walking speed; every tick's position and hands. At
    /// `next_map` the level changes.
    fn walk_on(
        json: serde_json::Value,
        seconds: f32,
        event: (f64, &str),
        next_map: f64,
    ) -> Vec<(Vec2, Hands)> {
        let mut walker = Walker::new(serde_json::from_value(json).unwrap()).unwrap();
        let (mut feet, mut velocity) = (Vec3::ZERO, Vec3::ZERO);
        let (mut yaw, mut pitch) = (0., 0.);
        let mut trail = Vec::new();
        for tick in 0..(seconds / TICK) as u32 {
            let time = f64::from(tick) * f64::from(TICK);
            if (time - event.0).abs() < 0.007 {
                walker.hear(&[event.1.to_string()]);
            }
            let statue = |name: &str| match name {
                "statue" => Some(Vec3::new(200., 300., 64.)),
                "balcony" => Some(Vec3::new(200., 300., 192.)),
                _ => None,
            };
            let Some(hands) = walker.tick(&Seen {
                map: if time < next_map { "here" } else { "there" },
                time: if time < next_map {
                    time
                } else {
                    time - next_map
                },
                feet,
                eye: feet + Vec3::Z * 64.,
                velocity,
                yaw,
                pitch,
                place_of: &statue,
                look_at: &|name| match name {
                    "observer" => Some(Vec3::new(100., 0., 164.)),
                    _ => statue(name),
                },
                foes: &[],
                hidden: &|_| false,
                floor: &|_| true,
                arms: Arms::default(),
                at_gun: false,
            }) else {
                break;
            };
            (yaw, pitch) = (hands.yaw, hands.pitch);
            let (sin, cos) = yaw.to_radians().sin_cos();
            let wish =
                Vec3::new(cos, sin, 0.) * hands.forward + Vec3::new(sin, -cos, 0.) * hands.side;
            velocity += (wish.normalize_or_zero() * 190. - velocity) * 0.12;
            feet += velocity * TICK;
            trail.push((feet.truncate(), hands));
        }
        assert!(walker.troubles.is_empty(), "{:?}", walker.troubles);
        trail
    }

    #[test]
    fn a_route_is_walked_round_a_corner_with_eased_turns() {
        let trail = walk(
            serde_json::json!([{"go": [400, 0]}, {"go": [400, 400]}, {"go": [0, 400], "wait": 0.5}]),
            20.,
            (99., ""),
        );
        let end = trail.last().unwrap().0;
        assert!(end.distance(Vec2::new(0., 400.)) < 20., "stops at {end}");
        // The corners are cut a little, not missed.
        for corner in [Vec2::new(400., 0.), Vec2::new(400., 400.)] {
            let near = trail
                .iter()
                .map(|t| t.0.distance(corner))
                .fold(999., f32::min);
            assert!(near < 40., "{near} from {corner}");
        }
        let speed = |a: &Hands, b: &Hands| wrap(b.yaw - a.yaw) / TICK;
        let speeds: Vec<f32> = trail.windows(2).map(|w| speed(&w[0].1, &w[1].1)).collect();
        assert!(speeds.iter().all(|s| s.abs() <= TURN_SPEED + 1.));
        let jerks = speeds.windows(2).map(|s| (s[1] - s[0]).abs());
        assert!(jerks.fold(0., f32::max) <= TURN_FORCE * TICK + 1.);
    }

    #[test]
    fn a_route_ends_soon_after_a_level_change() {
        let route = serde_json::json!([{"go": [900, 0]}, {"go": [900, 900]}, {"go": [0, 900]}]);
        let trail = walk_on(route, 60., (99., ""), 2.);
        let seconds = trail.len() as f32 * TICK;
        assert!((4.9..5.3).contains(&seconds), "ends after {seconds} s");
        let after = &trail[(2. / TICK) as usize + 1..];
        assert!(
            after
                .iter()
                .all(|(_, hands)| hands.forward == 0. && hands.side == 0.)
        );
    }

    #[test]
    fn a_named_look_tracks_the_face_independently_of_the_interaction_point() {
        let trail = walk(
            serde_json::json!([{"look": "observer", "wait": 2.0}]),
            3.,
            (99., ""),
        );
        let (at, hands) = trail.last().unwrap();
        assert_eq!(*at, Vec2::ZERO);
        assert!((hands.pitch - 45.).abs() < 0.1, "{}", hands.pitch);
    }

    #[test]
    fn the_view_rests_on_a_statue_while_the_feet_strafe_past() {
        let trail = walk(
            serde_json::json!([{"go": [400, 0], "look": "statue", "wait": 0.1}]),
            10.,
            (99., ""),
        );
        let (feet, hands) = &trail[trail.len() / 2];
        let to = Vec2::new(200., 300.) - *feet;
        let bearing = to.y.atan2(to.x).to_degrees();
        assert!(
            wrap(hands.yaw - bearing).abs() < 12.,
            "{} {bearing}",
            hands.yaw
        );
        assert_eq!(hands.side, 1., "the way lies to the right of the view");
        assert!(trail.last().unwrap().0.distance(Vec2::new(400., 0.)) < 30.);
    }

    #[test]
    fn somebody_who_walks_up_to_a_thing_stops_within_reach_of_it() {
        let trail = walk(
            serde_json::json!([{"go": [100, 150]}, {"go": "statue", "look": "statue", "use": true}]),
            10.,
            (99., ""),
        );
        let (feet, hands) = trail.last().unwrap();
        let left = feet.distance(Vec2::new(200., 300.));
        assert!((20. ..70.).contains(&left), "{left}");
        assert!(hands.press_use);
    }

    #[test]
    fn without_a_round_he_goes_after_whom_the_step_names_wherever_it_leads() {
        let steps = serde_json::json!([{"go": [0, 400], "fight": "statue", "timeout": 9}]);
        let trail = walk(steps, 6., (99., ""));
        let near = trail.last().unwrap().0.distance(Vec2::new(200., 300.));
        assert!(near < REACH + 20., "{near} from him");
        // For somebody on the floor above he goes where the step says, to the stairs.
        let steps = serde_json::json!([{"go": [0, 400], "fight": "balcony", "timeout": 9}]);
        let feet = walk(steps, 6., (99., "")).last().unwrap().0;
        assert!(feet.distance(Vec2::new(0., 400.)) < BRAKING, "{feet}");
    }

    #[test]
    fn use_stays_down_at_a_charger() {
        let trail = walk(
            serde_json::json!([{"look": "statue", "use": true, "hold": 1.5}]),
            10.,
            (99., ""),
        );
        let held = trail.iter().filter(|(_, hands)| hands.hold_use).count() as f32 * TICK;
        assert!((1.45..1.55).contains(&held), "{held}");
        assert_eq!(trail.iter().filter(|(_, h)| h.press_use).count(), 1);
    }

    #[test]
    fn a_route_that_ends_early_says_where() {
        let mut walker = Walker::new(vec![Step::default(), Step::default()]).unwrap();
        walker.end("he died");
        walker.end("again");
        assert!(walker.done());
        assert_eq!(walker.troubles, ["step 0: he died"]);
    }

    #[test]
    fn a_step_can_begin_with_a_weapon_in_hand() {
        let step: Step =
            serde_json::from_str(r#"{"weapon": "weapon_crowbar", "wait": 1.0}"#).unwrap();
        let crowbar = |a: &crate::gameplay::Action| matches!(a, crate::gameplay::Action::Weapon { name } if name == "weapon_crowbar");
        assert!(step.begins_with().iter().all(crowbar));
        assert_eq!(step.begins_with().len(), 1);
    }

    #[test]
    fn a_fight_goes_on_until_the_other_is_dead() {
        let route = serde_json::json!([
            {"fight": "statue", "go": "statue", "timeout": 9.0},
            {"fight": "nobody"},
            {"go": [0, 0]}
        ]);
        let mut walker = Walker::new(serde_json::from_value(route).unwrap()).unwrap();
        let mut feet = Vec3::ZERO;
        let (mut yaw, mut pitch, mut pulls, mut held) = (0., 0., 0, false);
        let mut reloads = Vec::new();
        for tick in 0..400 {
            let time = f64::from(tick) * f64::from(TICK);
            // Somebody walks away from him and falls after five seconds.
            let foe = Vec3::new(200., 100. + time as f32 * 20., 62.);
            let place = |name: &str| (name == "statue" && time < 5.).then_some(foe);
            let seen = Seen {
                map: "here",
                time,
                feet,
                eye: feet + Vec3::Z * 64.,
                velocity: Vec3::X * 190.,
                yaw,
                pitch,
                place_of: &place,
                look_at: &place,
                foes: &[],
                hidden: &|_| false,
                floor: &|_| true,
                arms: Arms::default(),
                at_gun: false,
            };
            let hands = walker.tick(&seen).unwrap();
            (yaw, pitch) = (hands.yaw, hands.pitch);
            let turned = glam::Mat2::from_angle(yaw.to_radians());
            let pressed = turned * Vec2::new(hands.forward, -hands.side);
            feet += (pressed.normalize_or_zero() * 190. * TICK).extend(0.);
            pulls += i32::from(hands.attack && !held);
            held = hands.attack;
            reloads.extend(hands.reload.then_some(time));
            assert_eq!(walker.at, if time < 5. { 0 } else { 2 }, "at {time}");
            if (4.0..4.99).contains(&time) {
                let away = foe.truncate().distance(feet.truncate());
                assert!((25. ..60.).contains(&away), "{away} at {time}");
            }
        }
        assert!((15..26).contains(&pulls), "{pulls}");
        // Once, as soon as the other has fallen.
        assert_eq!(reloads.len(), 1, "{reloads:?}");
        assert!((5.2..5.5).contains(&reloads[0]), "{reloads:?}");
        assert!(walker.troubles.is_empty(), "{:?}", walker.troubles);
    }

    #[test]
    fn use_is_pressed_again_until_the_event_comes() {
        let step = serde_json::json!({"go": "statue", "look": "statue", "use": true, "again": 1.0,
            "until": "gun.taken", "timeout": 30});
        let trail = walk(
            serde_json::json!([step, {"wait": 2.}]),
            30.,
            (6., "Gun.Taken"),
        );
        let pressed = |t: &(Vec2, Hands)| t.1.press_use;
        let presses: Vec<usize> = (0..trail.len()).filter(|&i| pressed(&trail[i])).collect();
        assert!(presses.len() >= 3, "{presses:?}");
        assert!(presses.windows(2).all(|p| p[1] - p[0] >= 66), "{presses:?}");
        assert!(presses.iter().all(|&at| at as f32 * TICK < 6.1));
    }

    #[test]
    fn whom_he_cannot_hurt_he_shoots_at_in_passing() {
        let steps = serde_json::json!([{"go": [900, 0]}]);
        let mut walker = Walker::new(serde_json::from_value(steps).unwrap()).unwrap();
        let foes = [Foe {
            id: 1,
            at: Vec3::new(0., 300., 60.),
        }];
        let arms = Arms {
            weapon: "weapon_pistol".into(),
            rounds: Some(9),
            gun: Some("weapon_pistol".into()),
            health: 100.,
        };
        let mut keys_at = |time: f64, yaw: f32| {
            let hands = walker.tick(&Seen {
                map: "here",
                time,
                feet: Vec3::ZERO,
                eye: Vec3::Z * 64.,
                velocity: Vec3::ZERO,
                yaw,
                pitch: 0.,
                place_of: &|_| None,
                look_at: &|_| None,
                foes: &foes,
                hidden: &|_| false,
                floor: &|_| true,
                arms: arms.clone(),
                at_gun: false,
            });
            let hands = hands.unwrap();
            (hands.yaw, (hands.forward, hands.side))
        };
        let mut yaw = 0.;
        for tick in 0..400 {
            let time = f64::from(tick) * f64::from(TICK);
            let keys;
            (yaw, keys) = keys_at(time, yaw);
            // First he stands and shoots, then he strafes to the right, along his way.
            if time < 3.9 {
                assert_eq!(keys, (0., 0.), "{time}");
            } else if (4.2..4.5).contains(&time) {
                assert_eq!(keys, (0., 1.), "{time}");
            }
        }
        assert!((yaw - 90.).abs() < 2., "{yaw}");
    }

    #[test]
    fn a_step_waits_for_its_event_and_gives_up_in_time() {
        let route = serde_json::json!([{"until": "door.open", "timeout": 3.0}, {"wait": 0.1}]);
        let line = "(1.50) input relay: Door.Open()";
        let trail = walk(route.clone(), 10., (1.5, line));
        let heard = trail.len() as f32 * TICK;
        assert!((1.55..1.75).contains(&heard), "{heard}");
        let mut walker = Walker::new(serde_json::from_value(route).unwrap()).unwrap();
        let nowhere = |_: &str| None;
        let seen = |time| Seen {
            map: "here",
            time,
            feet: Vec3::ZERO,
            eye: Vec3::Z,
            velocity: Vec3::ZERO,
            yaw: 0.,
            pitch: 0.,
            place_of: &nowhere,
            look_at: &nowhere,
            foes: &[],
            hidden: &|_| false,
            floor: &|_| true,
            arms: Arms::default(),
            at_gun: false,
        };
        assert!(walker.tick(&seen(0.)).is_some());
        walker.tick(&seen(3.1));
        assert_eq!((walker.at, walker.troubles.len()), (1, 1));
    }
}
