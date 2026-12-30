//! The node searches of CAI_TacticalServices: cover from a threat, a line of fire to it.
use super::graph::{nearest_usable, pop_nearest};
use super::{Controller, COVER_NODE_LOCK};
use crate::npc_probe::{walks_to, NpcCollisionWorld, Query};
use glam::Vec3;

/// The places FindLateralLos tries: so many on each side, so far apart.
const LATERAL_CHECKS: i32 = 5;
const LATERAL_STEP: f32 = 48.;

impl Controller {
    /// CAI_TacticalServices::FindCoverNode: from the usable node nearest `near` (the
    /// NPC), visit nodes nearest-first by straight distance from `near` and return the
    /// feet of the first whose distance lies in [min, max) and that `is_cover` accepts.
    /// A neighbor joins the list only while it is nearer to `near` than 1.5 x its
    /// squared distance to the threat (keeps cover searches from running toward the
    /// threat). An NPC of a hint group hides only at its hints. Hint cover activities and climb
    /// nodes are not modeled.
    pub fn find_cover_node(
        &mut self,
        (me, near): (usize, Vec3),
        threat: Vec3,
        min: f32,
        max: f32,
        mut is_cover: impl FnMut(Vec3) -> bool,
    ) -> Option<Vec3> {
        let (positions, adjacent) = self.usable_graph()?;
        let count = positions.len();
        let start = nearest_usable(&positions, near)?;
        let max = if max <= 0. { 784. } else { max };
        let min = min.min(0.5 * max);
        let (min_sq, max_sq) = (min * min, max * max);
        let own = self.own_places(me).cloned();
        let mut visited = vec![false; count];
        visited[start] = true;
        let mut open = vec![(start, 0f32)];
        let now = self.clock;
        self.node_locks.retain(|_, until| *until > now);
        while let Some(node) = pop_nearest(&mut open) {
            let feet = positions[node].expect("usable");
            let distance = feet.distance_squared(near);
            let valid = own.as_ref().is_none_or(|own| own.contains(&node));
            if distance >= min_sq && distance < max_sq && valid && is_cover(feet) {
                // Don't let anyone else use this node for a while.
                self.node_locks.insert(node, now + COVER_NODE_LOCK);
                return Some(feet);
            }
            for &next in &adjacent[node] {
                if visited[next] {
                    continue;
                }
                let p = positions[next].expect("usable");
                let d = p.distance_squared(near);
                // Nodes that aren't ready to use yet are not expanded.
                if d < p.distance_squared(threat) * 1.5 && !self.node_locks.contains_key(&next) {
                    open.push((next, d));
                }
                visited[next] = true;
            }
        }
        None
    }
    /// CAI_TacticalServices::FindLateralLos: where `entity` stands at `feet`, if that may do
    /// (`here`), else the first place that `fits` in steps to its left and right, nearest first,
    /// if it walks there in a straight line. Nobody of a hint group steps aside.
    pub fn find_lateral_los<W: NpcCollisionWorld>(
        &self,
        world: &W,
        entity: usize,
        (feet, forward): (Vec3, Vec3),
        here: bool,
        query: Query<'_>,
        fits: impl Fn(Vec3) -> bool,
    ) -> Option<Vec3> {
        let ground = self.actors.get(&entity)?.ground;
        if here && fits(feet) {
            return Some(feet);
        }
        if self.own_places(entity).is_some() {
            return None;
        }
        let passes = self.passes(entity);
        let query = Query {
            excluded_entities: &passes,
            ..query
        };
        let right = Vec3::new(forward.y, -forward.x, 0.).normalize_or_zero() * LATERAL_STEP;
        (1..=LATERAL_CHECKS)
            .flat_map(|step| [-step, step])
            .map(|step| feet + right * step as f32)
            .find(|&place| fits(place) && walks_to(world, feet, place, ground, query))
    }
    /// CAI_TacticalServices::FindLosNode (FLANKTYPE_NONE): from the usable node nearest
    /// `origin` (the NPC), visit nodes nearest-first by distance from `origin`, skipping
    /// the start node, and return the feet of the first whose distance to `threat` lies
    /// in (min, max) and that `can_shoot` accepts (TestShootPosition). It is locked for a while,
    /// and an NPC of a hint group takes only its hints.
    pub fn find_los_node(
        &mut self,
        (me, origin): (usize, Vec3),
        threat: Vec3,
        min: f32,
        max: f32,
        mut can_shoot: impl FnMut(Vec3) -> bool,
    ) -> Option<Vec3> {
        let (positions, adjacent) = self.usable_graph()?;
        let count = positions.len();
        let start = nearest_usable(&positions, origin)?;
        let mut visited = vec![false; count];
        visited[start] = true;
        let mut open = vec![(start, 0f32)];
        let own = self.own_places(me).cloned();
        let now = self.clock;
        self.node_locks.retain(|_, until| *until > now);
        while let Some(node) = pop_nearest(&mut open) {
            let feet = positions[node].expect("usable");
            let valid = own.as_ref().is_none_or(|own| own.contains(&node));
            if node != start && valid && !self.node_locks.contains_key(&node) {
                let threat_distance = feet.distance(threat);
                if threat_distance < max && threat_distance > min && can_shoot(feet) {
                    self.node_locks.insert(node, now + COVER_NODE_LOCK);
                    return Some(feet);
                }
            }
            for &next in &adjacent[node] {
                if !visited[next] {
                    visited[next] = true;
                    open.push((
                        next,
                        positions[next].expect("usable").distance_squared(origin),
                    ));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{graph, make_controller, world};
    use super::*;
    use crate::physics::Physics;
    use modkit_core::Entity;

    /// Six nodes in a row, the fourth the only hint of the group "stairs".
    #[test]
    fn who_is_in_a_hint_group_hides_and_shoots_only_from_its_hints() {
        let points: Vec<Vec3> = (0..6).map(|i| Vec3::X * 100. * i as f32).collect();
        let edges: Vec<(usize, usize)> = (0..5).map(|i| (i, i + 1)).collect();
        let mut controller = make_controller(Some(graph(&points, &edges)));
        let hint = [
            ("classname", "info_node_hint"),
            ("nodeid", "3"),
            ("Group", "stairs"),
        ];
        let mut world = world(vec![]);
        world.entities = vec![Entity {
            properties: hint.map(|(k, v)| (k.to_owned(), v.to_owned())).into(),
        }];
        let physics = Physics::new(&world);
        let from = (7, Vec3::ZERO);
        let threat = Vec3::X * 450.;
        let shoots = |c: &mut Controller| c.find_los_node(from, threat, 0., 1024., |_| true);
        let hides = |c: &mut Controller| c.find_cover_node(from, -threat, 0., 1024., |_| true);
        let query = Query {
            excluded_entities: &[7],
            ..Default::default()
        };
        let place = (Vec3::ZERO, Vec3::X);
        let beside = |c: &Controller, here| {
            c.find_lateral_los(&physics, 7, place, here, query, |at| at.y <= 0.)
        };

        assert_eq!(shoots(&mut controller), Some(points[1]));
        assert_eq!(hides(&mut controller), Some(points[0]));
        assert_eq!(beside(&controller, true), Some(Vec3::ZERO));
        let step = Some(Vec3::Y * -LATERAL_STEP);
        assert_eq!(beside(&controller, false), step);

        controller.clock += 1.01;
        controller.set_hint_group(7, &world, "stairs", false);
        assert_eq!(shoots(&mut controller), Some(points[3]));
        assert_eq!(shoots(&mut controller), None, "the only one is taken");
        controller.clock += 1.01;
        assert_eq!(hides(&mut controller), Some(points[3]));
        assert_eq!(beside(&controller, true), Some(Vec3::ZERO));
        assert_eq!(beside(&controller, false), None, "he does not step aside");
        controller.set_hint_group(7, &world, "", false);
        assert_eq!(beside(&controller, false), step);
    }
}
