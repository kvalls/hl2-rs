//! Walk points and ladders of added space, linked into a copy of the map's node graph a few at a time, as
//! the engine links a map's hand-placed nodes (Source SDK `game/server/ai_networkmanager.cpp`).
//! The map's own nodes and links keep their places at the start, so what counts them still
//! holds, and a route that neither starts nor ends near added space uses the map's graph.

use super::links::MOVE_ADDED_CLIMB;
use super::{Controller, GoalState, STALE_RECHECK_TIME};
use crate::ai_hull::HullType;
use crate::npc_probe::{self, GroundConfig, NpcCollisionWorld, Query};
use glam::Vec3;
use modkit_core::world_extension::{NavAdded, NavLadder, NavSpace};
use source_assets::navigation::{Graph, Link, Node};

/// Points dropped to the ground and links tried in one movement tick.
const POINTS_PER_TICK: usize = 8;
const PROBES_PER_TICK: usize = 6;
/// Added nodes closer than this are not both kept.
const APART: f32 = 24.;
/// The longest link between added nodes, and from one to a node of the map.
const REACH: f32 = 112.;
const TO_MAP: f32 = 220.;
/// Links tried from one added node, nearest first.
const NEIGHBORS: usize = 6;
/// A route this close to an added node may use them.
const NEAR: f32 = 96.;
/// How far a point is dropped to find the ground, and lifted to start.
const DROP: f32 = 24.;
const LIFT: f32 = 18.;
/// NODE_GROUND and NODE_CLIMB (ai_node.h).
const GROUND: u8 = 2;
const CLIMB_NODE: u8 = 4;

/// Hulls no larger than the human one that links are tried with: human, small centred, tiny and
/// tiny centred.
const HULLS: [usize; 4] = [0, 1, 3, 6];

pub(super) struct Extension {
    pub(super) graph: Graph,
    /// How many nodes and links are the map's.
    installed: (usize, usize),
    /// Nodes at the head of a ladder: nobody stands there, they are only climbed through.
    heads: std::collections::BTreeSet<usize>,
    /// Points still to drop to the ground, then pairs still to try.
    points: Vec<Vec3>,
    pairs: Option<Vec<(usize, usize)>>,
}

impl Extension {
    fn new(installed: Option<&Graph>, space: &NavSpace) -> Self {
        let graph = installed.cloned().unwrap_or_else(|| Graph {
            version: 37,
            map_revision: 0,
            nodes: Vec::new(),
            links: Vec::new(),
            hammer_ids: Vec::new(),
            trailing_bytes: Vec::new(),
        });
        let mut points = space.points.clone();
        points.reverse();
        let mut extension = Self {
            installed: (graph.nodes.len(), graph.links.len()),
            graph,
            points,
            pairs: None,
            heads: Default::default(),
        };
        space.ladders.iter().for_each(|l| extension.ladder(l));
        extension
    }
    /// A climb node at the foot, the head and the way off, climbed between in that order.
    fn ladder(&mut self, ladder: &NavLadder) {
        let first = self.graph.nodes.len();
        let (sin, cos) = ladder.yaw.to_radians().sin_cos();
        // A climb node marks the ladder: its hull stands back from it (`graph::climb_origin`).
        let shift = Vec3::new(cos, sin, 0.) * super::graph::climb_shift(HullType::Human);
        for stand in [ladder.foot, ladder.head, ladder.exit] {
            self.push(stand + shift, ladder.yaw, CLIMB_NODE);
        }
        self.heads.insert(first + 1);
        for (a, b) in [(first, first + 1), (first + 1, first + 2)] {
            self.link(a, b, MOVE_ADDED_CLIMB);
        }
    }
    fn push(&mut self, origin: Vec3, yaw: f32, node_type: u8) {
        self.graph.nodes.push(Node {
            origin,
            yaw,
            hull_z_offsets: [0.; 10],
            node_type,
            info: 0,
            zone: 0,
        });
        self.graph.hammer_ids.push(-1);
    }
    fn link(&mut self, source: usize, destination: usize, moves: u8) {
        let mut accepted = [0; 10];
        for hull in HULLS {
            accepted[hull] = moves;
        }
        self.graph.links.push(Link {
            source,
            destination,
            accepted_move_types: accepted,
        });
    }
    /// Where a character stands at a node, ladders' ends among them.
    fn stand(&self, node: usize) -> Option<Vec3> {
        super::graph::route_feet(&self.graph, node, HullType::Human, true)
    }
    /// Whether a route from or to `point` may use the added nodes.
    pub(super) fn covers(&self, point: Vec3) -> bool {
        let added = &self.graph.nodes[self.installed.0..];
        added
            .iter()
            .any(|n| n.origin.distance_squared(point) < NEAR * NEAR)
    }
    fn done(&self) -> bool {
        self.points.is_empty() && self.pairs.as_ref().is_some_and(Vec::is_empty)
    }
    fn added(&self) -> (usize, usize) {
        (
            self.graph.nodes.len() - self.installed.0,
            self.graph.links.len() - self.installed.1,
        )
    }
    fn listed(&self) -> NavAdded {
        let count = self.graph.nodes.len();
        let first = self.installed.0;
        let mut beside = vec![Vec::new(); count];
        for link in self
            .graph
            .links
            .iter()
            .filter(|l| super::graph::ground_link(l, HullType::Human))
        {
            beside[link.source].push(link.destination);
            beside[link.destination].push(link.source);
        }
        let mut reached: Vec<bool> = (0..count).map(|n| n < first).collect();
        let mut open: Vec<usize> = (0..first).collect();
        while let Some(from) = open.pop() {
            for &to in &beside[from] {
                if !std::mem::replace(&mut reached[to], true) {
                    open.push(to);
                }
            }
        }
        let nodes = (first..count)
            .filter_map(|n| Some((self.stand(n)?, reached[n])))
            .collect();
        // Added nodes are numbered from none, the map's after them.
        let place = |n: usize| match n.checked_sub(first) {
            Some(added) => added,
            None => count - first + n,
        };
        let links = self.graph.links[self.installed.1..].iter().map(|l| {
            let climbed = l.accepted_move_types[0] & MOVE_ADDED_CLIMB != 0;
            (place(l.source), place(l.destination), climbed)
        });
        NavAdded {
            nodes,
            links: links.collect(),
            done: self.done(),
        }
    }
    fn place<W: NpcCollisionWorld>(&mut self, world: &W, config: GroundConfig, query: Query<'_>) {
        let Some(point) = self.points.pop() else {
            return;
        };
        let top = point + Vec3::Z * LIFT;
        let down = top - Vec3::Z * (LIFT + DROP);
        let hit = world.npc_trace_hull(top, down, config.hull, query).trace;
        if hit.start_solid || hit.fraction == 1. {
            return;
        }
        let feet = top.lerp(down, hit.fraction);
        let crowded = self.graph.nodes[self.installed.0..]
            .iter()
            .any(|n| n.node_type == GROUND && n.origin.distance_squared(feet) < APART * APART);
        if crowded || !npc_probe::stand(world, feet, config, query) {
            return;
        }
        self.push(feet, 0., GROUND);
    }
    /// The pairs to try: each added node with its nearest neighbours, added or of the map.
    fn candidates(&self) -> Vec<(usize, usize)> {
        let nodes = &self.graph.nodes;
        let first = self.installed.0;
        let mut pairs = std::collections::BTreeSet::new();
        for (a, node) in nodes.iter().enumerate().skip(first) {
            if self.heads.contains(&a) {
                continue;
            }
            let Some(here) = self.stand(a) else {
                continue;
            };
            // Between two ends of ladders there is only climbing.
            let climbs = node.node_type == CLIMB_NODE;
            let mut near: Vec<_> = nodes
                .iter()
                .enumerate()
                .filter(|&(b, other)| {
                    let both = climbs && other.node_type == CLIMB_NODE;
                    b != a && !both && !self.heads.contains(&b)
                })
                .filter_map(|(b, _)| {
                    // The map's own ladders are left to its links.
                    let feet = match b < first {
                        true => super::graph::node_feet(&self.graph, b, HullType::Human)?,
                        false => self.stand(b)?,
                    };
                    let reach = if b < first { TO_MAP } else { REACH };
                    let distance = feet.distance(here);
                    let rise = (feet.z - here.z).abs();
                    (distance < reach && rise < REACH).then_some((b, distance))
                })
                .collect();
            near.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
            let chosen = near.into_iter().take(NEIGHBORS);
            pairs.extend(chosen.map(|(b, _)| (a.min(b), a.max(b))));
        }
        pairs.into_iter().rev().collect()
    }
    fn try_link<W: NpcCollisionWorld>(
        &mut self,
        world: &W,
        config: GroundConfig,
        query: Query<'_>,
    ) {
        let Some((a, b)) = self.pairs.as_mut().and_then(Vec::pop) else {
            return;
        };
        let (Some(from), Some(to)) = (self.stand(a), self.stand(b)) else {
            return;
        };
        let walks = |from, to: Vec3| {
            let moved = npc_probe::ground_move(world, from, to, config, query);
            moved.completed && moved.end.distance(to) <= 1.
        };
        if !walks(from, to) && !walks(to, from) {
            return;
        }
        self.link(a, b, 1);
    }
    fn step<W: NpcCollisionWorld>(&mut self, world: &W, doors: &[usize]) {
        if self.done() {
            return;
        }
        let config = GroundConfig {
            hull: HullType::Human.bounds(),
            step_height: LIFT,
            step_down_multiplier: 1.,
        };
        // A door and what hangs on it do not stand in a link: NPCs open the doors on their routes.
        let query = Query {
            contents_mask: npc_probe::NPC_BRUSH_ONLY_MASK,
            excluded_entities: doors,
            ..Default::default()
        };
        if !self.points.is_empty() {
            (0..POINTS_PER_TICK).for_each(|_| self.place(world, config, query));
        } else if self.pairs.is_none() {
            self.pairs = Some(self.candidates());
        } else {
            (0..PROBES_PER_TICK).for_each(|_| self.try_link(world, config, query));
        }
    }
}

impl Controller {
    /// Takes the walk points and ladders of added space, in place of those before; none drops
    /// them.
    pub fn set_nav_space(&mut self, space: &NavSpace) {
        let installed = self.graph.as_ref();
        let counts = installed.map_or((0, 0), |g| (g.nodes.len(), g.links.len()));
        let had = self.extension.is_some();
        self.extension = (!space.is_empty()).then(|| Extension::new(installed, space));
        if !had {
            return;
        }
        // Node and link numbers past the map's own now name something else.
        self.stale.retain(|&link, _| link < counts.1);
        for goal in self.goals.values_mut() {
            let gone = goal.route.nodes.iter().any(|&node| node >= counts.0);
            if gone && goal.state == GoalState::Moving {
                goal.link.replan = true;
                goal.retry_time = STALE_RECHECK_TIME as f32;
            }
        }
    }
    /// Added nodes and links so far, and whether all are tried.
    pub fn nav_extension(&self) -> Option<((usize, usize), bool)> {
        self.extension.as_ref().map(|e| (e.added(), e.done()))
    }
    /// What was added to the map's node graph; none for a map as installed.
    pub fn nav_added(&self) -> Option<NavAdded> {
        self.extension.as_ref().map(Extension::listed)
    }
    /// Before the goals move: the clock, a few more links, and the updates that waited.
    pub(super) fn begin_tick<W: NpcCollisionWorld>(
        &mut self,
        world: &W,
        dt: f32,
    ) -> Vec<super::MoveUpdate> {
        if dt.is_finite() && dt > 0. {
            self.clock += f64::from(dt);
        }
        self.extend_graph(world);
        std::mem::take(&mut self.pending)
    }
    fn extend_graph<W: NpcCollisionWorld>(&mut self, world: &W) {
        if let Some(extension) = self.extension.as_mut() {
            let doors: Vec<usize> = self.doors.union(&self.door_parts).copied().collect();
            extension.step(world, &doors);
        }
    }
}

#[cfg(test)]
mod tests;
