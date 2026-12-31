//! npc_strider's decisions: path following, posture, minigun bursts and damage. See Source SDK
//! `game/server/hl2/npc_strider.cpp`. Callers supply the observations: `ai::runtime::striders`
//! walks them. Enemies, damage in the world, the warp cannon, stomps and navigation off a path
//! remain open.

pub mod damage;
pub mod minigun;
pub mod pack;
pub mod posture;
#[cfg(test)]
mod tests;
pub mod walk;

use glam::Vec3;
use minigun::{Minigun, Target};
use posture::{Posture, MAX_HEIGHT, MIN_HEIGHT};
use serde::Serialize;
use walk::{Gait, Halt, Walk};

pub const CLASS: &str = "npc_strider";
/// Its attachments: the gun's mount, the gun's mouth and its feet.
pub const MOUNT: &str = "MiniGunBase";
pub const MUZZLE: &str = "MiniGun";
pub const FEET: [&str; 3] = ["left foot", "right foot", "back foot"];

const ALERT: &str = "NPC_Strider.Alert";
const PAIN: &str = "NPC_Strider.Pain";
const DEATH: &str = "NPC_Strider.Death";
const FIRE: &str = "NPC_Strider.FireMinigun";
/// GetViewOffset while it stands: the mount of its gun hangs 46.4 units under the installed model's
/// origin at a height of 500, and it stands 10 lower.
pub const EYE_HEIGHT: f32 = -56.4;
const FOOTSTEP: &str = "NPC_Strider.Footstep";
const WHOOSH: &str = "NPC_Strider.Whoosh";
const CREAK: &str = "NPC_Strider.Creak";
pub const SOUNDS: &[&str] = &[ALERT, PAIN, DEATH, FIRE, FOOTSTEP, WHOOSH, CREAK];

/// NPCThink.
pub const THINK: f64 = 0.1;
/// AlertSound at most every two seconds.
const ALERT_EVERY: f64 = 2.;
/// Consecutive rounds on a lone player before a pause.
const ROUNDS_ON_PLAYER: u32 = 3;

/// What its studio events mean (STRIDER_AE_*).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A foot comes down, by its index in `FEET`.
    Footstep(usize),
    Whoosh(usize),
    Creak(usize),
}
impl Event {
    pub fn new(id: i32) -> Option<Self> {
        let foot = |first: i32| ((id - first) % 3) as usize;
        Some(match id {
            1..=9 => Self::Footstep(foot(1)),
            11..=13 => Self::Whoosh(foot(11)),
            21..=23 => Self::Creak(foot(21)),
            _ => return None,
        })
    }
    pub fn sound(self) -> (&'static str, usize) {
        match self {
            Self::Footstep(foot) => (FOOTSTEP, foot),
            Self::Whoosh(foot) => (WHOOSH, foot),
            Self::Creak(foot) => (CREAK, foot),
        }
    }
}

/// What it does with its whole body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Body {
    /// Standing or walking.
    Free,
    /// SCHED_STRIDER_CROUCH and SCHED_STRIDER_STAND: it stops for the animation.
    Crouching,
    Standing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Sound(&'static str),
    Play(&'static str),
    /// A round of the minigun at this point.
    Shoot(Vec3),
}

/// The world at one of its thinks.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub gun: minigun::Facts,
    /// Its running animation is over.
    pub finished: bool,
    /// A script has it.
    pub scripted: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Strider {
    pub posture: Posture,
    pub gun: Minigun,
    pub walk: Option<Walk>,
    pub gait: Gait,
    pub halt: Halt,
    pub body: Body,
    pub enemy: Option<usize>,
    /// SetTargetPath's name until it is on that path.
    pub path: Option<String>,
    pub next_think: f64,
    pub events_until: f64,
    /// EnableMinigun and DisableMinigun.
    armed: bool,
    /// SetMinigunTime, for the next SetMinigunTarget.
    burst: f32,
    asked: Option<Body>,
    last_alert: f64,
    playing: &'static str,
    pub smoking: bool,
    /// Spawn has put it at its height over the ground.
    pub stands: bool,
}

impl Strider {
    pub fn new(now: f64) -> Self {
        Self {
            posture: Posture::default(),
            gun: Minigun::new(now),
            walk: None,
            gait: Gait::default(),
            halt: Halt::default(),
            body: Body::Free,
            enemy: None,
            path: None,
            next_think: now,
            events_until: now,
            armed: true,
            burst: 0.,
            asked: None,
            last_alert: f64::MIN,
            playing: "",
            smoking: false,
            stands: false,
        }
    }

    /// Neither crouching nor standing up, for which it stops.
    pub fn free(&self) -> bool {
        self.body == Body::Free
    }

    /// The map's inputs, lowercased. False for one it does not know.
    pub fn input(
        &mut self,
        input: &str,
        value: &str,
        now: f64,
        roll: &mut dyn FnMut() -> f32,
    ) -> bool {
        let number = value.trim().parse::<f32>().unwrap_or(0.);
        match input {
            "crouch" | "crouchinstantly" => {
                if !self.posture.crouched() {
                    self.asked = Some(Body::Crouching);
                }
                self.posture.locked = true;
                if input == "crouchinstantly" {
                    self.asked = None;
                    self.posture.settle(MIN_HEIGHT);
                }
            }
            "stand" => {
                if self.posture.crouched() {
                    self.asked = Some(Body::Standing);
                }
                self.posture.locked = false;
            }
            "setheight" => self.posture.set_ideal(number),
            "settargetpath" => {
                self.path = Some(value.trim().to_owned());
                self.walk = None;
            }
            "cleartargetpath" => {
                self.path = None;
                self.walk = None;
                self.gait = Gait::default();
                self.halt = Halt::default();
            }
            "disableminigun" | "enableminigun" => {
                self.armed = input == "enableminigun";
                self.gun.enable(self.armed);
            }
            "setminiguntime" => self.burst = number,
            "stopshootingminigunforseconds" => self.gun.hold(now, f64::from(number), roll),
            _ => return false,
        }
        true
    }

    /// SetMinigunTarget: for the time SetMinigunTime gave, once.
    pub fn shoot_at(&mut self, target: &Target, now: f64, roll: &mut dyn FnMut() -> f32) {
        let seconds = std::mem::take(&mut self.burst);
        self.gun.shoot_at(target, seconds, now, roll);
    }

    /// One think.
    pub fn think(&mut self, facts: &Facts, roll: &mut dyn FnMut() -> f32) -> Vec<Command> {
        let mut commands = Vec::new();
        let now = facts.gun.now;
        self.next_think = now + THINK;
        self.gun.enable_unless_scripted(self.armed, facts.scripted);
        let enemy = facts.gun.enemy.map(|e| e.entity);
        if enemy.is_some() && enemy != self.enemy && now - self.last_alert > ALERT_EVERY {
            self.last_alert = now;
            commands.push(Command::Sound(ALERT));
        }
        self.enemy = enemy;
        if !facts.scripted {
            self.change_posture(facts.finished, &mut commands);
            self.pose(&mut commands);
        }
        self.posture.step(facts.gun.dt);
        self.spare_player(facts, roll);
        if let Some(at) = self.gun.think(&facts.gun, roll) {
            commands.push(Command::Sound(FIRE));
            commands.push(Command::Shoot(at));
        }
        commands
    }

    /// GatherConditions: after three rounds in a row on a player who is its only enemy the gun
    /// rests a second.
    fn spare_player(&mut self, facts: &Facts, roll: &mut dyn FnMut() -> f32) {
        let on_player = facts.gun.enemy.is_some_and(|e| e.player);
        if on_player
            && self.gun.shooting
            && self.gun.on_target >= ROUNDS_ON_PLAYER
            && self.gun.order().is_none()
        {
            self.gun.hold(facts.gun.now, minigun::DOWNTIME, roll);
        }
    }

    /// Crouching and standing up are animations it stops for; the body then stays there.
    fn change_posture(&mut self, finished: bool, commands: &mut Vec<Command>) {
        if self.body != Body::Free {
            if !finished {
                return;
            }
            let crouched = self.body == Body::Crouching;
            self.posture
                .settle(if crouched { MIN_HEIGHT } else { MAX_HEIGHT });
            self.body = Body::Free;
            self.playing = "";
        }
        let Some(body) = self.asked.take() else {
            return;
        };
        self.body = body;
        self.playing = match body {
            Body::Crouching => "ACT_CROUCH",
            _ => "ACT_STAND",
        };
        commands.push(Command::Play(self.playing));
    }

    /// Play ACT_WALK along a path and ACT_IDLE when stopped.
    fn pose(&mut self, commands: &mut Vec<Command>) {
        if self.body != Body::Free {
            return;
        }
        let wanted = if self.walk.is_some() && !self.halt.stands() {
            "ACT_WALK"
        } else {
            "ACT_IDLE"
        };
        if self.playing != wanted {
            self.playing = wanted;
            commands.push(Command::Play(wanted));
        }
    }

    /// A hit that took health: PainSound, and the flinch stops the gun.
    pub fn hurt(&mut self, now: f64, roll: &mut dyn FnMut() -> f32) -> Command {
        self.gun.hold(now, damage::FLINCH, roll);
        Command::Sound(PAIN)
    }
    pub fn dies(&self) -> Command {
        Command::Sound(DEATH)
    }
}
