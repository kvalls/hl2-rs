//! Combine energy balls that belong to a map: the generators that keep them flying
//! (`func_combine_ball_spawner`), the launchers (`point_combine_ball_launcher`) and what the
//! gravity gun, triggers and inputs know of a ball (Source SDK server/hl2/prop_combine_ball.cpp).
//! A ball itself is a projectile like the AR2's (`projectiles::balls`), which moves it, carries
//! out the orders left here and lists the balls again after each tick.
use crate::entities::{triggers::brush_model_of, Scene};
use crate::physics::projectile_entity;
use glam::{Quat, Vec3};
use modkit_core::World;
use std::collections::BTreeMap;

pub const CLASS: &str = "prop_combine_ball";
pub const SPAWNER: &str = "func_combine_ball_spawner";
pub const LAUNCHER: &str = "point_combine_ball_launcher";
/// The sounds a ball makes beside those every map preloads; the episodes have their own of some.
const SOUNDS: [&str; 1] = ["NPC_CombineBall.HoldingInPhysCannon"];
const EPISODIC_SOUNDS: [&str; 4] = [
    "NPC_CombineBall_Episodic.HoldingInPhysCannon",
    "NPC_CombineBall_Episodic.Explosion",
    "NPC_CombineBall_Episodic.WhizFlyby",
    "NPC_CombineBall_Episodic.Impact",
];
pub fn sounds(episodic: bool) -> impl Iterator<Item = &'static str> {
    let own: &[&str] = if episodic { &EPISODIC_SOUNDS } else { &SOUNDS };
    own.iter().copied()
}

const START_DISABLED: u32 = 0x1000;
const POWER_SUPPLY: u32 = 0x2000;
/// A launcher's balls hit the player too.
const COLLIDE_PLAYER: u32 = 2;
const THINK: f64 = 0.1;
/// GrabBallTouch leaves a ball alone for this long after it left a field.
const RECAPTURE: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum BallState {
    /// STATE_NOT_THROWN: flying in its generator.
    InField = 0,
    Held = 1,
    Thrown = 2,
    Launched = 3,
}

/// A ball as the last projectile tick left it.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// The id outputs, triggers and the gun know it by: past every map entity.
    pub entity: usize,
    pub position: Vec3,
    pub previous: Vec3,
    pub radius: f32,
    pub state: BallState,
    /// An NPC shot it (filter_combineball_type refuses those).
    pub from_npc: bool,
    pub solid: bool,
}

/// What the gravity gun or an input wants of a ball.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// OnPhysGunPickup(PICKED_UP_BY_CANNON).
    Grab,
    /// The grab controller's velocity for this tick.
    Carry(Vec3),
    /// OnPhysGunDrop without a launch; the way the player looks.
    Drop(Vec3),
    /// OnPhysGunDrop(LAUNCHED_BY_CANNON), at this velocity.
    Launch(Vec3),
    /// OnPhysGunPickup(PUNTED_BY_CANNON) and the velocity that adds.
    Punt(Vec3),
    /// The gun's pull from afar.
    Push(Vec3),
    Kill,
    Explode,
    Fade,
    /// A trigger_physics_trap has it.
    Dissolve,
}

/// A ball to be made.
#[derive(Clone, Copy, Debug)]
pub struct Birth {
    pub spawner: usize,
    pub position: Vec3,
    pub velocity: Vec3,
    pub radius: f32,
    pub state: BallState,
    /// SF_COMBINE_BALL_BOUNCING_IN_SPAWNER.
    pub bouncing: bool,
    pub max_bounces: i32,
    pub hits_player: bool,
}

#[derive(Clone, Copy, Debug)]
struct Launch {
    cone: f32,
    bounces: i32,
    hits_player: bool,
}

#[derive(Clone, Debug)]
struct Spawner {
    count: i32,
    remaining: i32,
    speed: (f32, f32),
    radius: f32,
    respawn: f64,
    power_supply: bool,
    /// GrabBallTouch is on: a ball was taken out and there is room for one.
    catches: bool,
    launch: Option<Launch>,
    enabled: bool,
    disabled_at: f64,
    next_think: f64,
    respawns: Vec<f64>,
}

/// Every generator and launcher, the balls of this tick and what is asked of them.
#[derive(Clone, Debug, Default)]
pub struct CombineBalls {
    /// The episodes' rules and sounds (hl2_episodic), set by the host.
    pub episodic: bool,
    spawners: BTreeMap<usize, Spawner>,
    pub(crate) seen: Vec<Seen>,
    pub(crate) orders: Vec<(usize, Order)>,
    pub(crate) births: Vec<Birth>,
}

impl CombineBalls {
    pub(crate) fn seen(&self, entity: usize) -> Option<&Seen> {
        self.seen.iter().find(|ball| ball.entity == entity)
    }
    /// RespawnBallPostExplosion: a lost ball comes back after `ballrespawntime`, never when that
    /// is negative and after 4 seconds when it is 0.
    pub(crate) fn lost(&mut self, spawner: usize, now: f64) {
        if let Some(s) = self.spawners.get_mut(&spawner) {
            if s.respawn >= 0. {
                let wait = if s.respawn == 0. { 4. } else { s.respawn };
                s.respawn_in(wait, now);
            }
        }
    }
    /// RespawnBall(0.1), after a ball faded out.
    pub(crate) fn faded(&mut self, spawner: usize, now: f64) {
        if let Some(s) = self.spawners.get_mut(&spawner) {
            s.respawn_in(0.1, now);
        }
    }
    /// The generators with room for a ball.
    fn catchers(&self) -> impl Iterator<Item = usize> + '_ {
        let open = |s: &Spawner| s.catches && s.remaining < s.count;
        self.spawners
            .iter()
            .filter(move |(_, s)| open(s))
            .map(|(&id, _)| id)
    }
}

impl Spawner {
    fn respawn_in(&mut self, wait: f64, now: f64) {
        self.respawns.push(now + wait - self.disabled_at);
    }
    fn enable(&mut self, on: bool, now: f64) {
        if self.enabled == on {
            return;
        }
        self.enabled = on;
        let shift = if on { now } else { -now };
        self.respawns.iter_mut().for_each(|at| *at += shift);
        self.disabled_at = if on { 0. } else { now };
        self.next_think = now + THINK;
    }
}

impl Scene {
    /// CFuncCombineBallSpawner::Spawn: the first balls come one after another, spread over the
    /// time one needs from the bottom to the top.
    pub(crate) fn add_ball_spawner(&mut self, world: &World, id: usize) {
        let e = &world.entities[id];
        let key = |name: &str, default: f32| {
            let text = e.get(name).map(|v| v.trim().trim_end_matches('f'));
            text.and_then(|v| v.parse::<f32>().ok()).unwrap_or(default)
        };
        let flags = key("spawnflags", 0.) as u32;
        let launcher = e.class() == LAUNCHER;
        let height = brush_model_of(world, e).map(|m| (m.maxs - m.mins).z);
        if height.is_none() && !launcher {
            return;
        }
        let (count, radius) = (key("ballcount", 0.) as i32, key("ballradius", 20.));
        let speed = (key("minspeed", 0.), key("maxspeed", 0.));
        let gap = if speed == (0., 0.) {
            1.
        } else {
            let path = height.unwrap_or(0.) - 2. * radius;
            f64::from(path / ((speed.0 + speed.1) * 0.5) / count.max(1) as f32)
        };
        let now = self.time;
        let mut spawner = Spawner {
            count,
            remaining: count,
            speed,
            radius,
            respawn: f64::from(key("ballrespawntime", 0.)),
            power_supply: flags & POWER_SUPPLY != 0,
            catches: false,
            launch: launcher.then(|| Launch {
                cone: key("launchconenoise", 0.),
                bounces: key("maxballbounces", 0.) as i32,
                hits_player: flags & COLLIDE_PLAYER != 0,
            }),
            enabled: true,
            disabled_at: 0.,
            next_think: now + THINK,
            respawns: (0..count).map(|i| now + f64::from(i) * gap).collect(),
        };
        if flags & START_DISABLED != 0 {
            spawner.enable(false, now);
        }
        self.combine_balls.spawners.insert(id, spawner);
    }

    /// Enable, Disable and a launcher's LaunchBall. False for any other input.
    pub(crate) fn ball_spawner_input(&mut self, world: &World, id: usize, input: &str) -> bool {
        let now = self.time;
        let Some(spawner) = self.combine_balls.spawners.get_mut(&id) else {
            return false;
        };
        match input {
            "enable" => spawner.enable(true, now),
            "disable" => spawner.enable(false, now),
            "launchball" if spawner.launch.is_some() => self.bear_ball(world, id),
            _ => return false,
        }
        true
    }

    /// An input a map sends to a ball: the `!activator` of a trigger. False when there is none.
    pub(crate) fn ball_input(&mut self, entity: usize, input: &str) -> bool {
        let order = match input.to_ascii_lowercase().as_str() {
            "kill" => Order::Kill,
            "explode" => Order::Explode,
            "fadeandrespawn" => Order::Fade,
            _ => return false,
        };
        let there = self.combine_balls.seen(entity).is_some();
        if there {
            self.combine_balls.orders.push((entity, order));
        }
        there
    }

    /// BallThink of each generator and launcher that is on.
    pub(crate) fn think_ball_spawners(&mut self, world: &World) {
        let now = self.time;
        let mut due = Vec::new();
        let states = &self.states;
        self.combine_balls
            .spawners
            .retain(|&id, _| !states[id].killed);
        for (&id, spawner) in &mut self.combine_balls.spawners {
            if !spawner.enabled || now < spawner.next_think {
                continue;
            }
            spawner.next_think = now + THINK;
            let waiting = spawner.respawns.len();
            spawner.respawns.retain(|&at| at >= now);
            due.extend(std::iter::repeat_n(id, waiting - spawner.respawns.len()));
        }
        for id in due {
            self.bear_ball(world, id);
        }
    }

    /// SpawnBall: at the bottom of the generator, on its way up; from a launcher along its
    /// angles, each off by up to `launchconenoise` degrees.
    fn bear_ball(&mut self, world: &World, id: usize) {
        let Some(s) = self.combine_balls.spawners.get(&id) else {
            return;
        };
        let (radius, (low, high), launch, bouncing) = (s.radius, s.speed, s.launch, s.power_supply);
        let speed = self.random_range(low, high);
        let (origin, rotation) = (self.states[id].origin, self.states[id].rotation);
        let (position, direction) = if let Some(launch) = launch {
            let pitch = self.random_range(-launch.cone, launch.cone).to_radians();
            let yaw = self.random_range(-launch.cone, launch.cone).to_radians();
            let (y, p, _) = rotation.to_euler(glam::EulerRot::ZYX);
            let aim = Quat::from_rotation_z(y + yaw) * Quat::from_rotation_y(p + pitch);
            (origin, aim * Vec3::X)
        } else {
            let inset = |size: f32| {
                if size == 0. {
                    0.
                } else {
                    (radius / size).min(0.5)
                }
            };
            let from = self.point_in_box(world, id, 0., inset);
            let up = rotation * Vec3::Z;
            (from + up * radius, up)
        };
        self.combine_balls.births.push(Birth {
            spawner: id,
            position,
            velocity: direction * speed,
            radius,
            state: if launch.is_some() {
                BallState::Launched
            } else {
                BallState::InField
            },
            bouncing,
            max_bounces: launch.map_or(0, |l| l.bounces),
            hits_player: launch.is_some_and(|l| l.hits_player),
        });
    }

    /// A random point of a generator's box at a height from 0 (bottom) to 1 (top), kept off the
    /// sides by `inset` of their length.
    fn point_in_box(
        &mut self,
        world: &World,
        id: usize,
        height: f32,
        inset: impl Fn(f32) -> f32,
    ) -> Vec3 {
        let Some(model) = brush_model_of(world, &world.entities[id]) else {
            return self.states[id].origin;
        };
        let size = model.maxs - model.mins;
        let (x, y) = (inset(size.x), inset(size.y));
        let part = Vec3::new(
            self.random_range(x, 1. - x),
            self.random_range(y, 1. - y),
            height,
        );
        let state = &self.states[id];
        state.origin + state.rotation * (model.mins + size * part)
    }

    /// BounceInSpawner: a ball in its field reached one end (OnBallHitTopSide,
    /// OnBallHitBottomSide). Where on the other end it heads for.
    pub(crate) fn ball_reflected(
        &mut self,
        world: &World,
        (spawner, ball): (usize, usize),
        forward: bool,
    ) -> Vec3 {
        let side = if forward {
            "OnBallHitTopSide"
        } else {
            "OnBallHitBottomSide"
        };
        self.fire(spawner, side, ball);
        self.point_in_box(world, spawner, f32::from(u8::from(!forward)), |_| 0.)
    }

    /// BallGrabbed: a ball leaves its field.
    pub(crate) fn ball_grabbed(&mut self, spawner: usize, ball: usize) {
        let Some(s) = self.combine_balls.spawners.get_mut(&spawner) else {
            return;
        };
        s.remaining -= 1;
        s.catches |= s.power_supply;
        let last = s.remaining == 0;
        self.fire(spawner, "OnBallGrabbed", ball);
        if last {
            self.fire(spawner, "OnLastBallGrabbed", ball);
        }
    }

    /// GrabBallTouch: the generator that a loose ball touches takes it in.
    pub(crate) fn ball_catcher(&self, world: &World, ball: &Seen, left_at: f64) -> Option<usize> {
        if self.time - left_at < RECAPTURE {
            return None;
        }
        // A fast ball passes a thin generator between two ticks.
        let way = ball.position - ball.previous;
        let steps = (way.length() / ball.radius.max(1.)).ceil().clamp(1., 8.) as usize;
        let on_way = |i: usize| ball.previous + way * (i as f32 / steps as f32);
        let half = Vec3::splat(ball.radius);
        self.combine_balls
            .catchers()
            .find(|&id| (1..=steps).any(|i| self.touches(world, id, on_way(i), half)))
    }

    /// The outputs of a ball put back.
    pub(crate) fn ball_reinserted(&mut self, spawner: usize, ball: usize) {
        let Some(s) = self.combine_balls.spawners.get_mut(&spawner) else {
            return;
        };
        s.remaining += 1;
        s.catches = s.remaining < s.count;
        let first = s.remaining == 1;
        self.fire(spawner, "OnBallReinserted", ball);
        if first {
            self.fire(spawner, "OnFirstBallReinserted", ball);
        }
    }

    /// ReplaceInSpawner: the velocity of a ball that was caught, toward the top.
    pub(crate) fn ball_replaced(&mut self, world: &World, spawner: usize, from: Vec3) -> Vec3 {
        let speed = self.combine_balls.spawners.get(&spawner).map(|s| s.speed);
        let (low, high) = speed.unwrap_or_default();
        let top = self.point_in_box(world, spawner, 1., |_| 0.);
        (top - from).normalize_or(Vec3::Z) * self.random_range(low, high)
    }

    /// Whether a ball touches a trigger's brushes.
    pub(crate) fn ball_touches(&self, world: &World, trigger: usize, ball: usize) -> bool {
        self.combine_balls
            .seen(ball)
            .filter(|b| b.solid && b.state != BallState::Held)
            .is_some_and(|b| self.touches(world, trigger, b.position, Vec3::splat(b.radius)))
    }

    /// filter_combineball_type: a ball in the state `balltype` that no NPC shot.
    pub(crate) fn ball_is_type(&self, ball: usize, kind: i32) -> bool {
        let seen = self.combine_balls.seen(ball);
        seen.is_some_and(|b| !b.from_npc && b.state as i32 == kind)
    }
}

/// The id of a projectile's ball for outputs and triggers.
pub(crate) fn entity_of(projectile: u64) -> usize {
    projectile_entity(projectile)
}

#[cfg(test)]
mod tests;
