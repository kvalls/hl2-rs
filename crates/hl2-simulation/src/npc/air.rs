//! Routes through the air (DESIGN 14o session 46): the graph's links that accept flight for a hull.
//! A flight goes straight when nothing is in the way; otherwise it enters the network at a node it
//! can reach, follows the links and leaves by a node that can reach the goal. No way through means
//! no route, and the caller stays on the ground. Local detours around what the graph does not know
//! are not modeled here: a flight's own probe slides along those.
use super::graph::pop_nearest;
use super::links::MOVE_FLY;
use super::Controller;
use crate::ai_hull::HullType;
use glam::Vec3;
use source_assets::navigation::Graph;

/// How far off a node may be along each axis to begin or end a route (MAX_AIR_NODE_LINK_DIST), and
/// how many of the nearest are looked at (MAX_NEAR_NODES).
const NODE_REACH: f32 = 1440.;
const NEAR_NODES: usize = 10;
/// How many of those in line are tried with the body (MAX_NODE_TRIES).
const LEG_TRIES: usize = 4;
/// The most nodes a wander goes through.
const WANDER_NODES: usize = 21;

/// The nodes a hull can fly between.
#[derive(Clone, Debug, Default)]
pub(super) struct AirGraph {
    positions: Vec<Vec3>,
    neighbors: Vec<Vec<usize>>,
}
impl AirGraph {
    fn build(graph: &Graph, hull: HullType) -> Self {
        let mut air = Self::default();
        let mut index = vec![None; graph.nodes.len()];
        let mut node = |air: &mut Self, n: usize| -> Option<usize> {
            let slot = index.get_mut(n)?;
            if slot.is_none() {
                let value = graph.nodes.get(n)?;
                let lift = value
                    .hull_z_offsets
                    .get(hull.index())
                    .copied()
                    .unwrap_or(0.);
                *slot = Some(air.positions.len());
                air.positions.push(value.origin + Vec3::Z * lift);
                air.neighbors.push(Vec::new());
            }
            *slot
        };
        for link in &graph.links {
            let types = link.accepted_move_types.get(hull.index()).copied();
            if types.unwrap_or(0) & MOVE_FLY == 0 {
                continue;
            }
            if let (Some(a), Some(b)) = (
                node(&mut air, link.source),
                node(&mut air, link.destination),
            ) {
                air.neighbors[a].push(b);
                air.neighbors[b].push(a);
            }
        }
        air
    }
    /// NearestNodeToPoint: the nearest node in line with `point` that the body can fly to or from.
    fn nearest(
        &self,
        point: Vec3,
        in_line: impl Fn(Vec3) -> bool,
        flown: impl Fn(Vec3) -> bool,
    ) -> Option<usize> {
        let near = |p: Vec3| (p - point).abs().max_element() <= NODE_REACH;
        let mut nodes: Vec<(usize, f32)> = (self.positions.iter().enumerate())
            .filter(|(_, p)| near(**p))
            .map(|(n, p)| (n, p.distance(point)))
            .collect();
        nodes.sort_by(|a, b| a.1.total_cmp(&b.1));
        (nodes.iter().take(NEAR_NODES))
            .map(|&(n, _)| n)
            .filter(|&n| in_line(self.positions[n]))
            .take(LEG_TRIES)
            .find(|&n| flown(self.positions[n]))
    }
    /// A wander from `start` along the links until it has flown `length`, reached
    /// `WANDER_NODES` or found no node it has not been to. With a heading it goes on as straight
    /// as the links allow; without one (zero) every turn is drawn.
    fn wander(
        &self,
        start: usize,
        length: f32,
        mut heading: Vec3,
        roll: &mut impl FnMut() -> f32,
    ) -> Vec<Vec3> {
        let toward = |a: usize, b: usize| {
            let way = self.positions[b] - self.positions[a];
            way.normalize_or_zero()
        };
        let mut seen = vec![false; self.positions.len()];
        seen[start] = true;
        let mut way = vec![self.positions[start]];
        let (mut at, mut flown) = (start, 0.);
        while flown < length && way.len() < WANDER_NODES {
            let open: Vec<usize> = self.neighbors[at]
                .iter()
                .copied()
                .filter(|&next| !seen[next])
                .collect();
            if open.is_empty() {
                break;
            }
            let next = if heading == Vec3::ZERO {
                let pick = (roll() * open.len() as f32) as usize;
                open[pick.min(open.len() - 1)]
            } else {
                let bend = |n: &usize| -heading.dot(toward(at, *n));
                let straight = open.iter().min_by(|a, b| bend(a).total_cmp(&bend(b)));
                let next = straight.copied().unwrap_or(open[0]);
                heading = toward(at, next);
                next
            };
            flown += self.positions[at].distance(self.positions[next]);
            seen[next] = true;
            way.push(self.positions[next]);
            at = next;
        }
        way
    }
    /// The shortest way along the links from one node to another, both included.
    fn shortest(&self, start: usize, end: usize) -> Option<Vec<Vec3>> {
        let mut cost = vec![f32::MAX; self.positions.len()];
        let mut came_from = vec![None; self.positions.len()];
        cost[start] = 0.;
        let mut open = vec![(start, 0.)];
        while let Some(node) = pop_nearest(&mut open) {
            for &next in &self.neighbors[node] {
                let step = cost[node] + self.positions[node].distance(self.positions[next]);
                if step < cost[next] {
                    cost[next] = step;
                    came_from[next] = Some(node);
                    open.push((next, step));
                }
            }
        }
        if cost[end] == f32::MAX {
            return None;
        }
        let mut at = end;
        let mut way = vec![self.positions[at]];
        while let Some(previous) = came_from[at] {
            way.push(self.positions[previous]);
            at = previous;
        }
        way.reverse();
        Some(way)
    }
}

impl Controller {
    /// The legs of a flight from `from` to `to`, the last being `to`. `reach` is the share of a
    /// straight leg a body can fly (1: clear). The last leg, from the network to `to`, may be
    /// blocked within `tolerance` of `to` (CAI_Pathfinder::RouteFromNode builds it with
    /// bits_BUILD_GET_CLOSE: a move obstructed by no more than the goal tolerance is taken), but
    /// `in_line` has to find nothing solid between a point and the node that serves it: nobody is
    /// flown to through a fence. None: there is no way.
    pub fn fly_route(
        &mut self,
        hull: HullType,
        (from, to, tolerance): (Vec3, Vec3, f32),
        reach: impl Fn(Vec3, Vec3) -> f32,
        in_line: impl Fn(Vec3, Vec3) -> bool,
    ) -> Option<Vec<Vec3>> {
        let clear = |a, b| reach(a, b) >= 1.;
        if clear(from, to) {
            return Some(vec![to]);
        }
        let air = self.air_graph(hull)?;
        let start = air.nearest(from, |node| in_line(from, node), |node| clear(from, node))?;
        let close = |node: Vec3| (1. - reach(node, to)) * node.distance(to) <= tolerance;
        let end = air.nearest(to, |node| in_line(to, node), close)?;
        let mut way = air.shortest(start, end)?;
        way.push(to);
        Some(way)
    }
    /// A patrol from `from`: into the network at the nearest node it can reach, then a wander
    /// of about `length`, straight on when it is `onward`. None: it cannot reach any.
    pub fn fly_patrol(
        &mut self,
        hull: HullType,
        from: Vec3,
        (length, onward): (f32, bool),
        clear: impl Fn(Vec3, Vec3) -> bool,
        mut roll: impl FnMut() -> f32,
    ) -> Option<Vec<Vec3>> {
        let air = self.air_graph(hull)?;
        let start = air.nearest(from, |node| clear(from, node), |_| true)?;
        let heading = if onward {
            (air.positions[start] - from).normalize_or_zero()
        } else {
            Vec3::ZERO
        };
        Some(air.wander(start, length, heading, &mut roll))
    }
    /// The air network of a hull, built the first time it is asked for.
    fn air_graph(&mut self, hull: HullType) -> Option<&AirGraph> {
        let key = hull.index();
        if !self.air.contains_key(&key) {
            let built = AirGraph::build(self.graph()?, hull);
            self.air.insert(key, built);
        }
        self.air.get(&key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NavRestrictions;
    use source_assets::navigation::{Link, Node};

    const WEST: Vec3 = Vec3::new(-100., 0., 0.);
    const EAST: Vec3 = Vec3::new(100., 0., 0.);

    fn node(x: f32, y: f32) -> Node {
        Node {
            origin: Vec3::new(x, y, 0.),
            yaw: 0.,
            hull_z_offsets: [0.; 10],
            node_type: 3,
            info: 0,
            zone: 0,
        }
    }
    fn link(source: usize, destination: usize, types: u8) -> Link {
        Link {
            source,
            destination,
            accepted_move_types: [types; 10],
        }
    }
    fn controller(nodes: Vec<Node>, links: Vec<Link>) -> Controller {
        let graph = Graph {
            version: 37,
            map_revision: 0,
            hammer_ids: vec![0; nodes.len()],
            nodes,
            links,
            trailing_bytes: Vec::new(),
        };
        Controller::new(Some(graph), NavRestrictions::default())
    }
    /// A wall along the y axis, up to y = 150, between west and east: the share of a leg
    /// flown before it.
    fn past_the_wall(a: Vec3, b: Vec3) -> f32 {
        let share = a.x / (a.x - b.x);
        let at = a.y + (b.y - a.y) * share;
        if a.x * b.x < 0. && at <= 150. {
            share
        } else {
            1.
        }
    }
    fn seen_past_the_wall(a: Vec3, b: Vec3) -> bool {
        past_the_wall(a, b) == 1.
    }
    /// The way of a tiny body whose sight ends where its flight does.
    fn way(c: &mut Controller, to: Vec3, tolerance: f32) -> Option<Vec<Vec3>> {
        let leg = (WEST, to, tolerance);
        c.fly_route(HullType::Tiny, leg, past_the_wall, seen_past_the_wall)
    }
    fn over_the_wall() -> Vec<Node> {
        vec![node(-60., 200.), node(60., 200.)]
    }

    #[test]
    fn a_clear_flight_goes_straight_with_no_graph_at_all() {
        let mut c = Controller::new(None, NavRestrictions::default());
        let way = c.fly_route(HullType::Tiny, (WEST, EAST, 0.), |_, _| 1., |_, _| true);
        assert_eq!(way, Some(vec![EAST]));
    }

    #[test]
    fn a_wall_is_passed_by_the_nodes_over_it() {
        let mut c = controller(over_the_wall(), vec![link(0, 1, MOVE_FLY)]);
        let expected = [Vec3::new(-60., 200., 0.), Vec3::new(60., 200., 0.), EAST];
        assert_eq!(way(&mut c, EAST, 0.).unwrap(), expected);
    }

    #[test]
    fn a_ground_link_is_no_way_through_the_air() {
        let mut c = controller(over_the_wall(), vec![link(0, 1, 1)]);
        assert_eq!(way(&mut c, EAST, 0.), None);
    }

    #[test]
    fn no_graph_and_a_wall_is_no_route() {
        let mut c = Controller::new(None, NavRestrictions::default());
        assert_eq!(way(&mut c, EAST, 0.), None);
    }

    #[test]
    fn nodes_with_no_clear_leg_are_not_entered() {
        let mut c = controller(over_the_wall(), vec![link(0, 1, MOVE_FLY)]);
        let sealed = |a: Vec3, b: Vec3| if a == WEST { 0. } else { past_the_wall(a, b) };
        let leg = (WEST, EAST, 0.);
        let way = c.fly_route(HullType::Tiny, leg, sealed, |_, _| true);
        assert_eq!(way, None);
    }

    #[test]
    fn the_shorter_of_two_ways_is_taken() {
        let nodes = vec![
            node(-60., 200.),
            node(60., 200.),
            node(-60., 900.),
            node(60., 900.),
        ];
        let around = [
            link(0, 2, MOVE_FLY),
            link(2, 3, MOVE_FLY),
            link(3, 1, MOVE_FLY),
        ];
        let mut links = around.to_vec();
        links.push(link(0, 1, MOVE_FLY));
        let short = way(&mut controller(nodes.clone(), links), EAST, 0.).unwrap();
        assert!(short.iter().all(|p| p.y <= 200.), "{short:?}");
        let long = way(&mut controller(nodes, around.to_vec()), EAST, 0.).unwrap();
        assert_eq!(long.len(), 5);
    }

    #[test]
    fn only_the_nearest_node_a_point_can_use_serves_it() {
        // The pair further off is linked; the nearer one leads nowhere.
        let nodes = vec![
            node(-60., 200.),
            node(60., 200.),
            node(-60., 900.),
            node(60., 900.),
        ];
        let blind_end = Link {
            source: 0,
            destination: 0,
            accepted_move_types: [MOVE_FLY; 10],
        };
        let links = vec![link(2, 3, MOVE_FLY), blind_end];
        assert_eq!(way(&mut controller(nodes, links), EAST, 0.), None);
    }

    #[test]
    fn a_route_needs_links_that_accept_the_hull() {
        let mut only_human = link(0, 1, 0);
        only_human.accepted_move_types[HullType::Human.index()] = MOVE_FLY;
        let mut c = controller(over_the_wall(), vec![only_human]);
        assert_eq!(way(&mut c, EAST, 0.), None);
        let leg = (WEST, EAST, 0.);
        let human = c.fly_route(HullType::Human, leg, past_the_wall, seen_past_the_wall);
        assert!(human.is_some());
    }

    /// Two linked nodes west of the wall and a goal 30 units past it, so that each leg from them
    /// is obstructed for about 31 units.
    fn behind_the_wall() -> (Controller, Vec3) {
        let nodes = vec![node(-60., -20.), node(-60., 20.)];
        let c = controller(nodes, vec![link(0, 1, MOVE_FLY)]);
        (c, Vec3::new(30., 0., 0.))
    }

    #[test]
    fn the_last_leg_may_be_blocked_within_the_goal_tolerance() {
        let (mut c, goal) = behind_the_wall();
        // The gap in the wall lets a look through, not the body.
        let mut way = |tolerance| {
            let leg = (WEST, goal, tolerance);
            c.fly_route(HullType::Tiny, leg, past_the_wall, |_, _| true)
        };
        assert_eq!(way(0.), None);
        assert_eq!(way(20.), None);
        let way = way(128.).unwrap();
        assert_eq!(way.last(), Some(&goal));
        assert!(way[..way.len() - 1].iter().all(|p| p.x == -60.), "{way:?}");
    }

    #[test]
    fn nothing_solid_may_stand_between_a_goal_and_its_node_however_near_the_flight_comes() {
        let (mut c, goal) = behind_the_wall();
        assert_eq!(way(&mut c, goal, 128.), None);
    }

    #[test]
    fn a_node_too_far_off_serves_nobody() {
        let nodes = vec![node(-1600., 200.), node(60., 200.)];
        let mut c = controller(nodes, vec![link(0, 1, MOVE_FLY)]);
        assert_eq!(way(&mut c, EAST, 0.), None);
    }

    fn line_of_nodes(count: usize) -> Controller {
        let nodes = (0..count).map(|n| node(n as f32 * 100., 0.)).collect();
        let links = (1..count).map(|n| link(n - 1, n, MOVE_FLY)).collect();
        controller(nodes, links)
    }

    /// A patrol whose turns are all drawn with `roll`.
    fn drawn(c: &mut Controller, length: f32, roll: f32) -> Option<Vec<Vec3>> {
        let how = (length, false);
        c.fly_patrol(HullType::Tiny, Vec3::ZERO, how, |_, _| true, || roll)
    }

    #[test]
    fn a_patrol_that_goes_on_bends_as_little_as_the_links_allow() {
        let nodes = [
            (0., 0.),
            (100., 0.),
            (100., 100.),
            (200., 20.),
            (200., 200.),
        ];
        let nodes = nodes.map(|(x, y)| node(x, y)).to_vec();
        let links = [(0, 1), (1, 2), (1, 3), (2, 4)];
        let links = links.map(|(a, b)| link(a, b, MOVE_FLY)).to_vec();
        let mut c = controller(nodes, links);
        let mut end = |onward| {
            let from = Vec3::new(-20., 0., 0.);
            let how = (150., onward);
            let way = c.fly_patrol(HullType::Tiny, from, how, |_, _| true, || 0.);
            way.unwrap()[2]
        };
        assert_eq!(end(false), Vec3::new(100., 100., 0.));
        assert_eq!(end(true), Vec3::new(200., 20., 0.));
    }

    #[test]
    fn a_patrol_stops_once_it_has_flown_its_length() {
        let mut c = line_of_nodes(10);
        let way = drawn(&mut c, 250., 0.);
        let xs: Vec<f32> = way.unwrap().iter().map(|p| p.x).collect();
        assert_eq!(xs, [0., 100., 200., 300.]);
    }

    #[test]
    fn a_patrol_ends_at_a_dead_end_and_never_turns_back() {
        let mut c = line_of_nodes(3);
        let way = drawn(&mut c, 5000., 0.9);
        assert_eq!(way.unwrap().len(), 3);
    }

    #[test]
    fn a_patrol_goes_through_a_bounded_number_of_nodes() {
        let mut c = line_of_nodes(40);
        let way = drawn(&mut c, 1e6, 0.);
        assert_eq!(way.unwrap().len(), WANDER_NODES);
    }

    #[test]
    fn a_patrol_that_cannot_reach_a_node_does_not_start() {
        let mut c = line_of_nodes(3);
        let how = (100., false);
        let way = c.fly_patrol(HullType::Tiny, Vec3::ZERO, how, |_, _| false, || 0.);
        assert_eq!(way, None);
    }

    #[test]
    fn a_patrol_needs_a_graph() {
        let mut c = Controller::new(None, NavRestrictions::default());
        let way = drawn(&mut c, 100., 0.);
        assert_eq!(way, None);
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy; reads the graph of d1_town_01"]
    fn owned_town_graph_has_fly_links_for_the_tiny_hull() {
        let game = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
        let bytes = vfs.read("maps/graphs/d1_town_01.ain").unwrap().unwrap();
        let graph = Graph::parse(&bytes).unwrap();
        let air = AirGraph::build(&graph, HullType::Tiny);
        let air_nodes = graph.nodes.iter().filter(|n| n.node_type == 3).count();
        let links: usize = air.neighbors.iter().map(Vec::len).sum();
        println!(
            "{air_nodes} air nodes, {} flown, {links} link ends",
            air.positions.len()
        );
        assert!(air_nodes > 0 && links > 0);
    }
}
