//! Smooth noise for the operators that ask for it ("... noise coordinate scale"): neighbours in
//! space or time get neighbouring values. The particle library's own table is not in the SDK, so
//! the numbers differ from the original's; how fast they change does not.
use super::{lerp, smooth};
use glam::Vec3;
use source_assets::pcf::Operator;

fn corner(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 23) as f32 - 1.
}

/// Noise between -1 and 1.
pub(super) fn noise(at: Vec3) -> f32 {
    let cell = at.floor();
    let part = (at - cell).to_array().map(smooth);
    let [x, y, z] = cell.to_array().map(|v| v as i32);
    let along = |dy: i32, dz: i32| {
        let [y, z] = [y.wrapping_add(dy), z.wrapping_add(dz)];
        lerp(corner(x, y, z), corner(x.wrapping_add(1), y, z), part[0])
    };
    lerp(
        lerp(along(0, 0), along(1, 0), part[1]),
        lerp(along(0, 1), along(1, 1), part[1]),
        part[2],
    )
}

/// Where an initializer reads its noise for a particle at `at`, made at `t`.
pub(super) fn coordinate(op: &Operator, at: Vec3, t: f32) -> Vec3 {
    let get = |name: &str, default: f32| op.float(name).unwrap_or(default);
    let offset = op.vector("spatial coordinate offset").unwrap_or_default();
    let time = (t + get("time coordinate offset", 0.)) * get("time noise coordinate scale", 0.1)
        + t * get("world time noise coordinate scale", 0.);
    (at + offset) * get("spatial noise coordinate scale", 0.1) + time
}

/// A noise value as a part of an output range: its size alone, or one less that, where asked.
pub(super) fn share(value: f32, absolute: bool, invert: bool) -> f32 {
    match (absolute, invert) {
        (false, _) => value * 0.5 + 0.5,
        (true, false) => value.abs(),
        (true, true) => 1. - value.abs(),
    }
}

/// The part of its output range an initializer gives a particle at `at`, made at `t`.
pub(super) fn draw(op: &Operator, at: Vec3, t: f32) -> f32 {
    let on = |name: &str| op.int(name).unwrap_or(0) != 0;
    share(
        noise(coordinate(op, at, t)),
        on("absolute value"),
        on("invert absolute value"),
    )
}

/// The same for each axis on its own.
pub(super) fn draw_vector(op: &Operator, at: Vec3, t: f32) -> Vec3 {
    let at = coordinate(op, at, t);
    let axes = |name: &str| op.vector(name).unwrap_or_default().to_array();
    let (absolute, invert) = (axes("Absolute Value"), axes("Invert Abs Value"));
    // Far apart in the noise, so that the axes do not move together.
    let apart = [0., 171.5, 913.25];
    Vec3::from_array(std::array::from_fn(|i| {
        share(noise(at + apart[i]), absolute[i] != 0., invert[i] != 0.)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_smooth_spread_and_repeats() {
        let at = |i: usize| Vec3::splat(i as f32 * 0.01);
        let values: Vec<f32> = (0..20_000).map(|i| noise(at(i))).collect();
        assert!(values.iter().all(|v| (-1. ..=1.).contains(v)));
        assert!(values.windows(2).all(|w| (w[0] - w[1]).abs() < 0.1));
        assert!(values.iter().any(|v| *v > 0.5) && values.iter().any(|v| *v < -0.5));
        assert_eq!(noise(at(77)), noise(at(77)));
        assert_eq!(share(-0.4, true, false), 0.4);
        assert_eq!(share(-0.4, true, true), 0.6);
        assert_eq!(share(-1., false, true), 0.);
    }
}
