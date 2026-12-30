//! What one impact does at one contact point, as the retail game's physics works it out: many
//! small impulses against the point's velocity while it still closes, then one along the normal
//! that throws it back.

use glam::{Mat3, Vec3};

/// The share of the closing speed that one small impulse takes, and how many there are at most.
const SHARE: f32 = 0.1;
const MOST: u32 = 100;
/// How much faster (m/s) it leaves by when it was hit before in the same moment.
const AGAIN: f32 = 0.01;
/// Nothing leaves slower than this (m/s; 0.6 units/s).
pub const LEAVES: f32 = 0.015_2;
/// What something that never moves counts as (kg).
const FIXED_MASS: f32 = 100_000.;

/// Where two objects touch, as an impact sees it.
#[derive(Clone, Copy, Debug)]
pub struct Point {
    /// Unit vector from the second object to the first.
    pub normal: Vec3,
    /// The velocity each object's side of the point gains per impulse on it (1/kg).
    pub gives: [Mat3; 2],
    pub friction: f32,
    pub elasticity: f32,
}

impl Point {
    /// The impulse (kg m/s) on the first object when its side of the point moves with `velocity`
    /// (m/s) against the second's. `again`: how often it was hit before in this moment.
    pub fn impulse(&self, velocity: Vec3, again: u32) -> Vec3 {
        let normal = self.normal;
        let gives = self.gives[0] + self.gives[1];
        let closing = -velocity.dot(normal);
        let (mut impulse, mut velocity) = (Vec3::ZERO, velocity);
        if closing > 0. {
            let steepest = self.friction.clamp(0., 1.) * (1. + self.springs(0).sqrt());
            let (sine, cosine) = steepest.atan().sin_cos();
            let mass = |gives: Mat3| {
                let gives = (gives * normal).length();
                (FIXED_MASS).min(if gives > 0. {
                    gives.recip()
                } else {
                    FIXED_MASS
                })
            };
            let [a, b] = self.gives.map(mass);
            let small = SHARE * 2. * a * b / (a + b) * closing;
            for _ in 0..MOST {
                if velocity.dot(normal) >= 0. {
                    break;
                }
                let along = velocity.normalize();
                let slips = along.dot(normal) > -cosine;
                let push = if slips {
                    normal * cosine
                        - along.reject_from_normalized(normal).normalize_or_zero() * sine
                } else {
                    -along
                };
                impulse += push * small;
                velocity += gives * push * small;
            }
        }
        let back = self.springs(again).sqrt() * closing.max(0.) + AGAIN * (again as f32).sqrt();
        let missing = back.max(LEAVES) - velocity.dot(normal);
        impulse + normal * (missing.max(0.) / normal.dot(gives * normal))
    }

    /// The pair's elasticity, which grows each time the same point is hit again.
    fn springs(&self, again: u32) -> f32 {
        1. - (1. - self.elasticity.clamp(0., 1.)) / (1. + 0.5 * again as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first two hits of a television thrown through a window in the retail game: how a push
    /// moves its corner, how fast that came and the impulse it got.
    const HITS: [([f32; 9], [f32; 3], [f32; 3]); 2] = [
        (
            [
                0.33767, 0.05631, 0.09490, 0.05631, 0.31792, -0.19052, 0.09490, -0.19052, 0.28442,
            ],
            [-0.34193, -6.55225, -3.91645],
            [-2.32096, 32.48937, 14.22674],
        ),
        (
            [
                0.17878, 0.13538, -0.00006, 0.13538, 0.23788, 0.04784, -0.00006, 0.04784, 0.36321,
            ],
            [1.28643, -3.04957, -5.76157],
            [-2.57272, 14.96074, 5.77419],
        ),
    ];

    fn point(gives: Mat3, friction: f32, elasticity: f32) -> Point {
        Point {
            normal: Vec3::Y,
            gives: [gives, Mat3::ZERO],
            friction,
            elasticity,
        }
    }

    #[test]
    fn a_television_on_glass_gets_the_impulses_of_the_retail_game() {
        for (gives, velocity, wanted) in HITS {
            // Plastic housing on glass: 0.1 * 0.2 and 0.8 * 0.5.
            let point = point(Mat3::from_cols_array(&gives), 0.4, 0.02);
            let impulse = point.impulse(velocity.into(), 0);
            let missed = impulse.distance(wanted.into());
            assert!(missed < 0.05, "{impulse} instead of {wanted:?}");
        }
    }

    #[test]
    fn it_leaves_by_the_root_of_the_elasticity_and_a_little_faster_each_time() {
        let can = point(Mat3::IDENTITY / 2., 0.5, 0.198);
        let leaves = |velocity: Vec3, again| velocity.y + can.impulse(velocity, again).y / 2.;
        assert!((leaves(Vec3::NEG_Y * 4., 0) - 0.198f32.sqrt() * 4.).abs() < 1e-3);
        assert!(leaves(Vec3::NEG_Y * 4., 1) > leaves(Vec3::NEG_Y * 4., 0) + 0.5);
        // What barely closes or leaves already only gets out of the way.
        assert!((leaves(Vec3::NEG_Y * 1e-4, 0) - LEAVES).abs() < 1e-4);
        assert!((leaves(Vec3::Y * 0.01, 0) - LEAVES).abs() < 1e-4);
        assert_eq!(can.impulse(Vec3::Y, 0), Vec3::ZERO);
    }

    #[test]
    fn two_objects_share_what_one_and_a_wall_do_not() {
        let mut both = point(Mat3::IDENTITY, 0., 1.);
        both.gives[1] = Mat3::IDENTITY;
        assert!((both.impulse(Vec3::NEG_Y * 2., 0).y - 2.).abs() < 1e-3);
        both.gives[1] = Mat3::ZERO;
        assert!((both.impulse(Vec3::NEG_Y * 2., 0).y - 4.).abs() < 1e-3);
    }

    #[test]
    fn friction_acts_only_while_it_closes() {
        let flat = point(Mat3::IDENTITY, 0.5, 0.);
        let impulse = flat.impulse(Vec3::new(5., -1., 0.), 0);
        assert!((impulse.x / impulse.y + 0.5).abs() < 0.03, "{impulse}");
        // Twice the friction while it closes (eight small impulses at 45 degrees), and none in
        // the rebound that doubles the push back.
        let bouncy = Point {
            elasticity: 1.,
            ..flat
        }
        .impulse(Vec3::new(5., -1., 0.), 0);
        let wanted = Vec3::new(-8. * 0.2 * 0.5f32.sqrt(), 2., 0.);
        assert!(bouncy.distance(wanted) < 0.01, "{bouncy}");
    }
}
