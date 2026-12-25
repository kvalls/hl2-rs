//! The driver's view (`SharedVehicleViewSmoothing`): the eyes sit at `vehicle_driver_eyes`, the
//! vehicle's yaw turns them, and small pitch and roll of the vehicle do not reach them.

/// Degrees up to which a tilt is hidden, and from which it is passed on in full.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltCurve {
    pub zero: f32,
    pub linear: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewCurves {
    pub pitch: TiltCurve,
    pub roll: TiltCurve,
}

/// `r_AirboatPitchCurveZero`, `r_AirboatPitchCurveLinear` and the same for the roll.
pub const AIRBOAT: ViewCurves = ViewCurves {
    pitch: TiltCurve {
        zero: 25.,
        linear: 60.,
    },
    roll: TiltCurve {
        zero: 90.,
        linear: 120.,
    },
};

impl TiltCurve {
    /// `RemapAngleRange`: nothing below `zero`, a smooth rise to `linear`, the angle itself above.
    pub fn apply(self, degrees: f32) -> f32 {
        let angle = (degrees + 180.).rem_euclid(360.) - 180.;
        let size = angle.abs();
        if size < self.zero {
            0.
        } else if size <= self.linear {
            let part = (size - self.zero) / (self.linear - self.zero);
            (part * part * (3. - 2. * part) * self.linear).copysign(angle)
        } else {
            angle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_tilts_do_not_reach_the_eyes() {
        let pitch = AIRBOAT.pitch;
        assert_eq!(pitch.apply(20.), 0.);
        assert_eq!(pitch.apply(-24.9), 0.);
        assert!((pitch.apply(60.) - 60.).abs() < 1e-3);
        assert_eq!(pitch.apply(-75.), -75.);
        assert_eq!(pitch.apply(355.), 0., "the short way round");
        let middle = pitch.apply(42.5);
        assert!((middle - 30.).abs() < 1e-3, "{middle}");
        assert!((pitch.apply(-42.5) + 30.).abs() < 1e-3);
    }
}
