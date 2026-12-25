//! The airboat's gun (`CPropAirboat::AimGunAt`, `UpdateGunState`, `FireGun`): it points where the
//! driver looks, as far as it turns, fires every tick while he holds the attack key, and its
//! charge comes back when he lets go.

use glam::{Mat4, Vec3};

use crate::sounds::{entity_emitter, PatchOp, SoundRequest};

/// `sk_airboat_max_ammo` and `sk_airboat_recharge_rate`.
const FULL: i32 = 100;
const RECHARGE: f32 = 15.;
/// `FIRING_DISCHARGE_RATE`: charge a tick of fire costs.
const DISCHARGE: f32 = 1. / 3.;
/// How far it turns, right to left and up to down. The model stops at 10 degrees down.
const YAW: (f32, f32) = (-165., 75.);
const PITCH: (f32, f32) = (-60., 30.);
const MODEL_DOWN: f32 = 10.;
/// `CANNON_HEAVY_SHOT_INTERVAL`: so often one straight shot takes the place of two wide ones.
const HEAVY_EVERY: f64 = 0.2;
pub const RANGE: f32 = 4096.;
/// VECTOR_CONE_5DEGREES.
const CONE: f32 = 0.043_62;
/// Every so many bullets one leaves a tracer (FireBullets' default), and one in so many an
/// impact (`DoImpactEffect`).
const TRACER_EVERY: u32 = 4;
const IMPACT_EVERY: u32 = 6;

pub const AMMO: &str = "AirboatGun";
const LOOP: &str = "Airboat.FireGunLoop";
const REV_DOWN: &str = "Airboat.FireGunRevDown";
pub const SOUNDS: &[&str] = &[LOOP, REV_DOWN];

#[derive(Clone, Debug, PartialEq)]
pub struct Gun {
    pub mounted: bool,
    charge: i32,
    /// Parts of a unit of charge still to come or to go.
    coming: f32,
    going: f32,
    /// Where it is turned, degrees: yaw to the left, pitch down.
    pub yaw: f32,
    pub pitch: f32,
    /// The driver looks where it does not turn.
    pub stopped: bool,
    firing: bool,
    heard: bool,
    heavy_at: f64,
    bullets: u32,
    random: u32,
}

impl Gun {
    /// A gun from the map starts empty, one from `EnableGun` full.
    pub fn new(mounted: bool) -> Self {
        Self {
            mounted,
            charge: 0,
            coming: 0.,
            going: 0.,
            yaw: 0.,
            pitch: 0.,
            stopped: true,
            firing: false,
            heard: false,
            heavy_at: 0.,
            bullets: 0,
            random: 1,
        }
    }

    pub fn enable(&mut self, on: bool) {
        self.mounted = on;
        if on {
            self.charge = FULL;
        }
    }

    pub fn charge(&self) -> i32 {
        self.charge
    }

    /// Turns toward a point; `frame` is the `gun` attachment as it stands now.
    pub fn aim(&mut self, frame: Mat4, at: Vec3) {
        let to = frame.inverse().transform_point3(at).normalize_or(Vec3::X);
        let yaw = self.yaw + to.y.atan2(to.x).to_degrees();
        let pitch = self.pitch - to.z.atan2(to.truncate().length()).to_degrees();
        let yaw = (yaw + 180.).rem_euclid(360.) - 180.;
        self.yaw = yaw.clamp(YAW.0, YAW.1);
        self.pitch = pitch.clamp(PITCH.0, MODEL_DOWN);
        self.stopped = yaw != self.yaw || pitch != pitch.clamp(PITCH.0, PITCH.1);
    }

    /// One tick with the attack key up or down. Some when it fires.
    pub fn trigger(
        &mut self,
        id: usize,
        held: bool,
        (now, dt): (f64, f32),
        out: &mut Vec<SoundRequest>,
    ) -> Option<Volley> {
        if !self.mounted {
            return None;
        }
        let was_firing = std::mem::replace(&mut self.firing, held);
        let mut volley = None;
        if held && self.charge > 0 {
            self.going += DISCHARGE;
            let gone = self.going as i32;
            self.going -= gone as f32;
            self.charge -= gone;
            let heavy = now >= self.heavy_at;
            if heavy {
                self.heavy_at = now + HEAVY_EVERY;
            }
            volley = Some(Volley { heavy });
            if self.charge == 0 {
                out.push(REV_DOWN.into());
            }
        } else if !held {
            if was_firing && self.charge != 0 {
                out.push(REV_DOWN.into());
            }
            self.recharge(dt);
        }
        self.tell_loop(id, held && self.charge > 0, out);
        volley
    }

    /// `RechargeAmmo`: what the last burst has not yet cost comes first.
    fn recharge(&mut self, dt: f32) {
        if self.charge >= FULL {
            return;
        }
        let mut amount = RECHARGE * dt;
        let owed = self.going.min(amount);
        self.going -= owed;
        amount -= owed;
        self.coming += amount;
        let whole = self.coming as i32;
        self.coming -= whole as f32;
        self.charge = (self.charge + whole).min(FULL);
    }

    pub fn silence(&mut self, id: usize, out: &mut Vec<SoundRequest>) {
        self.firing = false;
        self.tell_loop(id, false, out);
    }

    fn tell_loop(&mut self, id: usize, on: bool, out: &mut Vec<SoundRequest>) {
        if std::mem::replace(&mut self.heard, on) == on {
            return;
        }
        let op = if on {
            PatchOp::Play {
                volume: 1.,
                pitch: 100.,
            }
        } else {
            PatchOp::Destroy
        };
        out.push(SoundRequest::patch(LOOP, entity_emitter(id), op));
    }

    /// The bullets of a volley toward `ahead`, each with whether it shows a tracer and an impact.
    pub fn bullets(&mut self, volley: Volley, ahead: Vec3) -> Vec<Bullet> {
        let count = if volley.heavy { 1 } else { 2 };
        let mut impact_free = true;
        (0..count)
            .map(|_| {
                self.bullets = self.bullets.wrapping_add(1);
                let direction = if volley.heavy {
                    ahead
                } else {
                    self.spread(ahead)
                };
                let impact = impact_free && self.next().is_multiple_of(IMPACT_EVERY);
                impact_free &= !impact;
                Bullet {
                    direction,
                    tracer: self.bullets % TRACER_EVERY == 1,
                    impact,
                }
            })
            .collect()
    }

    /// CShotManipulator::ApplySpread: two uniforms an axis, within the disk.
    fn spread(&mut self, ahead: Vec3) -> Vec3 {
        let (x, y) = loop {
            let (x, y) = (
                (self.uniform() + self.uniform()) * 0.5,
                (self.uniform() + self.uniform()) * 0.5,
            );
            if x * x + y * y <= 1. {
                break (x, y);
            }
        };
        let right = ahead.cross(Vec3::Z).normalize_or(Vec3::Y);
        let up = right.cross(ahead);
        (ahead + (right * x + up * y) * CONE).normalize_or(ahead)
    }

    /// A value from -1 to 1.
    pub fn uniform(&mut self) -> f32 {
        self.next() as f32 / 16_384. - 1.
    }

    fn next(&mut self) -> u32 {
        self.random = (self.random.wrapping_mul(1_103_515_245)).wrapping_add(12_345);
        (self.random >> 16) & 0x7fff
    }
}

/// The shots of one tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volley {
    pub heavy: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bullet {
    pub direction: Vec3,
    pub tracer: bool,
    pub impact: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK: f32 = 0.015;

    fn hold(gun: &mut Gun, held: bool, ticks: usize) -> (usize, usize, Vec<SoundRequest>) {
        let (mut volleys, mut heavy, mut out) = (0, 0, Vec::new());
        for tick in 0..ticks {
            let now = 100. + f64::from(TICK) * tick as f64;
            if let Some(volley) = gun.trigger(2, held, (now, TICK), &mut out) {
                volleys += 1;
                heavy += usize::from(volley.heavy);
            }
        }
        (volleys, heavy, out)
    }

    #[test]
    fn a_full_gun_fires_for_three_hundred_ticks_and_then_charges() {
        let mut gun = Gun::new(false);
        assert_eq!(hold(&mut gun, true, 10).0, 0, "there is none yet");
        gun.enable(true);
        let (volleys, heavy, out) = hold(&mut gun, true, 400);
        assert!((299..=301).contains(&volleys), "{volleys}");
        assert!((21..=24).contains(&heavy), "every 0.2 s: {heavy}");
        assert_eq!(gun.charge(), 0);
        let names: Vec<_> = out.iter().map(|s| (s.name.as_str(), s.patch)).collect();
        let loud = PatchOp::Play {
            volume: 1.,
            pitch: 100.,
        };
        assert_eq!(names[0], (LOOP, Some(loud)));
        assert_eq!(names[1], (REV_DOWN, None));
        assert_eq!(names[2], (LOOP, Some(PatchOp::Destroy)));
        hold(&mut gun, false, 200);
        assert!((43..=45).contains(&gun.charge()), "{}", gun.charge());
        hold(&mut gun, false, 600);
        assert_eq!(gun.charge(), FULL);
    }

    #[test]
    fn a_released_key_ends_the_burst_with_its_sound() {
        let mut gun = Gun::new(true);
        gun.enable(true);
        hold(&mut gun, true, 5);
        let (volleys, _, out) = hold(&mut gun, false, 5);
        assert_eq!(volleys, 0);
        assert_eq!(out.iter().filter(|s| s.name == REV_DOWN).count(), 1);
    }

    #[test]
    fn it_turns_to_where_the_driver_looks_and_stops_at_its_limits() {
        let mut gun = Gun::new(true);
        // Its frame turns with it; far points make its place in the boat unimportant.
        let frame = |gun: &Gun| {
            let turned = crate::physics::angles(Vec3::new(gun.pitch, gun.yaw, 0.));
            Mat4::from_quat(turned)
        };
        let aim = |gun: &mut Gun, pitch: f32, yaw: f32| {
            let at = crate::physics::angles(Vec3::new(pitch, yaw, 0.)) * Vec3::X * 1e4;
            for _ in 0..4 {
                gun.aim(frame(gun), at);
            }
            (gun.pitch.round(), gun.yaw.round(), gun.stopped)
        };
        assert_eq!(aim(&mut gun, -20., 50.), (-20., 50., false));
        assert_eq!(aim(&mut gun, 0., -120.), (0., -120., false));
        let (_, yaw, stopped) = aim(&mut gun, 0., 100.);
        assert!(stopped && yaw == 75., "{yaw}");
    }

    #[test]
    fn a_wide_volley_is_two_bullets_in_five_degrees_and_a_heavy_one_is_straight() {
        let mut gun = Gun::new(true);
        let (mut tracers, mut impacts, mut widest) = (0, 0, 0f32);
        for _ in 0..600 {
            let bullets = gun.bullets(Volley { heavy: false }, Vec3::X);
            assert_eq!(bullets.len(), 2);
            for bullet in bullets {
                widest = widest.max(bullet.direction.angle_between(Vec3::X).to_degrees());
                tracers += u32::from(bullet.tracer);
                impacts += u32::from(bullet.impact);
            }
        }
        assert!((2. ..2.51).contains(&widest), "{widest}");
        assert_eq!(tracers, 300);
        assert!((130..260).contains(&impacts), "{impacts}");
        let heavy = gun.bullets(Volley { heavy: true }, Vec3::Y);
        assert!(heavy.len() == 1 && heavy[0].direction == Vec3::Y);
    }
}
