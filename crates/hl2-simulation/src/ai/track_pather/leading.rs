//! Keeping ahead of an enemy along the path, or behind him (CAI_TrackPather's leading): the point
//! wanted is a distance along the path from the point nearest to him.

use super::{Paths, TrackPather, View};
use glam::Vec3;
use serde::Serialize;

/// Where an enemy is beside the path.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Beside {
    /// The node after the path's point nearest to him.
    pub node: usize,
    pub point: Vec3,
    /// The way of the path there, from a node to the next.
    pub direction: Vec3,
    /// How far off the path he is, positive on its right.
    pub off: f32,
}

/// The right of a direction, in the plane.
fn across(direction: Vec3) -> Vec3 {
    direction.cross(Vec3::Z)
}

fn flat_distance(a: Vec3, b: Vec3) -> f32 {
    (a - b).truncate().length()
}

impl Paths {
    /// ComputePathDirection: the way of the path into a node.
    fn direction(&self, id: usize) -> Vec3 {
        let Some(node) = self.node(id) else {
            return Vec3::X;
        };
        let way = match (node.previous, node.next) {
            (Some(previous), _) => node.origin - self.at(previous),
            (None, Some(next)) => self.at(next) - node.origin,
            (None, None) => Vec3::X,
        };
        way.normalize_or_zero()
    }

    /// FindClosestPointOnPath: nearest in the plane, and of equals the nearest in height.
    pub fn beside(&self, from: usize, at: Vec3) -> Option<Beside> {
        let mut best: Option<(f32, f32, usize, Vec3, Vec3)> = None;
        for forward in [false, true] {
            for node in self.walk(from, forward) {
                let Some(next) = self.step(node, forward) else {
                    break;
                };
                let (start, end) = (self.at(node), self.at(next));
                let way = end - start;
                let along = (at - start).dot(way) / way.length_squared().max(1e-5);
                let point = start + way * along.clamp(0., 1.);
                let flat = (point - at).truncate().length_squared();
                let far = flat + (point.z - at.z).powi(2);
                if best.is_some_and(|(f, d, ..)| flat > f || flat == f && far >= d) {
                    continue;
                }
                let (after, way) = if forward { (next, way) } else { (node, -way) };
                best = Some((flat, far, after, point, way));
            }
        }
        best.map(|(_, _, node, point, way)| {
            let direction = way.normalize_or_zero();
            let delta = (at - point).reject_from(direction);
            let side = across(direction).truncate().dot(delta.truncate());
            let off = delta.truncate().length();
            Beside {
                node,
                point,
                direction,
                off: if side < 0. { -off } else { off },
            }
        })
    }

    /// ComputeLeadingPointAlongPath: the point `distance` on from one before `first` (behind it
    /// when negative), and the node after it.
    fn along(&self, from: Vec3, first: usize, distance: f32) -> Option<(usize, Vec3)> {
        let forward = distance > 0.;
        let mut left = distance.abs();
        let before = self.node(first).and_then(|n| n.previous);
        let mut node = if forward {
            first
        } else {
            before.unwrap_or(first)
        };
        let after = |node: usize| {
            if forward {
                Some(node)
            } else {
                self.node(node)?.next
            }
        };
        let mut at = from;
        // A path that ends where it began runs out of distance, not of nodes.
        for _ in 0..1024 {
            self.valid(Some(node))?;
            let way = self.at(node) - at;
            let length = way.length();
            if length > left {
                return Some((after(node)?, at + way * (left / length)));
            }
            left -= length;
            at = self.at(node);
            match self.step(node, forward) {
                Some(next) => node = next,
                None => return Some((after(node)?, at)),
            }
        }
        None
    }
}

impl TrackPather {
    pub fn is_leading(&self) -> bool {
        self.leading && !self.forced
    }

    /// EnableLeading.
    pub fn lead(&mut self, on: bool, paths: &Paths) {
        let was = std::mem::replace(&mut self.leading, on);
        if on {
            self.patrolling = false;
        } else if let Some(current) = self.current.filter(|_| was) {
            // The point ahead of him is of no use now.
            self.desired = paths.at(current);
        }
    }

    /// Moving back, the node before another (AdjustForMovementDirection).
    fn adjusted(&self, paths: &Paths, node: usize) -> usize {
        if self.forward {
            return node;
        }
        paths.step(node, false).unwrap_or(node)
    }

    /// UpdateTargetPositionLeading.
    pub(super) fn lead_dest(&mut self, view: &View) {
        let (Some(enemy), Some(current)) = (view.enemy, self.current) else {
            return;
        };
        let paths = view.paths;
        let Some(beside) = paths.beside(current, enemy) else {
            return;
        };
        self.beside = Some(beside);
        let Some((dest, point)) = paths.along(beside.point, beside.node, self.lead_distance) else {
            return;
        };
        self.desired = point;
        if self.dest == Some(dest) {
            return;
        }
        // It turns only when the point is not at the end of the segment it is on.
        let adjusted = self.adjusted(paths, dest);
        let ahead = paths.is_ahead(current, adjusted);
        if current != adjusted && ahead != self.forward {
            self.forward = ahead;
            self.segment_start = paths.at(current);
            self.current = paths.step(current, ahead).or(self.current);
        }
        self.dest = Some(dest);
    }

    /// UpdateCurrentTargetLeading.
    pub(super) fn lead_advance(&mut self, view: &View, passed: &mut Vec<usize>) {
        let Some(current) = self.current else { return };
        if !self.reached(view, current) {
            return;
        }
        self.pass(view.paths, current, passed);
        let paths = view.paths;
        let Some(dest) = self.dest else { return };
        let mut adjusted = self.adjusted(paths, dest);
        if current == adjusted {
            self.forced = false;
            self.turn_back(paths);
            adjusted = self.adjusted(paths, self.dest.unwrap_or(dest));
        }
        if current == adjusted {
            // At rest: its segment is the one that leads here.
            let start = paths.step(current, !self.forward).unwrap_or(current);
            self.segment_start = paths.at(start);
        } else {
            self.current = paths.step(current, self.forward).or(self.last);
            self.segment_start = paths.at(current);
        }
    }

    /// ComputePointAlongCurrentPath: the point `distance` on along its way, not past the one it
    /// wants, `off` to the right of the path.
    pub fn point_along(&self, view: &View, distance: f32, off: f32) -> Vec3 {
        let paths = view.paths;
        let mut at = self.closest_point(view).1;
        let Some(current) = self.current.filter(|_| distance != 0.) else {
            let end = self.current.map_or(at, |c| paths.at(c));
            return at + across((end - self.segment_start).normalize_or_zero()) * off;
        };
        let last = self.dest.map(|dest| self.adjusted(paths, dest));
        let mut left = distance;
        let mut direction = Vec3::ZERO;
        for node in paths.walk(current, self.forward) {
            let end = if Some(node) == last {
                self.desired
            } else {
                paths.at(node)
            };
            let far = at.distance(end);
            if far > left || Some(node) == last {
                direction = paths.direction(node);
                at += (end - at) * if far > left { left / far } else { 1. };
                break;
            }
            left -= far;
            at = end;
        }
        at + across(direction) * off
    }

    /// ComputeDistanceAlongPathToPoint: behind it is negative.
    fn distance_along(
        &self,
        view: &View,
        (start, dest): (usize, usize),
        to: Vec3,
        forward: bool,
    ) -> f32 {
        let paths = view.paths;
        let sign = if forward { 1. } else { -1. };
        let mut total = 0.;
        let mut at = self.closest_point(view).1;
        for node in paths.walk(start, forward) {
            if node == dest {
                let ahead = (to - at).dot(paths.direction(node)) > 0.;
                let far = flat_distance(to, at);
                return total + if ahead { far } else { -far };
            }
            total += sign * flat_distance(at, paths.at(node));
            at = paths.at(node);
        }
        total
    }

    /// ComputeDistanceToLeadingPosition: how far along the path the point it wants is.
    pub fn distance_to_desired(&self, view: &View) -> f32 {
        let Some(ends) = self.current.zip(self.dest) else {
            return 0.;
        };
        self.distance_along(view, ends, self.desired, self.forward)
    }

    /// ComputeDistanceToTargetPosition: how far along the path its enemy is, whichever way it
    /// flies now.
    pub fn distance_to_enemy(&self, view: &View) -> f32 {
        let (Some(current), Some(beside)) = (self.current, self.beside) else {
            return 0.;
        };
        let raw = |id: usize, forward: bool| {
            let node = view.paths.node(id);
            let next = node.and_then(|n| if forward { n.next } else { n.previous });
            next.unwrap_or(id)
        };
        let (mut start, mut dest) = (current, beside.node);
        if !self.forward {
            dest = raw(dest, false);
        }
        let forward = view.paths.is_ahead(current, dest);
        if forward != self.forward {
            (start, dest) = (raw(start, forward), raw(dest, forward));
        }
        self.distance_along(view, (start, dest), beside.point, forward)
    }

    /// CurrentPathDirection.
    pub fn direction(&self, paths: &Paths) -> Vec3 {
        self.current.map_or(Vec3::Z, |node| paths.direction(node))
    }

    /// MaxDistanceFromCurrentPath: between the radii of the nodes at its sides; 0 for no limit.
    pub fn max_distance(&self, view: &View) -> f32 {
        let Some(current) = self.current.filter(|_| self.is_leading()) else {
            return 0.;
        };
        let before = view.paths.step(current, !self.forward).unwrap_or(current);
        let radius = |id| view.paths.node(id).map_or(0., |n| n.radius);
        let (start, way) = (
            view.paths.at(before),
            view.paths.at(current) - view.paths.at(before),
        );
        let along = (view.origin - start).dot(way) / way.length_squared().max(1e-5);
        let along = along.clamp(0., 1.);
        radius(before) * (1. - along) + radius(current) * along
    }

    /// TargetSpeedAlongPath and TargetSpeedAcrossPath.
    pub fn enemy_speeds(&self, velocity: Vec3) -> (f32, f32) {
        let beside = self.beside.filter(|_| self.is_leading());
        beside.map_or((0., 0.), |b| {
            (velocity.dot(b.direction), velocity.dot(across(b.direction)))
        })
    }
}
