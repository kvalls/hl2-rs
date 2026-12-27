//! The HEV suit's auxiliary power (`CHL2_Player::SuitPower_*`) and what the speed keys make of it
//! (`HandleSpeedChanges`, `StartSprinting`, `StopSprinting`, as the installed server has them).

use serde::Serialize;

/// Power recharge, percent per second, and the device-free time before it starts.
const CHARGE_RATE: f32 = 12.5;
const RECHARGE_DELAY: f64 = 0.5;
/// Less than this much power starts no sprint.
const SPRINT_NEEDS: f32 = 10.;

pub const SPRINT_START: &str = "HL2Player.SprintStart";
pub const SPRINT_NO_POWER: &str = "HL2Player.SprintNoPower";

/// What runs on the suit's power (`bits_SUIT_DEVICE_*`); the flashlight has its own battery
/// (`flashlight.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Sprint = 1,
    Breather = 4,
}

impl Device {
    /// Percent per second.
    fn drain(self) -> f32 {
        match self {
            Self::Sprint => 12.5,
            Self::Breather => 6.7,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SuitPower {
    /// 0..100.
    pub power: f32,
    devices: u32,
    load: f32,
    pub(crate) all_off_at: f64,
    /// Whoever sprints on the spot spends nothing on it.
    #[serde(skip)]
    idle: bool,
    /// `sv_infinite_aux_power`.
    #[serde(skip)]
    pub infinite: bool,
}

impl Default for SuitPower {
    fn default() -> Self {
        Self {
            power: 100.,
            devices: 0,
            load: 0.,
            all_off_at: 0.,
            idle: false,
            infinite: false,
        }
    }
}

impl SuitPower {
    fn add(&mut self, device: Device, rate: f32) -> bool {
        if self.on(device) {
            return false;
        }
        self.devices |= device as u32;
        self.load += rate;
        true
    }

    /// Removing a device costs a tenth of its drain rate (the engine's defence against tapping).
    fn remove(&mut self, device: Device, rate: f32, now: f64) -> bool {
        if !self.on(device) {
            return false;
        }
        self.drain(rate * 0.1);
        self.devices &= !(device as u32);
        self.load -= rate;
        if self.devices == 0 {
            self.all_off_at = now;
            self.load = 0.;
        }
        true
    }

    /// Turns a device with the usual drain on or off.
    pub fn set(&mut self, device: Device, on: bool, now: f64) -> bool {
        if on {
            self.add(device, device.drain())
        } else {
            self.remove(device, device.drain(), now)
        }
    }

    /// False when the power ran out.
    fn drain(&mut self, amount: f32) -> bool {
        if self.infinite {
            return true;
        }
        self.power -= amount;
        if self.power < 0.01 {
            self.power = 0.;
            return false;
        }
        true
    }

    /// One frame: recharge when no device has run for half a second, else drain the load; false when
    /// it ran out.
    pub(crate) fn update(&mut self, dt: f32, now: f64) -> bool {
        if self.devices == 0 {
            if self.power < 100. && now >= self.all_off_at + RECHARGE_DELAY {
                self.power = (self.power + CHARGE_RATE * dt).min(100.);
            }
            return true;
        }
        let spared = if self.idle && self.on(Device::Sprint) {
            Device::Sprint.drain()
        } else {
            0.
        };
        self.drain((self.load - spared).max(0.) * dt)
    }

    pub fn on(&self, device: Device) -> bool {
        self.devices & device as u32 != 0
    }

    pub fn active(&self) -> bool {
        self.devices != 0
    }
}

/// The keys that say how fast the player goes, and what else counts for it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stride {
    pub sprint_key: bool,
    pub walk_key: bool,
    pub crouch_key: bool,
    pub suit: bool,
    /// He is alive and carries nothing heavy (`EnableSprint`).
    pub enabled: bool,
    /// Nothing forbids to start: his eyes are over water, and there is no `suit_no_sprint`.
    pub may_sprint: bool,
    /// He stands crouched on the ground.
    pub crouched: bool,
    /// Along the ground, at all.
    pub moving: bool,
}

/// How fast he goes.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Pace {
    pub sprinting: bool,
    /// Walking speed: the walk key, or no suit.
    pub walking: bool,
    #[serde(skip)]
    held: Held,
}

/// The keys as they were in the tick before.
#[derive(Clone, Copy, Debug, Default)]
struct Held {
    sprint: bool,
    crouch: bool,
}

impl Pace {
    /// One tick, before the move. `room`: a standing hull fits where he is. Returns the sound of
    /// the suit.
    pub fn step(
        &mut self,
        stride: Stride,
        power: &mut SuitPower,
        now: f64,
        room: impl FnOnce() -> bool,
    ) -> Option<&'static str> {
        let before = std::mem::replace(
            &mut self.held,
            Held {
                sprint: stride.sprint_key,
                crouch: stride.crouch_key,
            },
        );
        let changed = before.sprint != stride.sprint_key;
        let may = stride.enabled && stride.may_sprint && !self.walking;
        let wants = may && stride.suit && stride.sprint_key;
        // Whoever gets up with the sprint key down sprints on.
        let gets_up = wants && before.crouch && !stride.crouch_key;
        let mut sound = None;
        if (self.sprinting != wants && changed) || gets_up {
            if !wants {
                self.stop(power, now);
            } else if room() {
                if power.power < SPRINT_NEEDS {
                    sound = (!before.sprint).then_some(SPRINT_NO_POWER);
                } else if power.set(Device::Sprint, true, now) {
                    self.sprinting = true;
                    sound = Some(SPRINT_START);
                }
            }
        }
        let crouched = stride.crouched && stride.crouch_key;
        if crouched || power.power <= 0. || !stride.suit || !stride.enabled {
            self.stop(power, now);
        }
        self.walking = !stride.suit || stride.walk_key && !self.sprinting && !stride.crouch_key;
        power.idle = !stride.moving;
        sound
    }

    /// StopSprinting.
    pub fn stop(&mut self, power: &mut SuitPower, now: f64) {
        if std::mem::take(&mut self.sprinting) {
            power.set(Device::Sprint, false, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPRINT: Stride = Stride {
        sprint_key: true,
        walk_key: false,
        crouch_key: false,
        suit: true,
        enabled: true,
        may_sprint: true,
        crouched: false,
        moving: true,
    };
    const IDLE: Stride = Stride {
        sprint_key: false,
        ..SPRINT
    };

    #[test]
    fn a_sprint_lasts_eight_seconds_and_wants_a_fresh_press() {
        let (mut pace, mut power) = (Pace::default(), SuitPower::default());
        assert_eq!(
            pace.step(SPRINT, &mut power, 0., || true),
            Some(SPRINT_START)
        );
        let mut lasted = 0;
        for tick in 1..1000 {
            power.update(0.015, f64::from(tick) * 0.015);
            pace.step(SPRINT, &mut power, f64::from(tick) * 0.015, || true);
            lasted += usize::from(pace.sprinting);
        }
        assert!((530..536).contains(&lasted), "{lasted}");
        assert!(!pace.sprinting && power.power > 50., "{}", power.power);
        // Still held: nothing. Pressed anew: off he goes.
        pace.step(IDLE, &mut power, 16., || true);
        assert_eq!(
            pace.step(SPRINT, &mut power, 16.1, || true),
            Some(SPRINT_START)
        );
        // Not on the last tenth.
        pace.step(IDLE, &mut power, 17., || true);
        power.power = 9.;
        assert_eq!(
            pace.step(SPRINT, &mut power, 17.1, || true),
            Some(SPRINT_NO_POWER)
        );
        assert!(!pace.sprinting);
    }

    #[test]
    fn standing_still_costs_nothing_and_crouching_ends_it() {
        let (mut pace, mut power) = (Pace::default(), SuitPower::default());
        let still = Stride {
            moving: false,
            ..SPRINT
        };
        pace.step(still, &mut power, 0., || true);
        power.update(4., 4.);
        assert_eq!(power.power, 100.);
        let crouched = Stride {
            crouch_key: true,
            crouched: true,
            ..SPRINT
        };
        pace.step(crouched, &mut power, 4., || true);
        assert!(!pace.sprinting && !power.active());
        // Up again with the key still down, where there is room.
        pace.step(SPRINT, &mut power, 5., || false);
        assert!(!pace.sprinting);
        pace.step(crouched, &mut power, 5.1, || true);
        pace.step(SPRINT, &mut power, 5.2, || true);
        assert!(pace.sprinting);
    }

    #[test]
    fn without_the_suit_he_walks_whatever_he_presses() {
        let (mut pace, mut power) = (Pace::default(), SuitPower::default());
        let bare = Stride {
            suit: false,
            ..SPRINT
        };
        assert_eq!(pace.step(bare, &mut power, 0., || true), None);
        assert!(pace.walking && !pace.sprinting);
        // The suit on: the ordinary speed, and slow with the walk key.
        pace.step(IDLE, &mut power, 1., || true);
        assert!(!pace.walking);
        let slow = Stride {
            walk_key: true,
            ..IDLE
        };
        pace.step(slow, &mut power, 2., || true);
        assert!(pace.walking);
    }

    #[test]
    fn infinite_power_and_the_pause_before_it_recharges() {
        let mut power = SuitPower::default();
        power.set(Device::Sprint, true, 0.);
        power.infinite = true;
        power.update(60., 60.);
        assert_eq!(power.power, 100.);
        power.infinite = false;
        power.update(3., 63.);
        // Off costs a tenth of the rate, then half a second passes.
        power.set(Device::Sprint, false, 63.);
        assert!((power.power - 61.25).abs() < 1e-3, "{}", power.power);
        power.update(0.25, 63.25);
        assert!((power.power - 61.25).abs() < 1e-3);
        power.update(1., 64.25);
        assert!((power.power - 73.75).abs() < 1e-3);
    }

    #[test]
    fn the_breather_drains_beside_the_sprint() {
        let mut power = SuitPower::default();
        power.set(Device::Breather, true, 0.);
        power.update(5., 5.);
        assert!((power.power - 66.5).abs() < 0.01);
        power.set(Device::Sprint, true, 5.);
        power.update(1., 6.);
        assert!((power.power - 47.3).abs() < 0.01);
    }
}
