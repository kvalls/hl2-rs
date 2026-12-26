//! The chopper's gun (CNPC_AttackHelicopter::FireGun): it aims at its enemy, charges for two
//! seconds once he is in its cone, then fires bursts of five a think. Against a player on foot most
//! rounds go to what stands around him, and a burst hits him so often and no more.

use super::super::track_pather::Pause;
use super::{pick, spline, Around, Attack, Command, Enemy, Helicopter, Vehicle};
use crate::npc_weapons::apply_spread;
use crate::skill::Skill;
use glam::Vec3;
use serde::Serialize;

/// g_helicopter_chargetime and g_helicopter_idletime, each within a tenth.
const CHARGE_TIME: f32 = 2.;
const IDLE_TIME: f32 = 3.;
/// It charges with its enemy at most this far off its aim, whatever its firing cone is.
const CHARGE_CONE: f32 = 15.;
/// PoseGunTowardTargetDirection: degrees a think.
const AIM_STEP: f32 = 12.;
/// PLAYER_TIGHTEN_FACTOR.
const PLAYER_TIGHTEN: f32 = 0.75;
/// A deadly burst hits as often as it can.
const DEADLY_HITS: i32 = 200;
/// CHOPPER_MIN_CIRCLE_OF_DEATH_RADIUS and the greatest.
pub(super) const CIRCLE: (f32, f32) = (150., 350.);
/// Bullrushing, a round that hits comes every so many bursts.
const BETWEEN_HITS: i32 = 4;

/// The skill's numbers for it.
#[derive(Clone, Copy, Debug)]
pub struct Numbers {
    /// The whole angle of its firing cone, degrees.
    pub cone: f32,
    pub bursts: i32,
    pub rounds: i32,
}

impl Numbers {
    pub fn of(skill: &Skill) -> Self {
        Self {
            cone: skill.get("sk_helicopter_firingcone", 20.),
            bursts: skill.get("sk_helicopter_burstcount", 12.) as i32,
            rounds: skill.get("sk_helicopter_roundsperburst", 5.) as i32,
        }
    }

    fn spread(&self) -> f32 {
        (self.cone * 0.5).to_radians().sin()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum State {
    Idle,
    Charging,
    Firing,
}

/// StartNormalShooting, StartLongCycleShooting, StartContinuousShooting and StartFastShooting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Cycle {
    Normal,
    Long,
    Continuous,
    Fast,
}

#[derive(Clone, Debug, Serialize)]
pub struct Gun {
    /// GunOn and GunOff.
    pub on: bool,
    pub state: State,
    pub cycle: Cycle,
    pub deadly: bool,
    /// m_angGun: pitch and yaw from the body, degrees.
    pub pitch: f32,
    pub yaw: f32,
    charged_at: f64,
    /// Added to the rest after a long burst.
    longer_rest: f32,
    pub(super) bursts: i32,
    /// How often this firing hit the player, and how often it may.
    pub(super) hits: i32,
    pub(super) most_hits: i32,
    near: i32,
    most_near: i32,
    /// m_flCircleOfDeathRadius: its rounds fall this near a vehicle.
    pub(super) circle: f32,
    /// m_flAvoidMetric: how hard the vehicle steered while it charged.
    dodging: f32,
    last_turning: f32,
    /// The loop of its firing is up.
    pub(super) loud: bool,
}

impl Default for Gun {
    fn default() -> Self {
        Self {
            on: true,
            state: State::Idle,
            cycle: Cycle::Normal,
            deadly: false,
            pitch: 0.,
            yaw: 0.,
            charged_at: 0.,
            longer_rest: 0.,
            bursts: 0,
            hits: 0,
            most_hits: 0,
            near: 0,
            most_near: 0,
            circle: 0.,
            dodging: 0.,
            last_turning: 0.,
            loud: false,
        }
    }
}

/// Pitch and yaw of a direction, degrees, down being positive.
fn turned(direction: Vec3) -> (f32, f32) {
    let flat = direction.truncate().length();
    (
        -direction.z.atan2(flat).to_degrees(),
        direction.y.atan2(direction.x).to_degrees(),
    )
}

impl Helicopter {
    /// The inputs about its gun; false for another.
    pub(super) fn gun_input(&mut self, input: &str, now: f64, out: &mut Vec<Command>) -> bool {
        match input {
            "gunon" => self.gun.on = true,
            "gunoff" => {
                self.gun.on = false;
                self.gun_loop(false, out);
            }
            "resetidletime" if self.gun.state == State::Idle => self.next_attack = now,
            "resetidletime" => {}
            "enabledeadlyshooting" => self.gun.deadly = true,
            "disabledeadlyshooting" => self.gun.deadly = false,
            "startnormalshooting" => self.gun.cycle = Cycle::Normal,
            "startlongcycleshooting" => self.gun.cycle = Cycle::Long,
            "startcontinuousshooting" => self.gun.cycle = Cycle::Continuous,
            "startfastshooting" => self.gun.cycle = Cycle::Fast,
            _ => return false,
        }
        true
    }

    pub(super) fn gun_loop(&mut self, on: bool, out: &mut Vec<Command>) {
        if std::mem::replace(&mut self.gun.loud, on) != on {
            out.push(Command::GunLoop(on));
        }
    }

    /// IsDeadlyShooting.
    pub fn shoots_to_kill(&self) -> bool {
        self.gun.deadly || self.attack == Attack::Bullrush && self.rush.shoots_idle_player()
    }

    /// FireBullets: whether the rest of this firing passes the player by.
    pub fn spares_player(&self) -> bool {
        self.gun.hits >= self.gun.most_hits && !self.enemy_drives && !self.shoots_to_kill()
    }

    pub fn struck_player(&mut self) {
        self.gun.hits += 1;
    }

    /// GetMaxFiringDistance.
    pub(super) fn firing_distance(&self) -> f32 {
        if self.enemy_drives {
            8000.
        } else {
            2500.
        }
    }

    /// The rest of FireGun once no bombs are due: aim, then charge or shoot.
    pub(super) fn work_gun(&mut self, now: f64, around: &Around, out: &mut Vec<Command>) {
        let mounts = around.mounts;
        let vehicle = around.enemy.and_then(|e| e.vehicle);
        // It aims at him until it charges, then where his vehicle is.
        let fire_at = match vehicle {
            Some(v) if self.gun.state != State::Idle => v.center,
            _ => self.target,
        };
        let wanted = (fire_at - mounts.gun).normalize_or_zero();
        self.aim_gun(wanted, around.enemy.as_ref());
        if self.gun.state == State::Charging && !self.charged(now, around) {
            return;
        }
        let aim = mounts.muzzle - mounts.gun;
        let aim = aim.normalize_or(self.body.axes().0);
        if self.gun.state == State::Firing {
            self.fire_burst(now, around, (aim, fire_at), out);
        } else {
            self.start_charging(now, around, (aim, wanted), out);
        }
    }

    /// PoseGunTowardTargetDirection.
    fn aim_gun(&mut self, wanted: Vec3, enemy: Option<&Enemy>) {
        let turn = crate::physics::angles(self.body.angles);
        let (mut pitch, mut yaw) = turned(turn.inverse() * wanted);
        if self.attack == Attack::Bullrush && !self.rush.shoots_idle_player() {
            if let Some(enemy) = enemy {
                let down = if enemy.vehicle.is_some() { 0. } else { 10. };
                let up = if enemy.vehicle.is_some() { 12. } else { 10. };
                (pitch, yaw) = (pitch.clamp(-up, down), yaw.clamp(-10., 10.));
            }
        }
        self.gun.pitch += (pitch - self.gun.pitch).clamp(-AIM_STEP, AIM_STEP);
        self.gun.yaw += (yaw - self.gun.yaw).clamp(-AIM_STEP, AIM_STEP);
    }

    /// DoGunIdle.
    fn start_charging(
        &mut self,
        now: f64,
        around: &Around,
        (aim, wanted): (Vec3, Vec3),
        out: &mut Vec<Command>,
    ) {
        const CHARGE: Command = Command::Sound(super::CHARGE_GUN);
        if self.attack == Attack::Bullrush && self.rush.shoots() {
            out.push(CHARGE);
            self.gun.charged_at = now + f64::from(CHARGE_TIME);
            self.gun.state = State::Charging;
            self.gun.circle = CIRCLE.1;
            return;
        }
        let Some(enemy) = around.enemy.filter(|_| self.next_attack <= now) else {
            return;
        };
        let cone = (around.numbers.cone * 0.5).max(CHARGE_CONE);
        let far = self.body.origin.distance(enemy.center) > self.firing_distance();
        if far || aim.dot(wanted) < cone.to_radians().cos() {
            return;
        }
        let mut wait = 0.;
        if self.gun.cycle != Cycle::Fast {
            out.push(CHARGE);
            wait = CHARGE_TIME * (0.9 + 0.2 * self.roll());
        }
        self.gun.charged_at = now + f64::from(wait);
        self.gun.state = State::Charging;
        (self.gun.dodging, self.gun.last_turning) = (0., 0.);
    }

    /// DoGunCharging: true once it is charged, with how long it fires and how often it hits.
    fn charged(&mut self, now: f64, around: &Around) -> bool {
        let vehicle = around.enemy.and_then(|e| e.vehicle);
        if let Some(v) = vehicle {
            self.gun.dodging += (v.turning - self.gun.last_turning).abs();
            self.gun.last_turning = v.turning;
        }
        if self.gun.charged_at > now {
            return false;
        }
        self.gun.state = State::Firing;
        if self.craft.flags & super::AGGRESSIVE != 0 {
            self.pather.pause = Pause::AtNextSight;
        }
        let deadly = self.shoots_to_kill();
        let rushing = self.attack == Attack::Bullrush;
        let mut factor = 1;
        self.gun.longer_rest = 0.;
        self.gun.bursts = match self.gun.cycle {
            _ if deadly => {
                factor = 2;
                60
            }
            _ if rushing => 1,
            Cycle::Continuous => {
                factor = 1000;
                0
            }
            Cycle::Long => {
                factor = 2;
                60
            }
            Cycle::Normal | Cycle::Fast => {
                let least = around.numbers.bursts;
                let bursts = pick(self.roll(), least, 2 * least);
                self.gun.longer_rest = 0.1 * (bursts - least) as f32;
                bursts
            }
        };
        let (hits, near) = match vehicle {
            None if deadly => (DEADLY_HITS, 10000),
            None => (pick(self.roll(), 6, 9), 10000),
            Some(v) => self.hits_on_vehicle(&v),
        };
        self.gun.most_hits = hits * factor;
        self.gun.most_near = near * factor;
        (self.gun.hits, self.gun.near) = (0, 0);
        true
    }

    /// How often it hits a vehicle, and how often it comes near: less the faster it goes and the
    /// harder it steered.
    fn hits_on_vehicle(&mut self, vehicle: &Vehicle) -> (i32, i32) {
        let speed = (vehicle.velocity.length().clamp(150., 600.) - 150.) / 450.;
        let dodging = (self.gun.dodging.clamp(100., 400.) - 100.) / 300.;
        let hard = 0.5 * (speed + dodging);
        let hits = (7. - 7.5 * hard + 0.5) as i32;
        let near = (70. - 65. * hard + 0.5) as i32;
        self.gun.circle = CIRCLE.0 + (CIRCLE.1 - CIRCLE.0) * spline(hard);
        (
            pick(self.roll(), (hits - 1).max(0), hits + 1),
            pick(self.roll(), (near - 5).max(0), near + 5),
        )
    }

    /// DoGunFiring: one burst a think until the firing is over.
    fn fire_burst(
        &mut self,
        now: f64,
        around: &Around,
        (aim, fire_at): (Vec3, Vec3),
        out: &mut Vec<Command>,
    ) {
        self.gun_loop(true, out);
        let from = around.mounts.muzzle;
        let rushing = self.attack == Attack::Bullrush;
        let directions = match around.enemy.as_ref() {
            enemy if rushing && self.rush.shoots_running() => {
                let accurate = enemy.filter(|_| self.gun.bursts == 0);
                self.ahead(around, aim, accurate)
            }
            Some(enemy) if enemy.vehicle.is_some() => self.at_vehicle(around, enemy, fire_at),
            Some(enemy) if enemy.player && self.shoots_to_kill() => {
                self.ahead(around, aim, Some(enemy))
            }
            Some(enemy) if enemy.player => self.at_player(around, enemy, aim),
            _ => self.ahead(around, aim, None),
        };
        out.push(Command::Shots { from, directions });
        out.push(Command::Flash);
        self.gun.bursts -= 1;
        if rushing {
            if self.gun.bursts < 0 {
                self.gun.bursts = BETWEEN_HITS;
            }
            return;
        }
        if self.gun.bursts > 0 {
            return;
        }
        self.gun_loop(false, out);
        let rest = self.gun.longer_rest + IDLE_TIME * (0.9 + 0.2 * self.roll());
        self.next_attack = now + f64::from(rest);
        self.gun.state = State::Idle;
        self.pather.pause = Pause::None;
    }

    fn spread(&mut self, direction: Vec3, spread: f32) -> Vec3 {
        let mut seed = self.seed;
        let shot = apply_spread(direction, spread, 1., &mut || {
            super::super::roll(&mut seed) * 2. - 1.
        });
        self.seed = seed;
        shot
    }

    /// A point in a box, each side from `low` to `high` of it.
    fn point_in(&mut self, (mins, maxs): (Vec3, Vec3), (low, high): (f32, f32)) -> Vec3 {
        let mut one = || low + (high - low) * self.roll();
        mins + (maxs - mins) * Vec3::new(one(), one(), one())
    }

    /// ShootAtFacingDirection: along the gun, but for a first round at `accurate` if he is in the
    /// firing cone.
    fn ahead(&mut self, around: &Around, aim: Vec3, accurate: Option<&Enemy>) -> Vec<Vec3> {
        let from = around.mounts.muzzle;
        let spread = around.numbers.spread();
        let straight = accurate.and_then(|enemy| {
            let way = enemy.center - from;
            let along = way.dot(aim);
            let beside = (way - aim * along).length();
            let inside = along > 0. && beside / way.length() <= spread;
            inside.then(|| way.normalize_or_zero())
        });
        let left = around.numbers.rounds - i32::from(straight.is_some());
        let mut shots: Vec<Vec3> = straight.into_iter().collect();
        shots.extend((0..left).map(|_| self.spread(aim, spread)));
        shots
    }

    /// ShootAtPlayer: one round at him with its spread, then the props around him, then as many
    /// at him as his hits left over the bursts left, and the rest along the gun.
    fn at_player(&mut self, around: &Around, enemy: &Enemy, aim: Vec3) -> Vec<Vec3> {
        let from = around.mounts.muzzle;
        let tight = (around.numbers.cone * PLAYER_TIGHTEN * 0.5)
            .to_radians()
            .sin();
        // BodyTarget, with its noise: between the center and the eyes.
        let body = enemy.center.lerp(enemy.eyes, self.roll());
        let mut shots = vec![self.spread(body - from, tight)];
        let mut props = self.shuffled((around.props)(enemy.center));
        let left = (self.gun.most_hits - self.gun.hits) as f32 / self.gun.bursts.max(1) as f32;
        let mut at_him = (left + 0.5) as i32;
        for _ in 1..around.numbers.rounds {
            let way = if let Some(prop) = props.pop() {
                self.point_in(prop, (0.25, 0.75)) - from
            } else if at_him > 0 {
                at_him -= 1;
                self.point_in(enemy.bounds, (0., 1.)) - from
            } else {
                self.spread(aim, around.numbers.spread())
            };
            shots.push(way.normalize_or_zero());
        }
        shots
    }

    fn shuffled(&mut self, mut boxes: Vec<(Vec3, Vec3)>) -> Vec<(Vec3, Vec3)> {
        for i in 0..boxes.len() {
            let other = pick(self.roll(), 0, boxes.len() as i32 - 1) as usize;
            boxes.swap(i, other);
        }
        boxes
    }

    /// ShootAtVehicle: one round at the driver while this firing may hit, half of the rest in the
    /// circle around the vehicle, the others at the props around it or in the circle too.
    fn at_vehicle(&mut self, around: &Around, enemy: &Enemy, fire_at: Vec3) -> Vec<Vec3> {
        let from = around.mounts.muzzle;
        let mut left = around.numbers.rounds;
        let mut shots = Vec::new();
        if self.gun.hits < self.gun.most_hits {
            let noise = self.point_in((Vec3::splat(-5.), Vec3::splat(5.)), (0., 1.));
            shots.push((enemy.eyes - from + noise).normalize_or_zero());
            left -= 1;
        }
        let near = left / 2;
        shots.extend((0..near).map(|_| self.in_circle(from, enemy, fire_at)));
        let props = self.shuffled((around.props)(enemy.center));
        for i in (0..left - near).rev() {
            let shot = match props.get(i as usize) {
                Some(&prop) => (self.point_in(prop, (0.25, 0.75)) - from).normalize_or_zero(),
                None => self.in_circle(from, enemy, fire_at),
            };
            shots.push(shot);
        }
        shots
    }

    /// ShootInsideCircleOfDeath.
    fn in_circle(&mut self, from: Vec3, enemy: &Enemy, fire_at: Vec3) -> Vec3 {
        let vehicle = enemy.vehicle;
        if self.attack != Attack::Bullrush {
            if self.gun.near >= self.gun.most_near && vehicle.is_some() {
                let (center, radius) = vehicle.map_or((enemy.center, 0.), |v| (v.center, v.radius));
                return self.just_past(from, (center, radius), (10., 80.));
            }
            if self.gun.hits >= self.gun.most_hits {
                self.gun.near += 6;
                let half = (enemy.bounds.1 - enemy.bounds.0) * 0.5;
                return self.just_past(from, (enemy.center, half.length()), (20., 50.));
            }
            self.gun.near += 1;
        }
        let (x, y) = loop {
            let (x, y) = (self.roll() * 2. - 1., self.roll() * 2. - 1.);
            if x * x + y * y <= 1. {
                break (x, y);
            }
        };
        (fire_at + Vec3::new(x, y, 0.) * self.gun.circle - from).normalize_or_zero()
    }

    /// AimCloseToTargetButMiss: past a body of a radius by so much, on any side of it.
    fn just_past(
        &mut self,
        from: Vec3,
        (center, radius): (Vec3, f32),
        (least, most): (f32, f32),
    ) -> Vec3 {
        let way = center - from;
        let far = way.length();
        let radius = radius + least + (most - least) * self.roll();
        let past = if far > radius {
            far * radius / (far * far - radius * radius).sqrt()
        } else {
            radius
        };
        let side = self.point_in((Vec3::NEG_ONE, Vec3::ONE), (0., 1.));
        let side = side.reject_from(way / far.max(1e-3)).normalize_or(Vec3::Z);
        (way + side * past).normalize_or_zero()
    }
}
