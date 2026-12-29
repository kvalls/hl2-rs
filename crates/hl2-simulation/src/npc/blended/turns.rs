//! Where the blended motor turns the body along the path (Source SDK `ai_blended_movement.cpp`
//! CAI_BlendedMotor::BuildTurnScript and GetMoveScriptYaw; retail server.dll has the same rules).
//! The body faces the leg it walks, is already 80% through each corner's turn when it gets there
//! and arrives facing the arrival direction, as far as 150 degrees a second allow. On a leg too
//! short for both turns it goes straight from one facing to the next.
use super::{leg_time, Node, Plan};
use crate::ai::host::angle_diff;
use glam::Vec2;

/// YAWSPEED: degrees a second the turns are planned with.
const PLANNED_SPEED: f32 = 150.;
/// The share of a corner's turn done when the actor reaches it.
const CORNER_SHARE: f32 = 0.8;
/// Turns shorter than this (seconds) count as done.
const DONE: f32 = 0.01;
/// The share of a leg its turns may take before the leg's own direction is given up.
const LEG_SHARE: f32 = 0.8;

/// The first place ahead with a facing of its own.
#[derive(Clone, Copy)]
struct Corner {
    at: Vec2,
    /// Seconds from here.
    time: f32,
    yaw: f32,
}

fn yaw_of(direction: Vec2) -> f32 {
    direction.y.atan2(direction.x).to_degrees()
}

/// `from` turned toward `to` by at most `limit` degrees.
fn approach(to: f32, from: f32, limit: f32) -> f32 {
    from + angle_diff(to, from).clamp(-limit, limit)
}

/// The yaw the body turns to over the next `dt`.
pub(super) fn facing(nodes: &mut [Node], plan: &Plan, dt: f32) -> Option<f32> {
    let next = next_corner(nodes, plan)?;
    let leg = (next.at - nodes[0].at).normalize_or_zero();
    (leg != Vec2::ZERO).then(|| yaw_after(plan.body, yaw_of(leg), next, dt))
}

/// Walks the script's waypoints from the goal back: a facing gives way to the one after it when
/// the time between them is too short for the turn.
fn next_corner(nodes: &mut [Node], plan: &Plan) -> Option<Corner> {
    let mut time: f32 = (0..nodes.len() - 1).map(|i| leg_time(nodes, i)).sum();
    let mut next: Option<Corner> = None;
    for i in (1..nodes.len()).rev() {
        let at = nodes[i].at;
        if nodes[i].waypoint {
            let before = nodes[..i].iter().rev().find(|n| n.waypoint);
            let into = at - before.unwrap_or(&nodes[0]).at;
            let corner = match next {
                None => Some(plan.arrival.unwrap_or_else(|| yaw_of(into))),
                Some(next) => {
                    let (into, out) = (yaw_of(into), yaw_of(next.at - at));
                    let turn = angle_diff(out, into);
                    let limit = PLANNED_SPEED * (next.time - time);
                    (turn.abs() > 0.1)
                        .then(|| approach(into + turn * CORNER_SHARE, next.yaw, limit))
                }
            };
            next = corner.map(|yaw| Corner { at, time, yaw }).or(next);
        }
        time -= leg_time(nodes, i - 1);
    }
    next
}

/// The script's yaw after `dt` between the body's yaw here and the next facing, by way of the
/// leg's own direction when there is time for it.
fn yaw_after(body: f32, leg: f32, next: Corner, dt: f32) -> f32 {
    let (into, out) = (angle_diff(leg, body), angle_diff(next.yaw, leg));
    let (turn_in, turn_out) = (into.abs() / PLANNED_SPEED, out.abs() / PLANNED_SPEED);
    let long = LEG_SHARE * next.time;
    let share = |time: f32| if dt < time { dt / time } else { 1. };
    if turn_in < DONE && turn_out <= long {
        let left = dt - (next.time - turn_out);
        return if left > 0. {
            leg + out * (left / turn_out).min(1.)
        } else {
            leg
        };
    }
    if turn_in >= DONE && turn_out < DONE && turn_in <= long {
        return body + into * share(turn_in);
    }
    if turn_in >= DONE && turn_out >= DONE && turn_in + turn_out < long {
        // The turn out is entered at its own length from the start of the leg, not from its
        // end (the SDK's BuildInsertNode call; retail too): a shorter one hurries the turn in.
        return body + into * share(turn_in.min(turn_out));
    }
    body + angle_diff(next.yaw, body) * share(next.time)
}

#[cfg(test)]
mod tests {
    use super::super::{step, Plan, Step};
    use glam::{Vec2, Vec3};

    fn plan<'a>(waypoints: &'a [Vec3], body: f32, arrival: Option<f32>) -> Plan<'a> {
        Plan {
            feet: Vec3::ZERO,
            heading: Vec2::X,
            speed: 80.,
            waypoints,
            ideal: 80.,
            share: 1.,
            accel: 130.,
            arrival_distance: 0.,
            obstruction: None,
            aside: None,
            body,
            arrival,
        }
    }

    fn facing(plan: &Plan) -> f32 {
        let Step { facing, .. } = step(plan, 0.1);
        facing.unwrap()
    }

    #[test]
    fn a_walk_that_starts_turned_away_turns_at_150_degrees_a_second() {
        let straight = [Vec3::X * 400.];
        assert!((facing(&plan(&straight, 165., None)) - 150.).abs() < 0.01);
        assert!((facing(&plan(&straight, -90., None)) + 75.).abs() < 0.01);
        assert_eq!(facing(&plan(&straight, 0., None)), 0.);
    }

    #[test]
    fn a_corner_is_turned_into_before_it_is_reached() {
        let corner = |d: f32| [Vec3::X * d, Vec3::new(d, 400., 0.)];
        // Far from it the body faces the leg; close to it, it turns toward 80% of the corner.
        assert_eq!(facing(&plan(&corner(400.), 0., None)), 0.);
        let near = facing(&plan(&corner(10.), 0., None));
        assert!(near > 5. && near < 72., "{near}");
    }

    #[test]
    fn the_arrival_direction_is_faced_on_arrival() {
        let goal = [Vec3::X * 400.];
        assert_eq!(facing(&plan(&goal, 0., Some(180.))), 0.);
        // 30 units short there is no time to face the leg first.
        let end = [Vec3::X * 30.];
        assert!(facing(&plan(&end, 0., Some(90.))) > 5.);
    }

    #[test]
    fn a_short_turn_out_hurries_the_turn_in() {
        let goal = [Vec3::X * 400.];
        // 90 degrees in, 15 degrees (0.1 s) out: the script faces the leg after 0.1 s.
        assert!(facing(&plan(&goal, 90., Some(15.))).abs() < 0.01);
    }
}
