//! Source stereo-speaker panning law (near/far ear levels + overhead blend + near-head centering).
use glam::Vec3;

/// SDK ATTN_TO_SNDLVL applied to the entity or script attenuation.
pub(crate) fn level_from_attenuation(attenuation: f32) -> f32 {
    if attenuation == 0. {
        0.
    } else {
        (50. + 20. / attenuation).trunc()
    }
}

const PAN_RATIOS: &[(f32, f32)] = &[
    (0.0, 1.0),
    (3.0, 1.05),
    (6.0, 1.17),
    (9.0, 1.31),
    (12.0, 1.50),
    (15.0, 1.69),
    (21.0, 2.26),
    (24.0, 2.74),
    (27.0, 3.32),
    (30.0, 3.85),
    (33.0, 5.0),
    (36.0, 7.7),
    (39.0, 10.4),
];
/// Azimuth (degrees off view axis) at which the far ear drops to zero.
const PAN_HARD: f32 = 44.0;
const OVERHEAD_LEVEL: f32 = 0.90;
/// Sounds within 16 Source units (~head width) smoothly blend toward center.
const NEAR_PAN_UNITS: f32 = 16.0;

fn far_share(deg: f32) -> f32 {
    let deg = deg.abs();
    if deg >= PAN_HARD {
        return 0.0;
    }
    let last = PAN_RATIOS[PAN_RATIOS.len() - 1];
    if deg >= last.0 {
        return (1.0 / last.1) * (PAN_HARD - deg) / (PAN_HARD - last.0);
    }
    let i = PAN_RATIOS.iter().rposition(|(a, _)| *a <= deg).unwrap_or(0);
    let (a0, r0) = PAN_RATIOS[i];
    let (a1, r1) = PAN_RATIOS[i + 1];
    1.0 / (r0 + (r1 - r0) * (deg - a0) / (a1 - a0))
}

fn near_level(deg: f32) -> f32 {
    let deg = deg.abs().min(180.0);
    if deg <= 90.0 {
        0.64 + 0.36 * deg / 90.0
    } else {
        1.0 - 0.52 * (deg - 90.0) / 90.0
    }
}

/// Stereo `[left, right]` pan multipliers for a world-space sound at `origin` relative to
/// a listener at `listener` with orthonormal basis (`forward`, `right`, `up`).
pub fn speaker_pan(listener: Vec3, forward: Vec3, right: Vec3, up: Vec3, origin: Vec3) -> [f32; 2] {
    let to = origin - listener;
    let d = to.length();
    if d < 1e-4 {
        return [1.0, 1.0];
    }
    let dir = to / d;
    let left_dot = -dir.dot(right);
    let fwd_dot = dir.dot(forward);
    let up_dot = dir.dot(up).abs();
    let horizontal = left_dot.hypot(fwd_dot);
    let azimuth = left_dot.atan2(fwd_dot).to_degrees();
    let folded = if azimuth.abs() > 90.0 {
        180.0 - azimuth.abs()
    } else {
        azimuth.abs()
    };
    let near = near_level(azimuth);
    let far = near * far_share(folded);
    let w = if horizontal < 1e-6 {
        1.0
    } else {
        ((up_dot - std::f32::consts::FRAC_1_SQRT_2) / (1.0 - std::f32::consts::FRAC_1_SQRT_2))
            .clamp(0.0, 1.0)
    };
    let near = near + (OVERHEAD_LEVEL - near) * w;
    let far = far + (OVERHEAD_LEVEL - far) * w;
    let (pl, pr) = if azimuth >= 0.0 {
        (near, far)
    } else {
        (far, near)
    };
    let near_blend = (d / NEAR_PAN_UNITS).clamp(0.0, 1.0);
    let center = 0.5 * (pl + pr);
    [
        center + (pl - center) * near_blend,
        center + (pr - center) * near_blend,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pan(offset: Vec3) -> [f32; 2] {
        speaker_pan(Vec3::ZERO, Vec3::X, Vec3::NEG_Y, Vec3::Z, offset)
    }

    fn close(got: [f32; 2], want: [f32; 2]) -> bool {
        (got[0] - want[0]).abs() < 1e-3 && (got[1] - want[1]).abs() < 1e-3
    }

    #[test]
    fn speaker_pan_matches_cardinals_overhead_and_near_centering() {
        assert!(close(pan(Vec3::new(100., 0., 0.)), [0.64, 0.64]));
        assert!(close(pan(Vec3::new(0., 100., 0.)), [1.0, 0.0]));
        assert!(close(pan(Vec3::new(0., -100., 0.)), [0.0, 1.0]));
        assert!(close(pan(Vec3::new(-100., 0., 0.)), [0.48, 0.48]));
        assert!(close(pan(Vec3::new(0., 0., 100.)), [0.90, 0.90]));
        // Very close to listener blends toward center, symmetric across Y.
        let left = pan(Vec3::new(0., 8., 0.));
        let right = pan(Vec3::new(0., -8., 0.));
        assert!(close(left, [0.75, 0.25]));
        assert!(close(right, [0.25, 0.75]));
    }
}
