//! npc_combine_camera (SDK npc_combinecamera.cpp, compared with recordings of the retail game):
//! sweeps and pings until it senses somebody it dislikes, then follows them, and takes photos of
//! them when it is angry. `runtime::cameras` gives it the world's facts and plays what it orders.

use super::host::angle_diff;
use super::scanner::flash::Eye;
use crate::projectile_visuals::eyes::dimmed;
use crate::view_control::angles_toward;
use glam::{Mat4, Vec3};
use modkit_core::animation::Rig;
use serde::Serialize;
use std::collections::BTreeSet;

pub const GLOW_SPRITE: &str = "sprites/glow1";
pub const FLASH_SPRITE: &str = "sprites/light_glow03";
/// The attachment it looks along, and the one its sprites sit on.
pub const EYES: &str = "eyes";
pub const LIGHT: &str = "light";
/// The model's $eyeposition: what it measures lines and its view cone from.
pub const EYE_OFFSET: Vec3 = Vec3::new(0., 0., -50.);
/// CAMERA_FOV_WIDE, as the cosine of half the angle.
pub const FIELD_OF_VIEW: f32 = 0.5;
/// m_iHealth.
pub const HEALTH: f32 = 50.;

const MOVE: &str = "NPC_CombineCamera.Move";
const BECOME_IDLE: &str = "NPC_CombineCamera.BecomeIdle";
const ACTIVE: &str = "NPC_CombineCamera.Active";
const CLICK: &str = "NPC_CombineCamera.Click";
const PING: &str = "NPC_CombineCamera.Ping";
const ANGRY: &str = "NPC_CombineCamera.Angry";
const DIE: &str = "NPC_CombineCamera.Die";
pub const SOUNDS: &[&str] = &[MOVE, BECOME_IDLE, ACTIVE, CLICK, PING, ANGRY, DIE];

const BECOMES_ANGRY: u32 = 0x20;
const IGNORES_ENEMIES: u32 = 0x40;
/// SetNextThink rounds to ticks: 0.05 s is 3 of them and 0.1 s is 7.
const SEARCH_THINK: f64 = 0.045;
const TRACK_THINK: f64 = 0.105;
const HALF_TICK: f64 = 0.0075;
const PING_EVERY: f64 = 1.;
const MOVE_EVERY: f64 = 1.;
const PHOTO_EVERY: f64 = 0.5;
const PHOTOS: u32 = 4;
const FLASH_FADE: f64 = 0.25;
/// How long the eye takes to a new look (SetBrightness, SetScale).
const EYE_FADE: f64 = 0.1;

/// Where its lens is turned: the model's aim_yaw and aim_pitch, degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Aim {
    pub yaw: f32,
    pub pitch: f32,
}
impl Aim {
    /// `share` of the way to `next`, as the client smooths networked pose parameters.
    fn between(self, next: Self, share: f32) -> Self {
        Self {
            yaw: self.yaw + (next.yaw - self.yaw) * share,
            pitch: self.pitch + (next.pitch - self.pitch) * share,
        }
    }
    /// Writes its values over the model's normalized pose parameters.
    pub fn apply(&self, rig: &Rig, params: &mut [f32]) {
        for (name, value) in [("aim_yaw", self.yaw), ("aim_pitch", self.pitch)] {
            if let Some(i) = rig.pose_parameter(name) {
                params[i] = rig.pose_parameters[i].normalize(value);
            }
        }
    }
}

/// How the eye looks: color, the sprite's scale and its brightness of 255.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Glow {
    color: [u8; 3],
    scale: f32,
    brightness: f32,
}
impl Glow {
    const fn new(color: [u8; 3], scale: f32, brightness: f32) -> Self {
        Self {
            color,
            scale,
            brightness,
        }
    }
    const OFF: Self = Self::new([0, 255, 0], 0.1, 0.);
    const IDLE: Self = Self::new([0, 255, 0], 0.4, 164.);
    const HAPPY: Self = Self::new([0, 255, 0], 0.5, 255.);
    const SEEKING: [Self; 2] = [
        Self::new([255, 128, 0], 0.2, 64.),
        Self::new([255, 128, 0], 0.25, 164.),
    ];
    const FOUND: Self = Self::new([255, 128, 0], 0.45, 220.);
    const ANGRY: Self = Self::new([255, 0, 0], 0.4, 164.);
}

/// What it does with its body: CAI_BaseNPC::MaintainActivity between two activities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
enum Body {
    Closed,
    Deploying,
    Open,
    Retracting,
}

/// Somebody it senses and dislikes.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub entity: usize,
    pub player: bool,
    /// Between the origins.
    pub distance: f32,
    /// WorldSpaceCenter.
    pub center: Vec3,
}

/// The world at one of its thinks.
#[derive(Clone, Copy, Debug)]
pub struct Facts {
    pub now: f64,
    pub enabled: bool,
    pub yaw: f32,
    pub eye: Vec3,
    /// The frame of the `EYES` attachment.
    pub lens: Mat4,
    pub target: Option<Target>,
    /// Its running animation is over (StudioFrameAdvance).
    pub finished: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Sound(&'static str),
    /// The sequence to play, by name or activity.
    Play(&'static str),
    /// An output, with whom it found.
    Fire(&'static str, usize),
    /// It blows up (ExplosionCreate without damage, then smoke and sparks).
    Explode,
}

#[derive(Clone, Debug, Serialize)]
pub struct Camera {
    flags: u32,
    inner_radius: f32,
    pub outer_radius: f32,
    body: Body,
    enabled: bool,
    /// ActiveThink runs: it senses somebody.
    tracking: bool,
    angry: bool,
    dead: bool,
    enemy: Option<usize>,
    /// Whom it has found and does not mind (AddEntityRelationship D_NU).
    pub accepted: BTreeSet<usize>,
    pub next_think: f64,
    last_think: f64,
    aim: Aim,
    last_aim: Aim,
    ping_at: f64,
    move_at: f64,
    photo_at: f64,
    photos: u32,
    flash_until: f64,
    happy_until: f64,
    blink: bool,
    eye: Glow,
    last_eye: Glow,
    eye_since: f64,
}

/// UTIL_ApproachAngle from 0 to `angle`: one think's turn, and whether that counts as moving.
fn turn(angle: f32, speed: f32) -> (f32, bool) {
    let step = angle_diff(angle, 0.).clamp(-speed, speed);
    (step, step.abs() > 0.1)
}

impl Camera {
    pub fn for_entity(e: &modkit_core::Entity) -> Option<Self> {
        if e.class() != "npc_combine_camera" {
            return None;
        }
        let number = |key: &str| e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
        let radius = |key, default| number(key).filter(|r| *r > 0.).unwrap_or(default);
        let (outer, inner) = (radius("outerradius", 300.), radius("innerradius", 450.));
        Some(Self {
            flags: number("spawnflags").unwrap_or(0.) as u32,
            inner_radius: inner.min(outer),
            outer_radius: outer.max(inner),
            body: Body::Closed,
            enabled: false,
            tracking: false,
            angry: false,
            dead: false,
            enemy: None,
            accepted: BTreeSet::new(),
            next_think: 0.,
            last_think: 0.,
            aim: Aim::default(),
            last_aim: Aim::default(),
            ping_at: 0.,
            move_at: 0.,
            photo_at: 0.,
            photos: 0,
            flash_until: 0.,
            happy_until: 0.,
            blink: false,
            eye: Glow::OFF,
            last_eye: Glow::OFF,
            eye_since: 0.,
        })
    }

    /// Whether it looks for anybody now (what `Facts::target` is worth looking up for).
    pub fn senses(&self) -> bool {
        self.enabled && !self.dead && self.flags & IGNORES_ENEMIES == 0
    }

    /// Enable and Disable reach it between two thinks. It deploys at once at the map's start
    /// (`first`: its thinks are spread) and 0.05 s after an Enable; Disable waits 0.1 s.
    pub fn switch(&mut self, enabled: bool, now: f64, first: Option<f64>) -> Vec<Command> {
        if enabled == self.enabled || self.dead {
            return Vec::new();
        }
        self.enabled = enabled;
        self.tracking = false;
        if !enabled {
            self.enemy = None;
            self.next_think = now + TRACK_THINK;
            return Vec::new();
        }
        self.next_think = now + first.unwrap_or(SEARCH_THINK);
        self.look(Glow::IDLE, now);
        vec![Command::Sound(MOVE)]
    }

    pub fn set_angry(&mut self, angry: bool, now: f64) -> Vec<Command> {
        if angry == self.angry || self.dead {
            return Vec::new();
        }
        self.angry = angry;
        if angry {
            self.photos = 0;
            self.photo_at = now + 0.4;
            self.look(Glow::ANGRY, now);
            return vec![Command::Sound(ANGRY)];
        }
        self.flash_until = f64::NEG_INFINITY;
        if self.enemy.is_some() {
            self.seek(now);
        } else {
            self.look_idle(now);
        }
        Vec::new()
    }

    /// OnTakeDamage's end: it retracts, dead.
    pub fn die(&mut self, now: f64) -> Vec<Command> {
        if std::mem::replace(&mut self.dead, true) {
            return Vec::new();
        }
        self.body = Body::Retracting;
        self.next_think = f64::INFINITY;
        self.last_think = now;
        self.last_aim = self.aim;
        vec![
            Command::Explode,
            Command::Sound(DIE),
            Command::Play("ACT_COMBINE_CAMERA_CLOSE"),
        ]
    }

    pub fn due(&self, now: f64) -> bool {
        now + HALF_TICK >= self.next_think
    }

    pub fn think(&mut self, f: &Facts, out: &mut Vec<Command>) {
        self.last_think = f.now;
        self.last_aim = self.aim;
        self.maintain_body(f, out);
        if !self.enabled {
            self.next_think = f.now + TRACK_THINK;
        } else if self.tracking {
            self.track(f, out);
        } else {
            self.search(f, out);
        }
    }

    /// PreThink's MaintainActivity: from one idle to the other through its transition.
    fn maintain_body(&mut self, f: &Facts, out: &mut Vec<Command>) {
        let (body, play) = match (self.body, self.enabled) {
            (Body::Closed, true) => (Body::Deploying, "deploy"),
            (Body::Open, false) => (Body::Retracting, "retract"),
            (Body::Deploying, _) if f.finished => (Body::Open, "ACT_COMBINE_CAMERA_OPEN_IDLE"),
            (Body::Retracting, _) if f.finished => (Body::Closed, "ACT_COMBINE_CAMERA_CLOSED_IDLE"),
            _ => return,
        };
        self.body = body;
        out.push(Command::Play(play));
    }

    /// SearchThink.
    fn search(&mut self, f: &Facts, out: &mut Vec<Command>) {
        self.next_think = f.now + SEARCH_THINK;
        if self.enemy.is_none() && f.target.is_some() {
            self.tracking = true;
            return;
        }
        let sweep = f.yaw + (f.now as f32 * 2.).sin() * 45.;
        self.face((15., sweep), f, out);
        if self.ping_at <= f.now {
            self.ping_at = f.now + PING_EVERY;
            out.push(Command::Sound(PING));
        }
        self.look_idle(f.now);
    }

    /// ActiveThink.
    fn track(&mut self, f: &Facts, out: &mut Vec<Command>) {
        let Some(target) = f.target else {
            self.enemy = None;
            out.push(Command::Sound(BECOME_IDLE));
            out.extend(self.set_angry(false, f.now));
            self.tracking = false;
            self.next_think = f.now;
            return;
        };
        if self.enemy != Some(target.entity) {
            if target.distance < self.inner_radius {
                self.found(target, f.now, out);
            } else {
                if self.flags & BECOMES_ANGRY != 0 {
                    out.extend(self.set_angry(false, f.now));
                }
                self.enemy = None;
                self.seek(f.now);
            }
        }
        self.next_think = f.now + TRACK_THINK;
        self.face(angles_toward(target.center - f.eye), f, out);
        if self.angry {
            self.photograph(f.now, out);
        }
    }

    fn found(&mut self, target: Target, now: f64, out: &mut Vec<Command>) {
        out.push(Command::Fire("OnFoundEnemy", target.entity));
        if !target.player {
            self.look(Glow::HAPPY, now);
            self.happy_until = now + 2.;
            self.accepted.insert(target.entity);
            return;
        }
        self.look(Glow::FOUND, now);
        if self.flags & BECOMES_ANGRY != 0 {
            out.extend(self.set_angry(true, now));
        } else {
            out.push(Command::Sound(ACTIVE));
        }
        out.push(Command::Fire("OnFoundPlayer", target.entity));
        self.enemy = Some(target.entity);
    }

    /// MaintainEye.
    fn photograph(&mut self, now: f64, out: &mut Vec<Command>) {
        if self.photos < PHOTOS && self.photo_at < now {
            self.photos += 1;
            self.photo_at = now + PHOTO_EVERY;
            self.flash_until = now + 0.1;
            out.push(Command::Sound(CLICK));
        }
    }

    /// UpdateFacing: the lens turns toward the goal (pitch and yaw in the world) by at most a
    /// step, over the model's gain of 1.5.
    fn face(&mut self, goal: (f32, f32), f: &Facts, out: &mut Vec<Command>) {
        let (pitch, yaw) = (goal.0.to_radians(), goal.1.to_radians());
        let toward = Vec3::new(
            pitch.cos() * yaw.cos(),
            pitch.cos() * yaw.sin(),
            -pitch.sin(),
        );
        let (pitch, yaw) = angles_toward(f.lens.inverse().transform_vector3(toward));
        let speed = 0.1 * if self.enemy.is_some() { 180. } else { 60. };
        let (up, nods) = turn(pitch, speed);
        let (side, swings) = turn(yaw, speed);
        self.aim.pitch = (self.aim.pitch + up / 1.5).clamp(-90., 90.);
        self.aim.yaw = angle_diff(self.aim.yaw + side / 1.5, 0.);
        if (nods || swings) && self.move_at < f.now {
            self.move_at = f.now + MOVE_EVERY;
            out.push(Command::Sound(MOVE));
        }
    }

    fn look_idle(&mut self, now: f64) {
        let happy = self.happy_until > now;
        self.look(if happy { Glow::HAPPY } else { Glow::IDLE }, now);
    }
    fn seek(&mut self, now: f64) {
        self.blink = !self.blink;
        self.look(Glow::SEEKING[usize::from(self.blink)], now);
    }
    /// SetEyeState: an angry eye stays red.
    fn look(&mut self, glow: Glow, now: f64) {
        let glow = if self.angry { Glow::ANGRY } else { glow };
        if glow != self.eye {
            self.last_eye = self.eye_at(now);
            self.eye = glow;
            self.eye_since = now;
        }
    }
    fn eye_at(&self, now: f64) -> Glow {
        let share = ((now - self.eye_since) / EYE_FADE).clamp(0., 1.) as f32;
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Glow {
            color: self.eye.color,
            scale: mix(self.last_eye.scale, self.eye.scale),
            brightness: mix(self.last_eye.brightness, self.eye.brightness),
        }
    }

    /// Its lens between two thinks.
    pub fn aim_at(&self, now: f64) -> Aim {
        let every = self.next_think - self.last_think;
        let share = if every.is_finite() && every > 0. {
            ((now - self.last_think) / every).clamp(0., 1.) as f32
        } else {
            1.
        };
        self.last_aim.between(self.aim, share)
    }

    /// The lit sprites on its lens: the eye, and the flash of a photo while it shows.
    pub fn sprites(&self, now: f64) -> impl Iterator<Item = (&'static str, Eye)> {
        let eye = self.eye_at(now);
        let flash = 1. - ((now - self.flash_until) / FLASH_FADE).clamp(0., 1.) as f32;
        let flash = if self.photos == 0 { 0. } else { flash };
        [
            (
                GLOW_SPRITE,
                Eye {
                    color: dimmed(eye.color, eye.brightness / 255.),
                    scale: eye.scale,
                },
            ),
            // This one adds in gamma space ($nosrgb).
            (
                FLASH_SPRITE,
                Eye {
                    color: [(flash * 255.).round() as u8; 3],
                    scale: 1.,
                },
            ),
        ]
        .into_iter()
        .filter(|(_, eye)| eye.color != [0; 3])
    }
}

#[cfg(test)]
mod tests;
