//! What Source's flying Combine machines share (SDK cbasehelicopter.cpp, CBaseHelicopter): the
//! point a second ahead they fly to, drag, the doppler shift of their rotors, the wash on the
//! ground and the volumes they keep out of. `track_pather` picks their way.

use super::track_pather::{TrackPather, View};
use glam::Vec3;
use modkit_core::World;
use serde::Serialize;

pub mod wash;

/// HELICOPTER_THINK_INTERVAL.
pub const THINK: f64 = 0.1;
/// SF_NOROTORWASH and SF_AWAITINPUT.
pub const NO_ROTOR_WASH: u32 = 0x20;
pub const AWAITS_INPUT: u32 = 0x40;
/// InputKill: silent at once, gone after this long.
pub const KILL_DELAY: f64 = 3.;
/// m_vecRandomOffset: it drifts this far around where it wants to be, anew every second.
const DRIFT: f32 = 25.;
const DRIFT_EVERY: f64 = 1.;
/// The speed of sound, inches a second (UpdatePlayerDopplerShift).
const SOUND_SPEED: f32 = 13049.;

/// A flying body: `angles` are pitch, yaw and roll in degrees and `spin` their change a second.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Body {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub angles: Vec3,
    pub spin: Vec3,
}

/// sv_friction and sv_stopspeed.
const GROUND_FRICTION: f32 = 4.;
const STOP_SPEED: f32 = 10.;

impl Body {
    /// Forward, right and up.
    pub fn axes(&self) -> (Vec3, Vec3, Vec3) {
        let turn = crate::physics::angles(self.angles);
        (turn * Vec3::X, turn * Vec3::NEG_Y, turn * Vec3::Z)
    }

    /// ApplySidewaysDrag and ApplyGeneralDrag, once a think.
    pub fn drag(&mut self) {
        let (_, right, _) = self.axes();
        self.velocity *= Vec3::ONE - right.abs() * 0.05;
        self.velocity *= 0.995;
    }

    /// PhysicsStepRunTimestep's friction, once a think: on the ground it stands still at once.
    pub fn rest(&mut self) {
        let speed = self.velocity.length();
        let kept = speed - 0.1 * GROUND_FRICTION * speed.max(STOP_SPEED);
        self.velocity = self.velocity.normalize_or_zero() * kept.max(0.);
    }

    /// PhysicsStep's angles between two thinks: only what moves turns.
    pub fn turn(&mut self, dt: f32) {
        if self.velocity == Vec3::ZERO {
            return;
        }
        self.angles += self.spin * dt;
        for angle in [&mut self.angles.x, &mut self.angles.y, &mut self.angles.z] {
            *angle = super::host::angle_diff(*angle, 0.);
        }
    }
}

/// The machines of one kind that came into the world since the last look; `known` counts the
/// entities already looked at.
pub fn newcomers<T>(
    known: &mut usize,
    world: &World,
    make: impl Fn(usize, &modkit_core::Entity) -> Option<T>,
) -> Vec<(usize, T)> {
    let first = std::mem::replace(known, world.entities.len());
    let new = world.entities.iter().enumerate().skip(first);
    new.filter_map(|(id, e)| Some((id, make(id, e)?))).collect()
}

/// Takes what the map told one machine out of what it told all of them, in order.
pub fn take_inputs(all: &mut Vec<(usize, String, String)>, id: usize) -> Vec<(String, String)> {
    let (mine, others): (Vec<_>, Vec<_>) =
        (std::mem::take(all).into_iter()).partition(|(to, ..)| *to == id);
    *all = others;
    let mine = mine.into_iter();
    mine.map(|(_, input, parameter)| (input, parameter))
        .collect()
}

/// What every such machine is besides its body: its switches, when it thinks, and its wash.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Craft {
    pub flags: u32,
    /// Has begun to think (Startup).
    pub started: bool,
    pub next_think: f64,
    pub last_think: f64,
    /// m_bSuppressSound.
    pub silent: bool,
    /// Told to go: when it leaves the world.
    pub gone_at: Option<f64>,
    /// Its body has taken the place its maker gave it.
    pub placed: bool,
    pub last_step: f64,
    #[serde(skip)]
    pub wash: wash::Wash,
    /// Where its wash meets the ground; None without one.
    pub wash_at: Option<Vec3>,
}

impl Craft {
    pub fn new(flags: u32) -> Self {
        Self {
            flags,
            ..Default::default()
        }
    }

    pub fn awaits_input(&self) -> bool {
        self.flags & AWAITS_INPUT != 0
    }

    /// Startup, by the map's start or by Activate.
    pub fn start(&mut self, now: f64) {
        self.flags &= !AWAITS_INPUT;
        self.started = true;
        self.next_think = now + THINK;
        self.last_think = now;
    }

    pub fn washes(&self) -> bool {
        self.started && self.flags & NO_ROTOR_WASH == 0
    }

    pub fn thinks(&self, now: f64) -> bool {
        self.started && now >= self.next_think
    }

    /// A think begins: how long the last one is over.
    pub fn begin_think(&mut self, now: f64) -> f32 {
        let since = (now - self.last_think) as f32;
        self.last_think = now;
        self.next_think = now + THINK;
        since
    }

    /// The inputs of every one of them; false for another.
    pub fn input(&mut self, input: &str, now: f64) -> bool {
        match input {
            "activate" if self.awaits_input() => self.start(now),
            // Without missiles.
            "activate" | "missileon" | "missileoff" => {}
            "enablerotorwash" => self.flags &= !NO_ROTOR_WASH,
            "disablerotorwash" => self.flags |= NO_ROTOR_WASH,
            "enablerotorsound" => self.silent = false,
            "disablerotorsound" => self.silent = true,
            "kill" => {
                self.silent = true;
                self.gone_at = Some(now + KILL_DELAY);
            }
            _ => return false,
        }
        true
    }
}

/// m_vecRandomOffset and when it changes.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Drift {
    offset: Vec3,
    next: f64,
}

impl Drift {
    pub fn at(&mut self, now: f64, mut roll: impl FnMut() -> f32) -> Vec3 {
        if self.next <= now {
            let mut one = || (roll() * 2. - 1.) * DRIFT;
            self.offset = Vec3::new(one(), one(), one());
            self.next = now + DRIFT_EVERY;
        }
        self.offset
    }
}

/// ComputeActualTargetPosition without its noise: at most `reach` toward the point it wants, and
/// past that point as fast as the path goes on.
pub fn target_position(pather: &TrackPather, view: &View, reach: f32) -> Vec3 {
    let way = pather.desired - view.origin;
    let far = way.length();
    if far > reach {
        return view.origin + way * (reach / far);
    }
    if !pather.on_path() || reach <= 0. {
        return view.origin + way;
    }
    let onward = pather.arrival_velocity(view.paths) * reach;
    view.origin + way + onward * (1. - far / reach)
}

/// MoveTopSpeed and MoveSpecifiedSpeed: at once this fast toward where it goes, or ahead when it
/// is there.
pub fn jump_to_speed(body: &mut Body, target: Vec3, speed: f32) {
    let way = target - body.origin;
    let direction = if way.length() < 1e-3 {
        body.axes().0
    } else {
        way.normalize()
    };
    body.velocity = direction * speed;
}

/// UpdatePlayerDopplerShift: the pitch of the rotor for the player, percent.
pub fn doppler(body: &Body, player: Vec3, player_velocity: Vec3) -> f32 {
    let toward = (player - body.origin).normalize_or_zero();
    let receiver = player_velocity.dot(toward);
    let transmitter = -body.velocity.dot(toward);
    let pitch = 100. * ((1. - receiver / SOUND_SPEED) / (1. + transmitter / SOUND_SPEED));
    pitch.trunc().clamp(50., 250.)
}

/// npc_heli_avoidsphere: helicopters keep out of it, over it unless the map lets them under.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct AvoidSphere {
    pub center: Vec3,
    pub radius: f32,
    pub below: bool,
}

/// SF_AVOIDSPHERE_AVOID_BELOW.
const AVOID_BELOW: u32 = 0x10000;

pub fn avoid_spheres(world: &World) -> Vec<AvoidSphere> {
    let spheres = (world.entities.iter()).filter(|e| e.class() == "npc_heli_avoidsphere");
    let number = |v: &str| v.trim().parse::<f32>().ok();
    spheres
        .map(|e| AvoidSphere {
            center: e.origin(),
            radius: e.get("radius").and_then(number).unwrap_or(0.),
            below: e.get("spawnflags").and_then(number).unwrap_or(0.) as u32 & AVOID_BELOW != 0,
        })
        .collect()
}

impl AvoidSphere {
    /// The push away from it for a body of `radius` whose next `ahead` seconds touch it
    /// (CAvoidSphere::ComputeAvoidanceForces).
    pub fn push(&self, center: Vec3, velocity: Vec3, radius: f32, ahead: f32) -> Vec3 {
        let reach = radius + self.radius;
        let way = velocity * ahead;
        let Some((enter, leave)) = sweep_sphere(center, way, self.center, reach) else {
            return Vec3::ZERO;
        };
        let nearest = center + way * ((enter + leave) * 0.5);
        let off = nearest - self.center;
        let far = off.length();
        let (direction, travel) = if far < 0.01 {
            (Vec3::Z, reach)
        } else if off.z < 0. && !self.below {
            // Always over it: out through its upper half.
            let up = off.reject_from(Vec3::Z) - Vec3::Z * off.z;
            let exit = self.center + up / far * reach - nearest;
            (exit.normalize_or_zero(), exit.length())
        } else {
            (off / far, reach - far)
        };
        direction * (1.25 * travel / enter.max(0.25))
    }
}

/// npc_heli_avoidbox: the same for a box, which it is lifted over rather than pushed aside from.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct AvoidBox {
    pub bounds: (Vec3, Vec3),
    pub below: bool,
}

impl AvoidBox {
    /// CAvoidBox::ComputeAvoidanceForces.
    pub fn push(&self, center: Vec3, velocity: Vec3, radius: f32, ahead: f32) -> Vec3 {
        let (mins, maxs) = self.bounds;
        let middle = (mins + maxs) * 0.5;
        let reach = radius + (maxs - mins).length() * 0.5;
        let way = velocity * ahead;
        let Some((enter, leave)) = line_sphere(center, way, middle, reach) else {
            return Vec3::ZERO;
        };
        let grown = (mins - Vec3::splat(radius), maxs + Vec3::splat(radius));
        if leave < 0. || enter > 1. || !segment_meets_box(center, way, grown) {
            return Vec3::ZERO;
        }
        let nearest = center + way * ((enter + leave) * 0.5);
        let off = (nearest - middle) * Vec3::new(0.1, 0.1, 1.);
        let far = off.length();
        let (direction, travel) = if far < 10. {
            (Vec3::Z, reach)
        } else if off.z < 0. && !self.below {
            let exit = middle + off.with_z(-off.z) / far * reach - nearest;
            (exit.normalize_or_zero(), exit.length())
        } else {
            (off / far, reach - far)
        };
        direction * (1.5 * travel / enter.max(0.25))
    }
}

/// The brush entities of a class, as boxes in the world with their spawnflags.
pub fn brush_boxes(world: &World, class: &str) -> Vec<(u32, (Vec3, Vec3))> {
    let entities = world.entities.iter().filter(|e| e.class() == class);
    entities
        .filter_map(|e| {
            let flags = e.get("spawnflags").and_then(|v| v.trim().parse().ok());
            Some((flags.unwrap_or(0), brush_box(world, e)?))
        })
        .collect()
}

/// The box of a brush entity in the world.
pub fn brush_box(world: &World, entity: &modkit_core::Entity) -> Option<(Vec3, Vec3)> {
    let model = crate::entities::triggers::brush_model_of(world, entity)?;
    let at = entity.origin();
    Some((model.mins + at, model.maxs + at))
}

pub fn avoid_boxes(world: &World) -> Vec<AvoidBox> {
    let boxes = brush_boxes(world, "npc_heli_avoidbox").into_iter();
    boxes
        .map(|(flags, bounds)| AvoidBox {
            bounds,
            below: flags & AVOID_BELOW != 0,
        })
        .collect()
}

fn segment_meets_box(from: Vec3, way: Vec3, (mins, maxs): (Vec3, Vec3)) -> bool {
    let (mut enter, mut leave) = (0f32, 1f32);
    for axis in 0..3 {
        if way[axis].abs() < 1e-6 {
            if from[axis] < mins[axis] || from[axis] > maxs[axis] {
                return false;
            }
            continue;
        }
        let a = (mins[axis] - from[axis]) / way[axis];
        let b = (maxs[axis] - from[axis]) / way[axis];
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    enter <= leave
}

/// IntersectRayWithSphere: when a point moving by `way` is in the sphere, clipped to the move.
fn sweep_sphere(from: Vec3, way: Vec3, center: Vec3, radius: f32) -> Option<(f32, f32)> {
    let (enter, leave) = line_sphere(from, way, center, radius)?;
    (enter <= 1. && leave >= 0.).then(|| (enter.max(0.), leave.min(1.)))
}

/// IntersectInfiniteRayWithSphere.
fn line_sphere(from: Vec3, way: Vec3, center: Vec3, radius: f32) -> Option<(f32, f32)> {
    let off = from - center;
    let a = way.length_squared();
    if a == 0. {
        return (off.length_squared() <= radius * radius).then_some((0., 0.));
    }
    let b = 2. * off.dot(way);
    let c = off.length_squared() - radius * radius;
    let root = b * b - 4. * a * c;
    if root < 0. {
        return None;
    }
    let root = root.sqrt();
    Some(((-b - root) / (2. * a), (-b + root) / (2. * a)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotors_sound_higher_coming_than_leaving() {
        let mut body = Body {
            velocity: Vec3::X * 1300.,
            ..Default::default()
        };
        let player = Vec3::X * 1000.;
        assert_eq!(doppler(&body, player, Vec3::ZERO), 111.);
        body.velocity = -body.velocity;
        assert_eq!(doppler(&body, player, Vec3::ZERO), 90.);
    }

    #[test]
    fn it_is_pushed_over_a_sphere_in_its_way() {
        let mut sphere = AvoidSphere {
            center: Vec3::new(1000., 0., 50.),
            radius: 200.,
            below: false,
        };
        let push = |s: &AvoidSphere| s.push(Vec3::ZERO, Vec3::X * 500., 350., 2.);
        assert!(push(&sphere).z > 0., "it passes under the middle");
        sphere.below = true;
        assert!(push(&sphere).z < 0.);
        sphere.center.y = 2000.;
        assert_eq!(push(&sphere), Vec3::ZERO);
    }

    #[test]
    fn it_is_lifted_over_a_box_in_its_way() {
        let at = |y: f32| AvoidBox {
            bounds: (Vec3::new(900., y, -300.), Vec3::new(1100., y + 200., 100.)),
            below: false,
        };
        let push = at(-100.).push(Vec3::ZERO, Vec3::X * 500., 350., 2.);
        assert!(push.z > 100. && push.z > 5. * push.y.abs(), "{push}");
        assert_eq!(
            at(600.).push(Vec3::ZERO, Vec3::X * 500., 350., 2.),
            Vec3::ZERO,
            "it passes beside the box"
        );
    }
}
