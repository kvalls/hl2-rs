//! Vehicles the player drives (`CPropVehicleDriveable` with its `CBaseServerVehicle`).
//!
//! `script` reads the installed vehicle scripts, `seat` holds the rules of getting in and out, the
//! engine and the outputs, `view` levels the driver's eyes, and `airboat` moves the airboat.

pub mod airboat;
pub mod script;
pub mod seat;
pub mod view;

/// Vehicle speeds are written in miles per hour; the world counts inches per second.
pub const INCHES_PER_MILE_PER_HOUR: f32 = 17.6;

/// Moves `value` toward `target` by at most `step` (`Approach`).
pub fn approach(target: f32, value: f32, step: f32) -> f32 {
    value + (target - value).clamp(-step.abs(), step.abs())
}

/// Maps `value` from one range into another and stops at both ends (`RemapValClamped`).
pub fn remap_clamped(value: f32, from: (f32, f32), to: (f32, f32)) -> f32 {
    if from.0 == from.1 {
        return if value >= from.1 { to.1 } else { to.0 };
    }
    let part = ((value - from.0) / (from.1 - from.0)).clamp(0., 1.);
    to.0 + (to.1 - to.0) * part
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approach_stops_at_the_target() {
        assert_eq!(approach(1., 0., 0.25), 0.25);
        assert_eq!(approach(1., 0.9, 0.25), 1.);
        assert_eq!(approach(-1., 0., 0.25), -0.25);
    }

    #[test]
    fn a_remapped_value_stops_at_both_ends() {
        assert_eq!(remap_clamped(5., (0., 10.), (0., 2.)), 1.);
        assert_eq!(remap_clamped(-5., (0., 10.), (0., 2.)), 0.);
        assert_eq!(remap_clamped(50., (0., 10.), (0., 2.)), 2.);
        assert_eq!(remap_clamped(1., (0., 0.), (3., 4.)), 4.);
    }
}
