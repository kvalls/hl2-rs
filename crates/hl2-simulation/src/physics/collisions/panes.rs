//! A rotating body can strike a pane again without losing contact with it. Only brush
//! damage consumes this second response. Resting pairs stay silent for all other systems.
use super::{angular_motion, Object, Physics, PhysicsCollision, PreStep, SCALE};
use glam::Vec3;
use rapier3d::prelude::{ColliderHandle, RigidBodyHandle};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(in crate::physics) struct PaneContacts {
    pub(in crate::physics) fixed: HashSet<usize>,
    first: Vec<(PhysicsCollision, usize)>,
    strikes: Vec<PhysicsCollision>,
}

/// One response per pair. Require the previous point to be separating and a different
/// one to be both approaching and loaded. Tangential motion alone cannot qualify.
fn new_corner(
    previous: Vec3,
    closing: impl Fn(Vec3) -> f32,
    points: impl Iterator<Item = (f32, Vec3)>,
) -> Option<(Vec3, f32)> {
    if closing(previous) >= 0. {
        return None;
    }
    points
        .filter(|&(load, point)| load > 0. && closing(point) > 0.)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| (p, closing(p)))
}

impl Physics {
    pub(crate) fn pane_strikes(&self) -> &[PhysicsCollision] {
        &self.panes.strikes
    }

    /// Points on the requested side of this pair at its current transform.
    fn pane_points(
        &self,
        side: ColliderHandle,
        partner: ColliderHandle,
    ) -> impl Iterator<Item = (f32, Vec3)> + '_ {
        let pair = self
            .narrow
            .contact_pair(side, partner)
            .filter(|p| p.has_any_active_contact());
        pair.into_iter().flat_map(move |pair| {
            let first = pair.collider1 == side;
            let pose = self.colliders[side].position();
            pair.manifolds()
                .iter()
                .flat_map(|m| &m.points)
                .map(move |p| {
                    (
                        p.data.impulse,
                        pose * if first { p.local_p1 } else { p.local_p2 },
                    )
                })
        })
    }

    /// Check only a fresh contact's next step. A new piece of the same object already
    /// generated a normal event if the object pair is in `seen`.
    pub(super) fn resolve_panes(
        &mut self,
        fresh: &[PhysicsCollision],
        before: &HashMap<RigidBodyHandle, PreStep>,
        dt: f32,
        seen: &HashSet<(Object, Object)>,
    ) {
        self.panes.strikes.clear();
        let mut first = std::mem::take(&mut self.panes.first);
        for (mut event, pane) in first.drain(..) {
            let other = 1 - pane;
            let [Some(a), Some(b)] = event.colliders.map(|c| self.object(c)) else {
                continue;
            };
            if seen.contains(&(a, b)) || seen.contains(&(b, a)) {
                continue;
            }
            let Object::Body(handle) = [a, b][other] else {
                continue;
            };
            let Some(&(velocity, spin, center)) = before.get(&handle) else {
                continue;
            };
            let into = if pane == 0 {
                -event.normal
            } else {
                event.normal
            };
            if velocity.dot(into) <= 0. {
                continue;
            }
            let closing = |point: Vec3| (velocity + spin.cross(point - center)).dot(into);
            // Rapier solves at the start of the step. Use the pane point, since
            // the rotating body's transform has already advanced.
            let points = self.pane_points(event.colliders[pane], event.colliders[other]);
            let Some((point, speed)) = new_corner(event.position * SCALE, closing, points) else {
                continue;
            };
            let body = &self.bodies[handle];
            // Rapier may retain a separating contact's old impulse. Bound the new
            // normal response by what the body actually gained, excluding gravity.
            let gained = (velocity + super::gravity_step(body, dt) - body.linvel()).dot(into);
            if gained <= 0. {
                continue;
            }
            // All points share the same pair impulse. Apply it once, capped by the new
            // closing speed, and use only this step's speed loss in the damage table.
            event.position = point / SCALE;
            event.origins[pane] = event.position;
            event.origins[other] = body.position().translation / SCALE;
            event.speed = speed / SCALE;
            event.delta_time = dt;
            event.masses[other] = body.mass();
            event.angular[other] = angular_motion(body, &spin);
            self.resolve_event(&mut event, [a, b], before, dt);
            let change = event.pre_velocities[other] - event.post_velocities[other];
            let normal = change.dot(into);
            if normal <= 0. {
                continue;
            }
            if normal > gained / SCALE {
                event.post_velocities[other] =
                    event.pre_velocities[other] - change * (gained / SCALE / normal);
            }
            self.panes.strikes.push(event);
        }
        // The general event may have selected an unloaded point. Track the loaded
        // corner without changing the original event for any other consumer.
        if !self.panes.fixed.is_empty() {
            for event in fresh {
                let Some(pane) = event
                    .entities
                    .iter()
                    .position(|id| id.is_some_and(|id| self.panes.fixed.contains(&id)))
                else {
                    continue;
                };
                // Follow a single loaded corner, including coincident solver points.
                // A flat landing distributes support over several different points.
                let points = self.pane_points(event.colliders[1 - pane], event.colliders[pane]);
                let mut loaded = points.filter(|p| p.0 > 0.).map(|p| p.1);
                let Some(position) = loaded.next() else {
                    continue;
                };
                if loaded.all(|p| p == position) {
                    let mut contact = event.clone();
                    contact.position = position / SCALE;
                    first.push((contact, pane));
                }
            }
        }
        self.panes.first = first;
    }
}

#[cfg(test)]
mod tests {
    use super::new_corner;
    use glam::Vec3;

    #[test]
    fn only_a_loaded_closing_corner_can_replace_a_separating_one() {
        let previous = Vec3::NEG_X;
        let samples = [
            (3., previous),
            (0., Vec3::X * 4.),
            (1., Vec3::X),
            (2., Vec3::X * 2.),
        ];
        let check =
            |v: f32, spin: f32| new_corner(previous, |p| v + spin * p.x, samples.into_iter());
        assert_eq!(check(0., 0.), None);
        assert_eq!(check(1., 0.), None);
        assert_eq!(check(-3., 1.), None);
        assert_eq!(check(0., 1.), Some((Vec3::X * 2., 2.)));
    }
}
