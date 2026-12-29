//! Keyframe ropes and cables (`move_rope` / `keyframe_rope`), following Source SDK
//! `game/client/c_rope.cpp`, `game/server/rope.cpp`, `public/rope_shared.h`, and
//! `public/rope_physics.cpp`.
//!
//! Each keyframe with a `NextKey` (or `Dangling = 1`) simulates a short chain of nodes in Source
//! units (Z-up) via fixed-step 50 Hz damped Verlet integration, gravity 1500 units/s^2, and
//! three Gauss-Seidel max-length constraint sweeps per step. At map load it pre-simulates to rest
//! and samples static vertex lighting at each node. At runtime the host steps ropes within
//! `rope_wind_dist` with gusts (or while parented endpoints move) and evaluates the Catmull-Rom
//! (or barbed-wire) spline.

use glam::Vec3;
use modkit_core::{parse_vec3, Entity, World};
use std::collections::HashMap;

/// Fixed simulation step in seconds (Source SDK `ROPE_PHYSICS` 50 Hz).
pub const STEP: f32 = 1.0 / 50.0;
/// Rope gravity in Source units/s^2 (Source SDK `public/rope_shared.h` `ROPE_GRAVITY`).
pub const GRAVITY: f32 = 1500.0;
const DAMPING: f32 = 0.98;
const SWEEPS: usize = 3;
/// Constant offset applied to rope length: `Slack 100` matches the straight span.
const SLACK_OFFSET: f32 = -100.0;
/// Initial pre-simulation steps before first draw (5 s rounded up).
pub const INITIAL_STEPS: usize = 251;
/// Squared step displacement threshold below which a windless rope rests.
pub const REST_THRESHOLD: f32 = 0.03;
const MAX_STEPS: usize = 20_000;
const MAX_SUBDIV: usize = 7;
/// Default distance from a rope segment within which wind gusts blow (cvar `rope_wind_dist`).
pub const WIND_DIST: f32 = 1000.0;
/// Peak gust acceleration scale before the `(1 - cos(pi * tau / T))` envelope (units/s^2).
pub const GUST_BASE: f32 = 50.0;

/// Simulated node count for the `Type` key (`None` -> 5, `0` -> 10, `1` -> 4, other -> 2).
pub fn node_count(rope_type: Option<i32>) -> usize {
    match rope_type {
        None => 5,
        Some(0) => 10,
        Some(1) => 4,
        Some(_) => 2,
    }
}

/// Hanging rope simulation between two endpoints in Source units (Z-up).
#[derive(Clone, Debug)]
pub struct RopeSim {
    pub nodes: Vec<Vec3>,
    pub previous: Vec<Vec3>,
    pub link: f32,
    /// Gravity acceleration (units/s^2, Z-up).
    pub gravity: Vec3,
    pub dangling: bool,
    pub subdiv: usize,
    pub barbed: bool,
    /// Wind gusts apply (no `NoWind` key and no `env_wind` entity on the map).
    pub wind: bool,
}

impl RopeSim {
    /// Creates a straight rope between `start` and `end`.
    pub fn new(
        start: Vec3,
        end: Vec3,
        slack: i32,
        nodes: usize,
        gravity: f32,
        dangling: bool,
    ) -> Self {
        let n = nodes.max(2);
        let span = if dangling && start == end {
            0.0
        } else {
            start.distance(end).trunc()
        };
        let link = ((span + slack as f32 + SLACK_OFFSET) / (n - 1) as f32).max(0.0);
        let nodes: Vec<Vec3> = (0..n)
            .map(|i| start.lerp(end, i as f32 / (n - 1) as f32))
            .collect();
        Self {
            previous: nodes.clone(),
            nodes,
            link,
            gravity: Vec3::new(0.0, 0.0, -gravity),
            dangling,
            subdiv: 2,
            barbed: false,
            wind: true,
        }
    }

    /// Advances one fixed `STEP` under `accel` (units/s^2) and returns the largest squared node
    /// displacement.
    pub fn step(&mut self, accel: Vec3) -> f32 {
        let (start, end) = (self.nodes[0], *self.nodes.last().unwrap());
        // Source `CSimplePhysics` Verlet integrates acceleration by `step^2 / 2`.
        let push = accel * STEP * STEP * 0.5;
        for (p, q) in self.nodes.iter_mut().zip(self.previous.iter_mut()) {
            let next = *p + (*p - *q) * DAMPING + push;
            *q = *p;
            *p = next;
        }
        let last = self.nodes.len() - 1;
        for _ in 0..SWEEPS {
            for k in 0..last {
                let d = self.nodes[k] - self.nodes[k + 1];
                let len = d.length();
                if len > self.link {
                    let fix = d * (0.5 * (1.0 - self.link / len));
                    self.nodes[k] -= fix;
                    self.nodes[k + 1] += fix;
                }
            }
            self.nodes[0] = start;
            if !self.dangling {
                self.nodes[last] = end;
            }
        }
        self.nodes
            .iter()
            .zip(&self.previous)
            .map(|(p, q)| p.distance_squared(*q))
            .fold(0.0, f32::max)
    }

    /// Pre-simulates until the rope reaches rest (at least `INITIAL_STEPS`).
    pub fn settle(&mut self) {
        let gravity = self.gravity;
        for _ in 0..INITIAL_STEPS {
            self.step(gravity);
        }
        for _ in INITIAL_STEPS..MAX_STEPS {
            if self.step(gravity) <= REST_THRESHOLD {
                break;
            }
        }
    }

    /// Whether `eye` is within `dist` Source units of the segment connecting the rope's endpoints.
    pub fn in_wind(&self, eye: Vec3, dist: f32) -> bool {
        if !self.wind || dist <= 0.0 {
            return false;
        }
        let (a, b) = (self.nodes[0], *self.nodes.last().unwrap());
        let d = b - a;
        let len_sq = d.length_squared();
        let t = if len_sq > 0.0 {
            ((eye - a).dot(d) / len_sq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        eye.distance(a + d * t) < dist
    }
}

fn eval_catmull_rom(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    p1 + (p2 - p0) * (t * 0.5)
        + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * (t * t * 0.5)
        + (-p0 + p1 * 3.0 - p2 * 3.0 + p3) * (t * t * t * 0.5)
}

/// Evaluates the rendered spline points through `nodes`, returning `(point, node_index, frac)`.
pub fn spline(nodes: &[Vec3], subdiv: usize, barbed: bool) -> Vec<(Vec3, usize, f32)> {
    let s = subdiv.min(MAX_SUBDIV);
    let n = nodes.len();
    let mut out = vec![(nodes[0], 0, 0.0)];
    for i in 0..n - 1 {
        let p0 = nodes[i.saturating_sub(1)];
        let (p1, p2) = (nodes[i], nodes[i + 1]);
        let p3 = nodes[(i + 2).min(n - 1)];
        if barbed {
            for t in [1.5, -0.5, 0.5] {
                out.push((eval_catmull_rom(p0, p1, p2, p3, t), i, t.clamp(0.0, 1.0)));
            }
        } else {
            for k in 1..=s {
                let t = k as f32 / (s + 1) as f32;
                out.push((eval_catmull_rom(p0, p1, p2, p3, t), i, t));
            }
        }
        out.push((p2, i + 1, 0.0));
    }
    out
}

/// Texture V increment per rendered point (`c_rope.cpp` `UpdateVertexBuffer` texcoord step).
pub fn v_step(
    span: f32,
    slack: i32,
    nodes: usize,
    subdiv: usize,
    texture_scale: f32,
    texture_height: f32,
) -> f32 {
    let length = (span.trunc() + slack as f32 + SLACK_OFFSET).max(0.0);
    let points = ((nodes - 1) * subdiv.min(MAX_SUBDIV) + 1) as f32;
    4.0 / texture_scale.max(0.01) * length / points / texture_height.max(1.0)
}

/// Procedural wind gusts (`c_rope.cpp` `ApplyWind`: first gust 1-3 s, length 2-3 s, next in 3-4 s).
#[derive(Clone, Debug)]
pub struct Gusts {
    rng: u64,
    until_next: f32,
    current: Option<(f32, f32, Vec3)>,
}

impl Gusts {
    pub fn new(seed: u64) -> Self {
        let mut g = Self {
            rng: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
            until_next: 0.0,
            current: None,
        };
        g.until_next = g.between(1.0, 3.0);
        g
    }

    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.random()
    }

    /// Returns the wind acceleration over `dt` seconds (units/s^2) and advances internal timers.
    pub fn advance(&mut self, dt: f32) -> Vec3 {
        if self.until_next <= 0.0 {
            let length = self.between(2.0, 3.0);
            let u = Vec3::new(
                self.between(-1.0, 1.0),
                self.between(-1.0, 1.0),
                self.between(-1.0, 1.0),
            )
            .normalize_or_zero();
            let s = self.between(-1.0, 1.0);
            self.current = Some((0.0, length, u * GUST_BASE * s));
            self.until_next += self.between(3.0, 4.0);
        }
        let accel = match self.current {
            Some((tau, length, v)) if tau < length => {
                v * (1.0 - (std::f32::consts::PI * tau / length).cos())
            }
            _ => Vec3::ZERO,
        };
        if let Some((tau, ..)) = self.current.as_mut() {
            *tau += dt;
        }
        self.until_next -= dt;
        accel
    }
}

/// Resolved map rope ready for host mesh creation and wind/parent updates.
#[derive(Clone, Debug)]
pub struct RopeSpec {
    /// The starting keyframe owns this link, independently of either endpoint's parent.
    pub source: Option<usize>,
    pub sim: RopeSim,
    pub width: f32,
    pub slack: i32,
    pub span: f32,
    pub texture_scale: f32,
    pub material: String,
    pub node_light: Vec<Vec3>,
    pub parents: [Option<usize>; 2],
    pub points: Vec<Vec3>,
    pub point_light: Vec<Vec3>,
    pub background: bool,
}

fn num_key(entity: &Entity, name: &str) -> Option<f32> {
    entity.get(name)?.trim().parse::<f32>().ok()
}

pub fn is_rope(entity: &Entity) -> bool {
    let class = entity.class();
    class.eq_ignore_ascii_case("move_rope") || class.eq_ignore_ascii_case("keyframe_rope")
}

fn rope_material_name(entity: &Entity) -> String {
    let raw = entity
        .get("ropematerial")
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            num_key(entity, "ropeshader").map(|s| match s as i32 {
                1 => "cable/rope",
                0 => "cable/cable",
                _ => "cable/chain",
            })
        })
        .unwrap_or("cable/cable");
    raw.trim()
        .replace('\\', "/")
        .to_ascii_lowercase()
        .trim_end_matches(".vmt")
        .trim_start_matches("materials/")
        .to_owned()
}

fn sample_node_light(world: &World, pos: Vec3) -> Vec3 {
    let Some(lighting) = world.lighting.as_ref() else {
        return Vec3::ONE;
    };
    let at = pos + Vec3::Z * 4.0;
    let state = lighting.state_at(at);
    let dirs = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
    let sum: Vec3 = dirs
        .into_iter()
        .map(|d| state.vertex_light(at, d, false))
        .sum();
    (sum / 6.0).clamp(Vec3::ZERO, Vec3::ONE)
}

/// Extracts, settles, and lights all `move_rope` and `keyframe_rope` cables in `world`.
pub fn extract_ropes(world: &World) -> Vec<RopeSpec> {
    // First entity with a given targetname wins, matching Source FindEntityByName.
    let mut by_name: HashMap<String, usize> = HashMap::new();
    for (id, e) in world.entities.iter().enumerate() {
        if let Some(name) = e.get("targetname").filter(|n| !n.is_empty()) {
            by_name.entry(name.to_ascii_lowercase()).or_insert(id);
        }
    }
    let find_entity = |name: &str| by_name.get(&name.to_ascii_lowercase()).copied();
    let entity_origin = |id: usize| {
        world
            .entities
            .get(id)
            .and_then(|e| e.get("origin"))
            .and_then(parse_vec3)
    };
    let parent_of = |id: usize| {
        world
            .entities
            .get(id)
            .and_then(|e| e.get("parentname"))
            .filter(|p| !p.trim().is_empty())
            .and_then(find_entity)
    };
    let has_env_wind = world
        .entities
        .iter()
        .any(|e| e.class().eq_ignore_ascii_case("env_wind"));

    let mut out = Vec::new();
    for (start_id, e) in world.entities.iter().enumerate() {
        if !is_rope(e) {
            continue;
        }
        let Some(start) = e.get("origin").and_then(parse_vec3) else {
            continue;
        };
        let end_id = e
            .get("nextkey")
            .filter(|n| !n.is_empty())
            .and_then(find_entity);
        let dangling = num_key(e, "dangling").is_some_and(|v| v != 0.0);
        let (end, end_origin) = match end_id.and_then(|id| entity_origin(id).map(|o| (id, o))) {
            Some((id, o)) => (Some(id), o),
            None if dangling => (None, start),
            None => continue,
        };
        let slack = num_key(e, "slack").unwrap_or(0.0) as i32;
        let nodes = node_count(num_key(e, "type").map(|t| t as i32));
        let subdiv = num_key(e, "subdiv")
            .map(|s| s.max(0.0) as usize)
            .unwrap_or(2);
        let width = num_key(e, "width").unwrap_or(2.0).max(0.0);
        let texture_scale = num_key(e, "texturescale").unwrap_or(4.0);
        let barbed = num_key(e, "barbed").is_some_and(|v| v != 0.0);
        let no_wind = num_key(e, "nowind").is_some_and(|v| v != 0.0);

        let mut sim = RopeSim::new(start, end_origin, slack, nodes, GRAVITY, end.is_none());
        sim.subdiv = subdiv;
        sim.barbed = barbed;
        sim.wind = !has_env_wind && !no_wind;
        sim.settle();

        let node_light: Vec<Vec3> = sim
            .nodes
            .iter()
            .map(|p| sample_node_light(world, *p))
            .collect();
        let evaluated = spline(&sim.nodes, subdiv, barbed);
        let points = evaluated.iter().map(|(p, ..)| *p).collect();
        let point_light = evaluated
            .iter()
            .map(|(_, node, t)| {
                let next = node_light[(*node + 1).min(nodes - 1)];
                node_light[*node].lerp(next, *t)
            })
            .collect();
        let span = if end.is_some() {
            start.distance(end_origin)
        } else {
            0.0
        };
        out.push(RopeSpec {
            source: Some(start_id),
            sim,
            width,
            slack,
            span,
            texture_scale,
            material: rope_material_name(e),
            node_light,
            parents: [parent_of(start_id), end.and_then(parent_of)],
            points,
            point_light,
            background: world.background_entities.contains(&start_id),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settled_rope_sags_and_gusts_sway_middle_nodes() {
        let mut r = RopeSim::new(Vec3::ZERO, Vec3::X * 256.0, 132, 5, GRAVITY, false);
        assert!((r.link - 72.0).abs() < 1e-4);
        r.settle();
        let settled = r.nodes.clone();
        assert!(settled[2].z < -10.0, "expected sag, got {:?}", settled[2]);
        assert!(r.step(r.gravity) <= REST_THRESHOLD);

        for _ in 0..200 {
            r.step(r.gravity + Vec3::Y * 2.0 * GUST_BASE);
        }
        assert!(r.nodes[2].y.abs() > 0.5);
        assert_eq!((r.nodes[0], r.nodes[4]), (settled[0], settled[4]));
    }

    #[test]
    fn wind_culls_by_distance_and_flag() {
        let mut r = RopeSim::new(Vec3::ZERO, Vec3::X * 200.0, 50, 5, GRAVITY, false);
        assert!(r.in_wind(Vec3::new(100.0, 500.0, 0.0), WIND_DIST));
        assert!(!r.in_wind(Vec3::new(100.0, WIND_DIST + 1.0, 0.0), WIND_DIST));
        assert!(!r.in_wind(Vec3::new(100.0, 0.0, 0.0), 0.0));
        r.wind = false;
        assert!(!r.in_wind(Vec3::new(100.0, 0.0, 0.0), WIND_DIST));
    }

    #[test]
    fn gusts_respect_timing_and_peak_envelope() {
        let mut g = Gusts::new(7);
        assert!((1.0..=3.0).contains(&g.until_next));
        let first = g.until_next;
        let mut t = 0.0;
        while t + STEP < first {
            assert_eq!(g.advance(STEP), Vec3::ZERO);
            t += STEP;
        }
        let mut peak = 0.0f32;
        let mut blew = 0.0f32;
        for _ in 0..(3.2 / STEP) as usize {
            let a = g.advance(STEP);
            peak = peak.max(a.length());
            if a != Vec3::ZERO {
                blew += STEP;
            }
        }
        assert!(peak > 0.0 && peak <= 2.0 * GUST_BASE + 1e-4, "{peak}");
        assert!((1.9..=3.1).contains(&blew), "{blew}");
    }

    #[test]
    fn spline_counts_and_barbed_points() {
        let nodes = vec![Vec3::ZERO, Vec3::X * 100.0, Vec3::X * 200.0];
        let smooth = spline(&nodes, 2, false);
        assert_eq!(smooth.len(), 7);
        let barbed = spline(&nodes, 2, true);
        assert_eq!(barbed.len(), 9);
    }

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn extract_ropes_resolves_nextkey_dangling_parents_and_materials() {
        let mut world = World::default();
        world.entities.push(entity(&[
            ("classname", "func_door"),
            ("targetname", "door_mover"),
            ("origin", "0 0 0"),
        ]));
        world.entities.push(entity(&[
            ("classname", "move_rope"),
            ("origin", "0 0 100"),
            ("NextKey", "k1"),
            ("Slack", "128"),
            ("RopeMaterial", "cable\\cable.vmt"),
            ("parentname", "door_mover"),
        ]));
        world.entities.push(entity(&[
            ("classname", "keyframe_rope"),
            ("targetname", "k1"),
            ("origin", "200 0 100"),
            ("Dangling", "1"),
            ("RopeShader", "1"),
            ("NoWind", "1"),
        ]));
        let ropes = extract_ropes(&world);
        assert_eq!(ropes.len(), 2);
        assert_eq!(ropes[0].source, Some(1));
        assert_eq!(ropes[1].source, Some(2));
        assert_eq!(ropes[0].material, "cable/cable");
        assert_eq!(ropes[0].parents, [Some(0), None]);
        assert!(!ropes[0].sim.dangling);
        assert!(ropes[0].sim.wind);
        assert_eq!(ropes[1].material, "cable/rope");
        assert!(ropes[1].sim.dangling);
        assert!(!ropes[1].sim.wind);
    }
}
