//! What moves on the airboat's model: the propeller and its blur (`UpdatePropeller`), the speed
//! gauge (`UpdateGauge`) and the steering (`CFourWheelVehiclePhysics::Think`).

use modkit_core::animation::Rig;

use crate::vehicles::approach;

/// Body groups of the model.
pub const GUN: usize = 1;
pub const PROPELLER: usize = 2;
pub const BLUR: usize = 3;
pub const SPINNING: &str = "propeller_spin1";

/// From these rates of spin on the blur shows, and then the propeller itself is gone.
const BLURRED: f32 = 0.2;
const ONLY_BLUR: f32 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Looks {
    /// 0 stands, 1 is full speed; negative in reverse.
    pub spin: f32,
    /// How far the propeller's sequence has run, seconds.
    pub turned: f32,
    steer: f32,
    gauge: f32,
    /// Yaw and pitch of the gun, degrees.
    pub gun: (f32, f32),
}

impl Looks {
    /// `throttle` from -1 to 1, `steering` as the driver holds it, `speed` as a part of the
    /// top speed.
    pub fn step(&mut self, driven: bool, throttle: f32, steering: f32, speed: f32, dt: f32) {
        // With somebody in it the propeller always turns a little.
        let target = if throttle == 0. && driven {
            0.2
        } else {
            throttle
        };
        let quick = self.spin < target && target > 0.;
        self.spin = approach(target, self.spin, if quick { dt } else { dt * 0.4 });
        self.turned += self.spin * dt;
        self.steer = self.steer * 0.8 + steering * 0.2;
        self.gauge = speed.clamp(0., 1.);
    }

    /// Whether the propeller shows, and its blur.
    pub fn propeller(&self) -> (bool, bool) {
        let spin = self.spin.abs();
        (spin <= ONLY_BLUR, spin > BLURRED)
    }

    /// The model's pose parameters these drive.
    pub fn apply(&self, rig: &Rig, params: &mut [f32]) {
        for (name, value) in self.values() {
            if let Some(i) = rig.pose_parameter(name) {
                params[i] = rig.pose_parameters[i].normalize(value);
            }
        }
    }

    pub fn values(&self) -> [(&'static str, f32); 4] {
        [
            ("vehicle_steer", self.steer),
            ("Gauge", self.gauge),
            ("vehicle_weapon_yaw", self.gun.0),
            ("vehicle_weapon_pitch", self.gun.1),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_propeller_speeds_up_faster_than_it_slows_down() {
        let mut looks = Looks::default();
        let mut run = |throttle: f32, driven: bool, seconds: f32| {
            for _ in 0..(seconds / 0.01) as usize {
                looks.step(driven, throttle, 0., 0., 0.01);
            }
            (looks.spin, looks.propeller())
        };
        let near = |a: f32, b: f32| (a - b).abs() < 0.02;
        let (spin, shown) = run(0., true, 1.);
        assert!(near(spin, 0.2) && shown == (true, false), "{spin}");
        let (spin, shown) = run(1., true, 0.3);
        assert!(near(spin, 0.5) && shown == (true, true), "{spin}");
        let (spin, shown) = run(1., true, 0.5);
        assert!(near(spin, 1.) && shown == (false, true), "{spin}");
        let (spin, _) = run(0., false, 1.);
        assert!(near(spin, 0.6), "{spin}");
        let (spin, shown) = run(0., false, 3.);
        assert!(near(spin, 0.) && shown == (true, false), "{spin}");
    }

    #[test]
    fn the_steering_follows_the_driver_softly() {
        let mut looks = Looks::default();
        looks.step(true, 0., 1., 0.5, 0.015);
        let [(_, first), (_, gauge), ..] = looks.values();
        assert!((first - 0.2).abs() < 1e-6 && gauge == 0.5);
        for _ in 0..30 {
            looks.step(true, 0., 1., 0.5, 0.015);
        }
        assert!(looks.values()[0].1 > 0.99);
    }
}
