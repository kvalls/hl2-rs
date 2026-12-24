//! What a move constraint does to the player's speed (Source SDK shared/gamemovement.cpp
//! ComputeConstraintSpeedFactor).

use glam::Vec3;

/// A ring around a point: in its outer `width` a player who walks away from the center slows
/// down, to `factor` of their speed at `radius`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leash {
    pub center: Vec3,
    pub radius: f32,
    pub width: f32,
    pub factor: f32,
}

impl Leash {
    /// The part of their top speed that a player at `feet` has toward `wish`.
    pub fn speed_factor(&self, feet: Vec3, wish: Vec3) -> f32 {
        let out = feet - self.center;
        let into_ring = out.length() - (self.radius - self.width);
        let inside = into_ring > 0. && into_ring < self.width;
        if self.radius == 0. || !inside || out.dot(wish) < 0. {
            return 1.;
        }
        1. + (self.factor - 1.) * into_ring / self.width
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_slows_only_who_walks_out_of_it() {
        let leash = Leash {
            center: Vec3::ZERO,
            radius: 260.,
            width: 64.,
            factor: 0.1,
        };
        let at = |x: f32, wish: Vec3| leash.speed_factor(Vec3::X * x, wish);
        assert_eq!(at(100., Vec3::X), 1.);
        assert_eq!(at(228., Vec3::NEG_X), 1.);
        assert!((at(228., Vec3::X) - 0.55).abs() < 1e-5);
        assert!((at(259.99, Vec3::X) - 0.1).abs() < 1e-3);
        assert_eq!(at(270., Vec3::X), 1.);
    }
}
