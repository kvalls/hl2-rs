//! How flying machines follow path_tracks (SDK ai_trackpather.cpp, CAI_TrackPather): the attack
//! helicopter here, and what the gunship and the dropship share with it. It picks the node to fly
//! to and the point wanted now; the machine's own flight takes it there.

use glam::Vec3;
use modkit_core::World;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

mod leading;
pub use leading::Beside;

/// SF_PATH_DISABLED, SF_PATH_ALTREVERSE (the other way back, not on) and SF_PATH_ALTERNATE (it
/// is taken).
const PATH_DISABLED: u32 = 1;
const PATH_ALTERNATE_BACK: u32 = 4;
pub const PATH_ALTERNATE: u32 = 0x8000;
/// How long it keeps to a point on the path before it looks for a better one.
const ENEMY_PATH_EVERY: f64 = 1.;

/// One path_track.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Node {
    pub origin: Vec3,
    pub next: Option<usize>,
    pub previous: Option<usize>,
    pub radius: f32,
    /// The speed it asks of who passes it; 0 for none.
    pub speed: f32,
    enabled: bool,
    /// The nodes its map links it to, and its other way with whether that leads back.
    links: (Option<usize>, Option<usize>),
    alternate: Option<(usize, bool)>,
}

impl Node {
    /// CPathTrack::GetNext and GetPrevious: the other way in place of one of them while it is on.
    fn choose(&mut self, alternate: bool) {
        (self.next, self.previous) = self.links;
        match self.alternate.filter(|_| alternate) {
            Some((other, false)) => self.next = Some(other),
            Some((other, true)) => self.previous = Some(other),
            None => {}
        }
    }
}

/// The map's path_tracks and their links.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Paths {
    nodes: BTreeMap<usize, Node>,
    names: BTreeMap<String, usize>,
}

impl Paths {
    pub fn new(world: &World) -> Self {
        let mut paths = Self::default();
        let tracks = || {
            let all = world.entities.iter().enumerate();
            all.filter(|(_, e)| e.class() == "path_track")
        };
        for (id, e) in tracks() {
            let number = |key: &str| e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
            let node = Node {
                origin: e.origin(),
                next: None,
                previous: None,
                radius: number("radius").unwrap_or(0.),
                speed: number("speed").unwrap_or(0.),
                enabled: number("spawnflags").unwrap_or(0.) as u32 & PATH_DISABLED == 0,
                links: (None, None),
                alternate: None,
            };
            paths.nodes.insert(id, node);
            if let Some(name) = e.get("targetname") {
                paths.names.entry(name.to_lowercase()).or_insert(id);
            }
        }
        for (id, e) in tracks() {
            let flags = crate::entities::number(e, "spawnflags", 0.) as u32;
            let named = |key: &str| e.get(key).and_then(|name| paths.named(name));
            let (next, alternate) = (named("target"), named("altpath"));
            let back = flags & PATH_ALTERNATE_BACK != 0;
            (paths.nodes.entry(id)).and_modify(|n| {
                n.links.0 = next;
                n.alternate = alternate.map(|other| (other, back));
            });
            // CPathTrack::SetPrevious: the last track that leads here, but for its own alternate.
            for to in [next, alternate].into_iter().flatten() {
                let own = world.entities[to].get("altpath").unwrap_or("");
                if !own.eq_ignore_ascii_case(e.get("targetname").unwrap_or("")) {
                    (paths.nodes.entry(to)).and_modify(|n| n.links.1 = Some(id));
                }
            }
        }
        for (id, e) in tracks() {
            let flags = crate::entities::number(e, "spawnflags", 0.) as u32;
            let on = flags & PATH_ALTERNATE != 0;
            paths.nodes.entry(id).and_modify(|n| n.choose(on));
        }
        paths
    }

    /// What the map's inputs did to its tracks since its start: which are on, and which lead
    /// their other way.
    pub fn refresh(&mut self, trains: &crate::trains::Trains) {
        for (id, &on) in &trains.path_enabled {
            self.nodes.entry(*id).and_modify(|n| n.enabled = on);
        }
        for (id, &on) in &trains.path_alternate {
            self.nodes.entry(*id).and_modify(|n| n.choose(on));
        }
    }

    pub fn named(&self, name: &str) -> Option<usize> {
        self.names.get(&name.trim().to_lowercase()).copied()
    }

    pub fn node(&self, id: usize) -> Option<&Node> {
        self.nodes.get(&id)
    }

    fn at(&self, id: usize) -> Vec3 {
        self.nodes.get(&id).map_or(Vec3::ZERO, |n| n.origin)
    }

    /// CPathTrack::ValidPath: an enabled node.
    fn valid(&self, id: Option<usize>) -> Option<usize> {
        id.filter(|id| self.nodes.get(id).is_some_and(|n| n.enabled))
    }

    /// The enabled node after `id` (or before it).
    fn step(&self, id: usize, forward: bool) -> Option<usize> {
        let node = self.nodes.get(&id)?;
        self.valid(if forward { node.next } else { node.previous })
    }

    /// The nodes from `id` on in one direction, each once.
    fn walk(&self, id: usize, forward: bool) -> Vec<usize> {
        let mut seen = BTreeSet::new();
        let mut list = Vec::new();
        let mut at = self.valid(Some(id));
        while let Some(node) = at.filter(|node| seen.insert(*node)) {
            list.push(node);
            at = self.step(node, forward);
        }
        list
    }

    /// The way along the path from one node to another, if that direction reaches it.
    fn distance(&self, from: usize, to: usize, forward: bool) -> Option<f32> {
        let mut length = 0.;
        let mut last = self.at(from);
        for node in self.walk(from, forward) {
            length += last.distance(self.at(node));
            if node == to {
                return Some(length);
            }
            last = self.at(node);
        }
        None
    }

    fn connected(&self, a: usize, b: usize) -> bool {
        a == b || self.walk(a, true).contains(&b) || self.walk(a, false).contains(&b)
    }

    /// IsForwardAlongPath: the shorter way there is the one ahead.
    fn is_ahead(&self, from: usize, to: usize) -> bool {
        let far = |forward| self.distance(from, to, forward).unwrap_or(f32::MAX);
        far(true) <= far(false)
    }
}

/// What the pather needs of its machine and of the one it hunts, at one think.
pub struct View<'a> {
    pub now: f64,
    pub paths: &'a Paths,
    pub origin: Vec3,
    pub center: Vec3,
    pub velocity: Vec3,
    /// BodyTarget of its enemy.
    pub enemy: Option<Vec3>,
    /// Whether nothing stands between a node and the enemy.
    pub sees: &'a dyn Fn(Vec3, Vec3) -> bool,
}

/// SetPauseState.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Pause {
    None,
    AtPosition,
    AtNextSight,
}

/// InitPathingData's three numbers.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Reach {
    /// This near a node counts as there.
    pub arrival: f32,
    /// An enemy that moved less than this keeps the point chosen for him.
    pub threshold: f32,
    /// Nodes this near the enemy are not chosen.
    pub avoid: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct TrackPather {
    reach: Reach,
    /// GetDesiredPosition.
    pub desired: Vec3,
    pub current: Option<usize>,
    pub dest: Option<usize>,
    last: Option<usize>,
    /// Told to go somewhere: it goes there whatever its enemy does.
    pub forced: bool,
    pub patrolling: bool,
    pub patrol_breakable: bool,
    pub forward: bool,
    /// ChooseFarthestPathPoint, the default, else the nearest.
    pub farthest: bool,
    /// SetFarthestPathDist.
    pub farthest_distance: f32,
    /// The speed the last node it passed asks for; 0 for none.
    pub path_speed: f32,
    pub pause: Pause,
    leading: bool,
    /// SetLeadingDistance: this far ahead of its enemy, behind him when negative.
    pub lead_distance: f32,
    /// Where its enemy is beside the path, while it leads him.
    pub beside: Option<Beside>,
    /// The map's `target`: the node it flies to before anything else.
    pub target: Option<String>,
    segment_start: Vec3,
    enemy_checked_at: Vec3,
    next_check: f64,
}

impl TrackPather {
    pub fn new(reach: Reach, origin: Vec3, now: f64) -> Self {
        Self {
            reach,
            desired: origin,
            current: None,
            dest: None,
            last: None,
            forced: false,
            patrolling: false,
            patrol_breakable: false,
            forward: true,
            farthest: true,
            farthest_distance: 1e10,
            path_speed: 0.,
            pause: Pause::None,
            leading: false,
            lead_distance: 0.,
            beside: None,
            target: None,
            segment_start: origin,
            enemy_checked_at: Vec3::ZERO,
            next_check: now,
        }
    }

    pub fn on_path(&self) -> bool {
        self.current.is_some()
    }

    /// ClosestPointToCurrentPath: the point of the current segment's line nearest to it, and how
    /// far along the segment that is.
    pub fn closest_point(&self, view: &View) -> (f32, Vec3) {
        let Some(current) = self.current else {
            return (0., view.origin);
        };
        let way = view.paths.at(current) - self.segment_start;
        let length = way.length_squared();
        let along = if length < 1e-5 {
            0.
        } else {
            way.dot(view.origin - self.segment_start) / length
        };
        (along, self.segment_start + way * along)
    }

    /// ComputeNormalizedDestVelocity: how it should pass the point it flies to, slower at a corner
    /// and not at all at the end of its way.
    pub fn arrival_velocity(&self, paths: &Paths) -> Vec3 {
        let Some(current) = self.current.filter(|_| self.pause == Pause::None) else {
            return Vec3::ZERO;
        };
        let next = paths.step(current, self.forward);
        let Some(next) = next.filter(|n| *n != current && self.dest != Some(current)) else {
            return Vec3::ZERO;
        };
        let onward = (paths.at(next) - paths.at(current)).normalize_or_zero();
        let leg = (paths.at(current) - self.segment_start).normalize_or_zero();
        onward * onward.dot(leg).clamp(0., 1.)
    }

    /// UpdateTrackNavigation: the nodes it passed.
    pub fn update(&mut self, view: &View) -> Vec<usize> {
        let mut passed = Vec::new();
        if self.dest.is_none() {
            let first = self.target.take().and_then(|name| view.paths.named(&name));
            if let Some(node) = first {
                self.fly_to(view, node);
            }
        }
        if self.is_leading() {
            self.lead_dest(view);
            self.lead_advance(view, &mut passed);
        } else if self.current.is_some() {
            self.update_dest(view);
            self.advance(view, &mut passed);
        }
        passed
    }

    /// UpdateTargetPosition: the best node to have its enemy in view from.
    fn update_dest(&mut self, view: &View) {
        if self.forced && !self.patrol_breakable {
            return;
        }
        if self.patrolling {
            if !self.patrol_breakable || view.enemy.is_none() {
                return;
            }
            self.patrolling = false;
        }
        let (Some(enemy), Some(current)) = (view.enemy, self.current) else {
            return;
        };
        let moved = enemy.distance(self.enemy_checked_at);
        if self.next_check > view.now || moved < self.reach.threshold {
            return;
        }
        let Some(best) = self.best_node(view, current, enemy) else {
            return;
        };
        if self.dest != Some(best) {
            let ahead = view.paths.is_ahead(current, best);
            if ahead != self.forward {
                self.forward = ahead;
                let back = view.paths.step(current, ahead);
                if let Some(back) = back.filter(|_| best != current) {
                    self.head_for(view, back);
                }
            }
            self.dest = Some(best);
        }
        self.enemy_checked_at = enemy;
        self.next_check = view.now + ENEMY_PATH_EVERY;
    }

    /// BestPointOnPath with the enemy in sight: the farthest node from him that is still within
    /// the reach of its gun, or the nearest one.
    fn best_node(&self, view: &View, from: usize, enemy: Vec3) -> Option<usize> {
        let limit = (self.farthest_distance - 2. * self.reach.threshold).powi(2);
        let mut best = None;
        let mut best_distance = if self.farthest { 0. } else { f32::MAX };
        for forward in [false, true] {
            for node in view.paths.walk(from, forward) {
                let at = view.paths.at(node);
                let distance = at.distance_squared(enemy);
                let worse = if self.farthest {
                    distance <= best_distance && best_distance <= limit
                } else {
                    distance >= best_distance
                };
                let near = (at - enemy).truncate().length() <= self.reach.avoid;
                if worse || near && self.reach.avoid > 0. || !(view.sees)(at, enemy) {
                    continue;
                }
                (best, best_distance) = (Some(node), distance);
            }
        }
        best
    }

    /// UpdateCurrentTarget: a node reached passes on to the next.
    fn advance(&mut self, view: &View, passed: &mut Vec<usize>) {
        let Some(current) = self.current else { return };
        if !self.reached(view, current) {
            return;
        }
        let target = view.paths.at(current);
        if self.leading {
            self.forced = false;
        }
        self.pass(view.paths, current, passed);
        if self.pause == Pause::AtNextSight
            && view.enemy.is_none_or(|enemy| (view.sees)(target, enemy))
        {
            self.pause = Pause::AtPosition;
        }
        if self.pause == Pause::AtPosition {
            return;
        }
        if self.dest == Some(current) {
            self.forced = false;
            self.turn_back(view.paths);
        }
        if self.dest == Some(current) {
            // At rest: whatever comes next is ahead.
            self.forward = true;
        } else {
            self.current = (view.paths.step(current, self.forward)).or(self.last);
        }
        self.desired = self.current.map_or(self.desired, |n| view.paths.at(n));
        self.segment_start = target;
    }

    /// Whether it is at the end of its segment, or near enough.
    fn reached(&self, view: &View, current: usize) -> bool {
        let (along, point) = self.closest_point(view);
        along >= 1. || point.distance(view.paths.at(current)) <= self.reach.arrival
    }

    /// The node's InPass, once, and its speed from here on.
    fn pass(&mut self, paths: &Paths, current: usize, passed: &mut Vec<usize>) {
        if self.last != Some(current) {
            self.path_speed = paths.node(current).map_or(0., |n| n.speed);
            passed.push(current);
            self.last = Some(current);
        }
    }

    /// SelectNewDestTarget with the chopper's fixed patrol: it turns only at the end of the path,
    /// and flies to the other end.
    fn turn_back(&mut self, paths: &Paths) {
        let Some(old) = self.dest.filter(|_| self.patrolling) else {
            return;
        };
        let ahead = paths.walk(old, self.forward);
        let end = ahead.last().copied().unwrap_or(old);
        let circular = paths.step(end, self.forward).is_some();
        if circular || end == old {
            self.forward = !self.forward;
        }
        self.dest = paths.walk(old, self.forward).last().copied().or(self.dest);
    }

    /// SetupNewCurrentTarget.
    fn head_for(&mut self, view: &View, node: usize) {
        self.segment_start = view.origin;
        self.current = Some(node);
        self.desired = view.paths.at(node);
    }

    /// The node of `node`'s path nearest to the machine.
    fn nearest(&self, view: &View, node: usize) -> Option<usize> {
        let mut nodes = view.paths.walk(node, false);
        nodes.extend(view.paths.walk(node, true));
        let far = |n: &usize| view.paths.at(*n).distance_squared(view.center);
        nodes.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// FlyToSpecificTrackViaPath: to one node, along its path.
    pub fn fly_to(&mut self, view: &View, node: usize) {
        self.pause = Pause::None;
        let same = self.dest.is_some_and(|d| view.paths.connected(node, d));
        let from = match self.current.filter(|_| same) {
            Some(current) => {
                if view.paths.valid(Some(node)).is_none() {
                    return;
                }
                current
            }
            None => {
                let Some(nearest) = self.nearest(view, node) else {
                    return;
                };
                self.head_for(view, nearest);
                nearest
            }
        };
        self.dest = Some(node);
        self.forward = view.paths.is_ahead(from, node);
        self.forced = true;
    }

    /// SetTrack: to the nearest node of another path.
    pub fn set_track(&mut self, view: &View, node: usize) {
        if self.dest.is_some_and(|d| view.paths.connected(node, d)) {
            return;
        }
        let Some(nearest) = self.nearest(view, node) else {
            return;
        };
        self.head_for(view, nearest);
        self.dest = Some(nearest);
        self.forward = true;
        // Leading, it first goes over to that path.
        self.forced |= self.is_leading();
    }

    /// The inputs every track pather takes; false for another.
    pub fn input(&mut self, view: &View, input: &str, parameter: &str) -> bool {
        match input {
            "settrack" => {
                if let Some(node) = view.paths.named(parameter) {
                    self.set_track(view, node);
                }
            }
            "flytospecifictrackviapath" | "flytopathtrack" => {
                if let Some(node) = view.paths.named(parameter) {
                    self.fly_to(view, node);
                }
            }
            "startpatrol" => self.patrolling = true,
            "stoppatrol" => self.patrolling = false,
            "startbreakablemovement" => self.patrol_breakable = true,
            "stopbreakablemovement" => self.patrol_breakable = false,
            "startpatrolbreakable" => (self.patrol_breakable, self.patrolling) = (true, true),
            "choosefarthestpathpoint" => self.farthest = true,
            "choosenearestpathpoint" => self.farthest = false,
            // As the SDK names them.
            "inputstartleading" => {
                self.lead(true, view.paths);
                self.lead_distance = parameter.trim().parse().unwrap_or(0.);
            }
            "inputstopleading" => self.lead(false, view.paths),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests;
