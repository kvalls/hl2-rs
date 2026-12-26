//! The quaternion products of bone blending (mathlib and bone_setup of the Source SDK).

use glam::{Quat, Vec3, Vec4};

/// mathlib QuaternionAlign: choose the sign of `q` nearest `p`.
pub fn quaternion_align(p: Quat, q: Quat) -> Quat {
    let a = (Vec4::from(p) - Vec4::from(q)).length_squared();
    let b = (Vec4::from(p) + Vec4::from(q)).length_squared();
    if a > b {
        -q
    } else {
        q
    }
}
/// mathlib QuaternionMult: aligned Hamilton product `p * q`.
pub fn quaternion_mult(p: Quat, q: Quat) -> Quat {
    p * quaternion_align(p, q)
}
/// mathlib QuaternionScale: scale the rotation angle by `t`, keeping the sign of w.
pub fn quaternion_scale(p: Quat, t: f32) -> Quat {
    let sinom = Vec3::new(p.x, p.y, p.z).length().min(1.);
    let sinsom = (sinom.asin() * t).sin();
    let scale = sinsom / (sinom + f32::EPSILON);
    let w = (1. - sinsom * sinsom).max(0.).sqrt();
    Quat::from_xyzw(
        p.x * scale,
        p.y * scale,
        p.z * scale,
        if p.w < 0. { -w } else { w },
    )
}
/// bone_setup QuaternionSM: `(s * p) * q`, normalized.
pub fn quaternion_sm(s: f32, p: Quat, q: Quat) -> Quat {
    quaternion_mult(quaternion_scale(p, s), q).normalize()
}
/// bone_setup QuaternionMA: `p * (s * q)`, normalized.
pub fn quaternion_ma(p: Quat, s: f32, q: Quat) -> Quat {
    quaternion_mult(p, quaternion_scale(q, s)).normalize()
}
