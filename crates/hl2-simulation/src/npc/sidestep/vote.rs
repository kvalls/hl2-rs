//! Which direction a walker takes: its waypoint speaks for the directions toward it, whatever
//! stands around it speaks against those it lies in, and the best one wins (Source SDK
//! `game/server/ai_movesolver.cpp`).

/// The directions that are weighed, and the degrees between two of them.
const COUNT: usize = 120;
const APART: f32 = 360. / COUNT as f32;
/// What a direction half a turn away from the wanted one loses.
const LOSS: f32 = 0.05;
/// The part of it that the left side loses when somebody is in the way.
const LEFT_SHARE: f32 = 0.9;

/// A weight for every direction of an arc. In degrees, growing to the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Arc {
    pub center: f32,
    pub span: f32,
    pub weight: f32,
}

impl Arc {
    /// Its rightmost direction, and how many more follow to the left.
    fn directions(self) -> (usize, usize) {
        let right = (self.center - self.span * 0.5).rem_euclid(360.);
        ((right / APART) as usize, (self.span / APART) as usize)
    }
}

/// The best direction for someone who wishes to go to the center of `wish`; None when everything
/// in that arc has as much against it as for it. `left`: rather to the left than to the right.
pub(super) fn best(wish: Arc, left: bool, against: &[Arc]) -> Option<f32> {
    let mut weights = [0f32; COUNT];
    for arc in against {
        let (first, more) = arc.directions();
        for at in first..=first + more {
            weights[at % COUNT] += arc.weight;
        }
    }
    let (first, more) = wish.directions();
    let middle = (wish.span * 0.5 / APART).round();
    for i in 0..=more {
        let off = i as f32 - middle;
        let share = if left && off > 0. { LEFT_SHARE } else { 1. };
        let loss = LOSS * share * off.abs() * APART / 180.;
        weights[(first + i) % COUNT] += wish.weight * (1. - loss);
    }
    let mut best = (None, 0.);
    for (at, &weight) in weights.iter().enumerate() {
        if weight > best.1 {
            best = (Some(at), weight);
        }
    }
    let yaw = best.0? as f32 * APART;
    let wanted = wish.center.rem_euclid(360.);
    let exact = wanted > yaw && wanted <= yaw + APART;
    Some(if exact { wanted } else { yaw })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(center: f32, span: f32, weight: f32) -> Arc {
        Arc {
            center,
            span,
            weight,
        }
    }

    #[test]
    fn a_free_way_is_taken_exactly() {
        for yaw in [0., 1., 88.5, 180., 271.25, 359.] {
            assert_eq!(best(arc(yaw, 270., 1.), false, &[]), Some(yaw));
        }
        assert_eq!(best(arc(-90., 270., 1.), false, &[]), Some(270.));
    }

    #[test]
    fn what_stands_there_turns_the_way_just_past_its_edge() {
        // Two directions are as near on both sides: the left one, when somebody is in the way.
        let there = [arc(0., 60., -0.25)];
        assert_eq!(best(arc(0., 270., 1.), true, &there), Some(33.));
        // Off to one side, the nearer edge: 350 degrees, in the direction that begins at 348.
        let there = [arc(20., 60., -0.25)];
        assert_eq!(best(arc(0., 270., 1.), true, &there), Some(345.));
        // Everything around: the way on is as bad as any other.
        let around = [arc(0., 340., -0.25)];
        assert_eq!(best(arc(10., 270., 1.), false, &around), Some(10.));
    }

    #[test]
    fn a_direction_nobody_looked_at_is_never_taken() {
        let unknown = arc(0., 355., -1.);
        assert_eq!(best(arc(0., 270., 1.), false, &[unknown]), None);
        // One gap to the left, from 65 to 95 degrees.
        let gap = [arc(-100., 330., -1.)];
        assert_eq!(best(arc(0., 270., 1.), false, &gap), Some(66.));
    }
}
