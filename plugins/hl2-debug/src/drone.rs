//! `drone`: a flying body for an agent, with its own name, colour and point of view. It is a
//! ghost: no entity of the map, so nothing hits it, sees it, saves it or is triggered by it.
//! An agent asks what is around it in tiers, cheapest first: numbers (`pos`, `map`, `npc`),
//! shapes (`geometry`), a rough picture (`picture low`) and a full one (`picture full`). This is
//! the portable part: the command, the roster and how a body flies. `crate::bevy::drones` puts
//! it in the game.
use crate::commands::{Host, Request};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use source_ui::console::command::{Arg, Outcome, Spec};

pub mod silhouette;
pub mod survey;

pub const COMMAND: &str = "drone";
/// How the lines of its answers start.
pub const PREFIX: &str = "drone";
/// Most drones at once.
pub const LIMIT: usize = 8;
/// How far `map`, `npc` and `geometry` look without a radius, in units.
const RADIUS: f32 = 512.;
/// Its field of view: 75 degrees across a 4:3 frame, as the player's.
pub const VERTICAL_FOV: f32 = 1.044_412_8;
const FARTHEST: f32 = 65536.;
const LONGEST_NAME: usize = 24;

/// Whose drone it is, which gives it its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Claude,
    Agy,
    Codex,
    Opencode,
}

impl Theme {
    const ALL: [(Self, &'static [&'static str]); 4] = [
        (Self::Claude, &["claude"]),
        (Self::Agy, &["agy", "antigravity"]),
        (Self::Codex, &["codex"]),
        (Self::Opencode, &["opencode"]),
    ];

    /// The theme a word names.
    fn named(word: &str) -> Option<Self> {
        let named = |names: &[&str]| names.iter().any(|n| n.eq_ignore_ascii_case(word));
        Self::ALL.iter().find(|(_, n)| named(n)).map(|t| t.0)
    }

    /// The theme of a drone called `name`: that of the agent the name starts with.
    fn of_name(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        let starts = |names: &[&str]| names.iter().any(|n| name.starts_with(n));
        Self::ALL.iter().find(|(_, n)| starts(n)).map(|t| t.0)
    }

    /// What its body's textures are multiplied by (linear).
    pub const fn tint(self) -> [f32; 3] {
        match self {
            Self::Claude => [2.8, 1.25, 0.3],
            Self::Agy => [0.22, 0.72, 3.0],
            Self::Codex => [2.8, 2.8, 2.8],
            Self::Opencode => [0.1, 0.1, 0.1],
        }
    }

    /// Its name tag's colour (sRGB).
    pub const fn label(self) -> [f32; 3] {
        match self {
            Self::Claude => [0.95, 0.52, 0.30],
            Self::Agy => [0.35, 0.65, 1.0],
            Self::Codex => [1.0, 1.0, 1.0],
            Self::Opencode => [0.62, 0.62, 0.62],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Low,
    Full,
}

impl Quality {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Full => "full",
        }
    }
}

/// What one drone is asked. Angles are in degrees as `setang` takes them: pitch down, yaw.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    Go {
        to: [f32; 3],
        angles: Option<[f32; 2]>,
    },
    Look([f32; 3]),
    Turn([f32; 2]),
    /// Stays at the player's side, looking where they look.
    Follow,
    Stay,
    Pos,
    Map(f32),
    Npc(f32),
    Geometry(f32, survey::Kinds),
    Picture {
        quality: Quality,
        force: bool,
    },
    Watch,
    /// What its agent is doing, shown under its name; empty for nothing.
    Status(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    List,
    Spawn {
        name: String,
        theme: Theme,
        at: Option<[f32; 3]>,
    },
    Remove(String),
    RemoveAll,
    WatchOff,
    Order(String, Order),
}

/// In place of a drone's name: the player's own view, for a picture without the drones.
pub const PLAYER: &str = "player";

const VERBS: &[&str] = &[
    "spawn", "remove", "go", "look", "turn", "follow", "stay", "pos", "map", "npc", "geometry",
    "picture", "watch", "status",
];

pub const fn spec<C: Host>() -> Spec<C> {
    Spec {
        name: COMMAND,
        help: "drone [spawn <name> [claude|agy|codex|opencode] [x y z] | remove <name|all> | go <name> x y z [pitch yaw] | look <name> x y z | turn <name> pitch yaw | follow <name> | stay <name> | pos <name> | map <name> [radius] | npc <name> [radius] | geometry <name> [radius] [brushes|props|colliders|decals] | picture <name|player> [low|full] [force] | watch <name|off> | status <name> [text]]: an agent's flying point of view; alone, list them",
        args: &[
            Arg::Values(VERBS),
            Arg::Free,
            Arg::Free,
            Arg::Free,
            Arg::Free,
            Arg::Free,
            Arg::Free,
        ],
        run: run::<C>,
        value: None,
        setting: None,
    }
}

fn run<C: Host>(console: &mut C, _spec: &Spec<C>, args: &[String]) -> Outcome<C::Effect> {
    match parse(args) {
        Ok(command) => Ok(Some(C::effect(Request::Drone(command)))),
        Err(error) => {
            console.log(format!("{PREFIX}: {error}"));
            Ok(None)
        }
    }
}

fn numbers<const N: usize>(words: &[String]) -> Option<[f32; N]> {
    let words: &[String; N] = words.try_into().ok()?;
    let mut out = [0.; N];
    for (out, word) in out.iter_mut().zip(words) {
        *out = word
            .parse()
            .ok()
            .filter(|v: &f32| v.is_finite() && v.abs() < FARTHEST)?;
    }
    Some(out)
}

/// The command in the words after `drone`, or what is wrong with them.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some((verb, rest)) = args.split_first() else {
        return Ok(Command::List);
    };
    let verb = verb.to_ascii_lowercase();
    let Some((name, rest)) = rest.split_first() else {
        if verb == "list" {
            return Ok(Command::List);
        }
        return Err(match VERBS.contains(&verb.as_str()) {
            true => format!("{verb} needs a drone's name"),
            false => format!("unknown word {verb}; one of {}", VERBS.join(", ")),
        });
    };
    let name = name.to_ascii_lowercase();
    match (verb.as_str(), name.as_str(), rest) {
        ("spawn", ..) => return spawn(name, rest),
        ("remove", "all", []) => return Ok(Command::RemoveAll),
        ("remove", _, []) => return Ok(Command::Remove(name)),
        ("watch", "off", []) => return Ok(Command::WatchOff),
        _ => {}
    }
    let order = order(&verb, rest).ok_or_else(|| usage(&verb))?;
    Ok(Command::Order(name, order))
}

fn usage(verb: &str) -> String {
    let form = match verb {
        "go" => "go <name> <x> <y> <z> [<pitch> <yaw>]",
        "look" => "look <name> <x> <y> <z>",
        "turn" => "turn <name> <pitch> <yaw>",
        "map" | "npc" => return format!("usage: drone {verb} <name> [radius]"),
        "geometry" => "geometry <name> [radius] [brushes|props|colliders|decals ...]",
        "picture" => "picture <name|player> [low|full] [force]",
        "watch" => "watch <name|off>",
        "status" => "status <name> [text]",
        _ if VERBS.contains(&verb) => return format!("usage: drone {verb} <name>"),
        _ => return format!("unknown word {verb}; one of {}", VERBS.join(", ")),
    };
    format!("usage: drone {form}")
}

fn spawn(name: String, rest: &[String]) -> Result<Command, String> {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    if name.len() > LONGEST_NAME
        || !name.chars().all(plain)
        || matches!(&*name, "all" | "off" | PLAYER)
    {
        return Err(format!(
            "a name has up to {LONGEST_NAME} letters, digits, - and _"
        ));
    }
    let (theme, rest) = match rest.split_first() {
        Some((word, after)) if word.parse::<f32>().is_err() => (
            Some(Theme::named(word).ok_or_else(|| format!("unknown agent {word}"))?),
            after,
        ),
        _ => (None, rest),
    };
    let theme = theme.or_else(|| Theme::of_name(&name)).ok_or(
        "whose drone is it? drone spawn <name> <claude|agy|codex|opencode>, or start the name with one",
    )?;
    let at = match rest {
        [] => None,
        rest => Some(numbers(rest).ok_or("spawn takes a point as x y z")?),
    };
    Ok(Command::Spawn { name, theme, at })
}

fn radius(word: &str) -> Option<f32> {
    word.parse().ok().filter(|r| (1. ..=FARTHEST).contains(r))
}

fn order(verb: &str, rest: &[String]) -> Option<Order> {
    let around = || match rest {
        [] => Some(RADIUS),
        [word] => radius(word),
        _ => None,
    };
    Some(match (verb, rest) {
        ("go", [_, _, _]) => Order::Go {
            to: numbers(rest)?,
            angles: None,
        },
        ("go", [to @ .., _, _]) => Order::Go {
            to: numbers(to)?,
            angles: Some(numbers(&rest[to.len()..])?),
        },
        ("look", _) => Order::Look(numbers(rest)?),
        ("turn", _) => Order::Turn(numbers(rest)?),
        ("follow", []) => Order::Follow,
        ("stay", []) => Order::Stay,
        ("pos", []) => Order::Pos,
        ("watch", []) => Order::Watch,
        ("status", words) => Order::Status(short_status(&words.join(" "))),
        ("map", _) => Order::Map(around()?),
        ("npc", _) => Order::Npc(around()?),
        ("geometry", _) => {
            let first = rest.first().and_then(|word| radius(word));
            let words = &rest[usize::from(first.is_some())..];
            Order::Geometry(first.unwrap_or(RADIUS), survey::Kinds::named(words)?)
        }
        ("picture", _) => {
            let (mut quality, mut force) = (Quality::Low, false);
            for word in rest {
                match word.to_ascii_lowercase().as_str() {
                    "low" => quality = Quality::Low,
                    "full" => quality = Quality::Full,
                    "force" => force = true,
                    _ => return None,
                }
            }
            Order::Picture { quality, force }
        }
        _ => return None,
    })
}

/// A status on one line, cut to what fits under a name.
fn short_status(text: &str) -> String {
    let plain = text
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c });
    plain.take(48).collect()
}

/// A point and a direction, in degrees as `setang` has them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub origin: Vec3,
    pub pitch: f32,
    pub yaw: f32,
}

impl Pose {
    pub fn new(origin: Vec3, [pitch, yaw]: [f32; 2]) -> Self {
        Self {
            origin,
            // Adding zero turns a negative zero into a plain one.
            pitch: pitch.clamp(-89., 89.) + 0.,
            yaw: (yaw + 180.).rem_euclid(360.) - 180.,
        }
    }

    /// From the same place toward a point.
    pub fn facing(self, point: Vec3) -> Self {
        let d = point - self.origin;
        if d.length_squared() < 1e-4 {
            return self;
        }
        let pitch = -d.z.atan2(d.truncate().length()).to_degrees();
        // Straight up and down keep the heading.
        let yaw = match d.truncate().length_squared() < 1e-4 {
            true => self.yaw,
            false => d.y.atan2(d.x).to_degrees(),
        };
        Self::new(self.origin, [pitch, yaw])
    }

    pub fn rotation(self) -> Quat {
        Quat::from_rotation_z(self.yaw.to_radians())
            * Quat::from_rotation_y(self.pitch.to_radians())
    }

    pub fn forward(self) -> Vec3 {
        self.rotation() * Vec3::X
    }

    /// Where the `index`th drone hovers around a player with this view. `room` tells how far it
    /// can go from the player's eye along a way (its direction, how far it wants to go): where
    /// that is not far enough to stay out of their face it takes the other side, or else hangs
    /// behind their shoulder.
    pub fn beside(self, index: usize, room: &dyn Fn(Vec3, f32) -> f32) -> Self {
        let level = Self::new(self.origin, [0., self.yaw]).rotation();
        // Alternately right and left, each pair farther out.
        let side = if index.is_multiple_of(2) { -1. } else { 1. };
        let out = 44. + 34. * (index / 2) as f32;
        let places = [
            Vec3::new(100., side * out, 6.),
            Vec3::new(100., -side * (out + 12.), 22.),
            Vec3::new(-70., side * out, 24.),
        ];
        let mut best = (0., Vec3::ZERO);
        for way in places {
            let (along, length) = (level * way.normalize(), way.length());
            let far = room(along, length).clamp(0., length);
            if far > best.0 {
                best = (far, along);
            }
            if far >= ELBOW_ROOM {
                break;
            }
        }
        Self::new(self.origin + best.1 * best.0, [self.pitch, self.yaw])
    }
}

/// Nearer to the player's eye than this a body is in the way.
const ELBOW_ROOM: f32 = 70.;

/// How long the body takes to close most of the way to where it was sent, in seconds.
const LAG: f32 = 0.22;
/// Farther than this it appears there, trailing in over the last stretch.
const TRAIL: f32 = 700.;

/// Where the body is drawn. An order counts at once for what the drone sees; its body flies there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub pose: Pose,
    age: f32,
}

impl Body {
    fn new(pose: Pose) -> Self {
        Self { pose, age: 0. }
    }

    fn fly(&mut self, to: Pose, seconds: f32) {
        self.age = (self.age + seconds) % 600.;
        let share = 1. - (-seconds.max(0.) / LAG).exp();
        let away = (self.pose.origin - to.origin).clamp_length_max(TRAIL);
        let origin = to.origin + away * (1. - share);
        let turn = (to.yaw - self.pose.yaw + 180.).rem_euclid(360.) - 180.;
        let angles = [
            self.pose.pitch + (to.pitch - self.pose.pitch) * share,
            self.pose.yaw + turn * share,
        ];
        self.pose = Pose::new(origin, angles);
    }

    /// Its hovering, for the drawn body only.
    pub fn bob(&self) -> Vec3 {
        Vec3::Z * (self.age * 1.9).sin() * 2.5
    }
}

#[derive(Clone, Debug)]
pub struct Drone {
    pub name: String,
    pub theme: Theme,
    /// What it sees from.
    pub pose: Pose,
    pub body: Body,
    pub follow: bool,
    /// Set by its agent; empty for none.
    pub status: String,
    /// Made for one request: it goes when that ends.
    pub temporary: bool,
}

/// The place beside the player of a drone by its number.
pub type Place<'a> = &'a dyn Fn(usize) -> Pose;

/// The drones of this game, in the order they came.
#[derive(Default)]
pub struct Roster {
    pub drones: Vec<Drone>,
    /// The one whose view the player has.
    watched: Option<String>,
    /// The map changed under these drones, and they have not come to the player yet.
    away: bool,
}

impl Roster {
    pub fn get(&self, name: &str) -> Result<&Drone, String> {
        let found = self.drones.iter().find(|d| d.name == name);
        found.ok_or_else(|| self.absent(name))
    }

    pub fn get_mut(&mut self, name: &str) -> Result<&mut Drone, String> {
        let absent = self.absent(name);
        let found = self.drones.iter_mut().find(|d| d.name == name);
        found.ok_or(absent)
    }

    fn absent(&self, name: &str) -> String {
        let names: Vec<&str> = self.drones.iter().map(|d| d.name.as_str()).collect();
        match names.is_empty() {
            true => format!("no drone {name}; drone spawn {name}"),
            false => format!("no drone {name}; there are {}", names.join(", ")),
        }
    }

    /// A new drone, at `at`, or else following the player; one of that name is sent there
    /// instead. `place` gives the place of a drone by its number.
    pub fn spawn(
        &mut self,
        (name, theme): (&str, Theme),
        at: Option<Vec3>,
        place: Place,
        temporary: bool,
    ) -> Result<Pose, String> {
        let index = self.drones.iter().position(|d| d.name == name);
        if index.is_none() && self.drones.len() >= LIMIT {
            return Err(format!("{LIMIT} drones is the most; drone remove <name>"));
        }
        let beside = place(index.unwrap_or(self.drones.len()));
        let pose = Pose {
            origin: at.unwrap_or(beside.origin),
            ..beside
        };
        match index {
            Some(i) => {
                let drone = &mut self.drones[i];
                (drone.theme, drone.pose, drone.follow) = (theme, pose, at.is_none());
            }
            None => self.drones.push(Drone {
                name: name.to_owned(),
                theme,
                pose,
                // It comes in from above.
                body: Body::new(Pose {
                    origin: pose.origin + Vec3::Z * 90.,
                    ..pose
                }),
                follow: at.is_none(),
                status: String::new(),
                temporary,
            }),
        }
        Ok(pose)
    }

    pub fn remove(&mut self, which: impl Fn(&Drone) -> bool) -> Vec<String> {
        let gone: Vec<String> = (self.drones.iter().filter(|d| which(d)))
            .map(|d| d.name.clone())
            .collect();
        self.drones.retain(|d| !gone.contains(&d.name));
        self.watched.take_if(|name| gone.contains(name));
        gone
    }

    /// A frame of flight.
    pub fn fly(&mut self, place: Place, seconds: f32) {
        for (index, drone) in self.drones.iter_mut().enumerate() {
            if drone.follow {
                drone.pose = place(index);
            }
            drone.body.fly(drone.pose, seconds);
        }
    }

    /// What the agent of `drone` is doing: its own status, or else the console's status line
    /// (`Claude: Thinking...`) if that speaks for it. Of several drones of an agent the one with
    /// just its name has the line, or the first.
    pub fn status<'a>(&'a self, drone: &'a Drone, line: Option<&'a str>) -> Option<String> {
        if !drone.status.is_empty() {
            return Some(drone.status.clone());
        }
        let (speaker, text) = line?.split_once(": ")?;
        let named = |d: &&Drone| d.name.eq_ignore_ascii_case(speaker);
        let theme = Theme::named(speaker);
        let of_agent = |d: &&Drone| Some(d.theme) == theme;
        let mut drones = self.drones.iter();
        let whose = drones
            .clone()
            .find(named)
            .or_else(|| drones.find(of_agent))?;
        (whose.name == drone.name).then(|| short_status(text))
    }

    /// The map changes. The drones of a running request go, the others will [`Self::arrive`].
    pub fn leave(&mut self) {
        self.remove(|d| d.temporary);
        self.watched = None;
        self.away = !self.drones.is_empty();
    }

    /// Once the new map runs, the drones come to the player there.
    pub fn arrive(&mut self, place: Place) {
        if !std::mem::take(&mut self.away) {
            return;
        }
        for (index, drone) in self.drones.iter_mut().enumerate() {
            drone.pose = place(index);
            drone.body = Body::new(drone.pose);
        }
    }

    pub fn watch(&mut self, name: Option<&str>) {
        self.watched = name.map(str::to_owned);
    }

    pub fn watched(&self) -> Option<&Drone> {
        let name = self.watched.as_deref()?;
        self.drones.iter().find(|d| d.name == name)
    }
}

/// The line that answers a command. Lengths and angles are told to a thousandth: a `f32` taken
/// into JSON grows ten digits that say nothing.
pub fn told(what: &str, value: serde_json::Value) -> String {
    format!("{PREFIX} {what} {}", short(value))
}

fn short(value: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    match value {
        Value::Number(n) if n.is_f64() => {
            let n = n.as_f64().unwrap_or_default();
            ((n * 1000.).round() / 1000.).into()
        }
        Value::Array(all) => all.into_iter().map(short).collect(),
        Value::Object(all) => all.into_iter().map(|(k, v)| (k, short(v))).collect(),
        other => other,
    }
}

/// The picture that is there, in what the console printed for `drone picture`; else what it said.
pub fn picture_file(printed: &str) -> Result<std::path::PathBuf, String> {
    let mut told = printed.lines().filter_map(|line| {
        let (_, value) = line.split_once(" picture ")?;
        serde_json::from_str::<serde_json::Value>(value).ok()
    });
    let there = |told: &serde_json::Value| told["done"] == true || told["unchanged"] == true;
    let path = told.rfind(there);
    let path = path.and_then(|told| told["path"].as_str().map(Into::into));
    path.ok_or_else(|| printed.trim().to_owned())
}

/// The part of a drone's answers that says where it is.
pub fn place(drone: &Drone) -> serde_json::Value {
    let Pose { origin, pitch, yaw } = drone.pose;
    let tenth = crate::geometry::tenth;
    serde_json::json!({
        "name": drone.name, "agent": drone.theme, "origin": origin.to_array().map(tenth),
        "pitch": tenth(pitch), "yaw": tenth(yaw), "following": drone.follow,
        "temporary": drone.temporary,
    })
}

#[cfg(test)]
mod tests;
