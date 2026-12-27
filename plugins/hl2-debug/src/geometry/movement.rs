//! `debug_geometry 3`: what NPCs move by. The nodes of the map's network and the links between
//! them, the box each NPC moves with, and what it runs into, stands on or is touched by.

use super::outline::{edges_seen, label, segment};
use super::shape::{Pose, Shape, box_edges, brush_edges};
use super::{Camera, Survey};
use glam::{Mat4, Vec2, Vec3};
use hl2_map_edit::geometry::Aabb;
use hl2_simulation::npc::network::{
    Graph, LinkState, NODE_AIR, NODE_CLIMB, NODE_GROUND, Node, Way,
};
use hl2_simulation::physics::npc_contacts::Solid;
use modkit_core::World;

/// Nodes and NPCs farther than this are left out; nodes and links fade towards it.
const NODE_RANGE: f32 = 1024.;
const NPC_RANGE: f32 = 2048.;
/// From here on they fade, down to this alpha at the end of the range.
const FADE_FROM: f32 = 256.;
const FAINT: f32 = 0.2;
/// Whether something hides a node is asked for one part in this many a frame.
const PARTS: usize = 8;
/// Half a node's mark, and how far one on the ground is lifted off it.
const NODE_HALF: f32 = 5.;
const NODE_LIFT: f32 = 4.;
/// A climb node points where it faces.
const FACING: f32 = 16.;

/// What a line stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ink {
    /// Nodes and links by the way they are travelled.
    Ground,
    Air,
    Climb,
    Jump,
    /// A link an NPC just failed on, and one that is switched off.
    Stale,
    Off,
    /// An NPC's box.
    Npc,
    /// What an NPC stands on, what physics presses against it, what ended its move.
    Footing,
    Touching,
    Stopped,
}

/// A line on the image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub ends: [Vec2; 2],
    pub ink: Ink,
    pub alpha: f32,
}

/// One NPC as it moves.
#[derive(Clone, Debug)]
pub struct Mover {
    /// Its box in the world.
    pub bounds: Aabb,
    /// What it is in contact with, and how.
    pub contacts: Vec<(Ink, Solid)>,
}

/// What the mode looks at in one frame.
pub struct Scene<'a> {
    pub world: &'a World,
    pub network: Option<&'a Graph>,
    pub link_state: &'a dyn Fn(usize) -> LinkState,
    pub movers: &'a [Mover],
    /// Where any entity is, also one that is not drawn.
    pub pose: Pose<'a>,
    /// Whether nothing hides one point from another.
    pub clear: &'a dyn Fn(Vec3, Vec3) -> bool,
}

/// What the mode knows between frames.
#[derive(Default)]
pub struct Movement {
    /// The map and its counts of nodes and links.
    stamp: (String, [usize; 2]),
    tick: usize,
    /// The nodes nothing hid when they were last looked for.
    seen: Vec<bool>,
    /// How each link is travelled, with its ends.
    links: Vec<Option<(Way, [usize; 2])>>,
    lines: Vec<Line>,
    labels: Vec<(Vec2, String)>,
}

impl Movement {
    fn update(&mut self, world: &World, network: Option<&Graph>) {
        let counts = network.map_or([0, 0], |g| [g.nodes.len(), g.links.len()]);
        if self.stamp.0 == world.name && self.stamp.1 == counts {
            return;
        }
        self.stamp = (world.name.clone(), counts);
        self.seen = vec![false; counts[0]];
        let links = network.into_iter().flat_map(|g| &g.links);
        let ends = |a: usize, b: usize| (a.max(b) < counts[0]).then_some([a, b]);
        self.links = links
            .map(|l| Some((Way::of_any(l)?.1, ends(l.source, l.destination)?)))
            .collect();
        // The first frame looks for all of them.
        self.tick = 0;
    }

    fn line(&mut self, camera: &Camera, [a, b]: [Vec3; 2], ink: Ink, alpha: f32) {
        let Some(ends) = segment(camera, a, b) else {
            return;
        };
        let [w, h] = camera.size.map(|v| v as f32);
        let (low, high) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        if high.x >= 0. && high.y >= 0. && low.x <= w && low.y <= h {
            self.lines.push(Line { ends, ink, alpha });
        }
    }

    fn network(&mut self, scene: &Scene, camera: &Camera) {
        let Some(graph) = scene.network else {
            return;
        };
        let first = self.tick == 0;
        self.tick += 1;
        let part = self.tick % PARTS;
        for (n, node) in graph.nodes.iter().enumerate() {
            let Some(at) = place(node) else {
                self.seen[n] = false;
                continue;
            };
            let distance = at.distance(camera.origin);
            if distance > NODE_RANGE {
                self.seen[n] = false;
                continue;
            }
            if first || n % PARTS == part {
                self.seen[n] = (scene.clear)(camera.origin, at);
            }
            if self.seen[n] {
                self.node(camera, node, at, faded(distance));
            }
        }
        for index in 0..self.links.len() {
            let Some((way, [a, b])) = self.links[index] else {
                continue;
            };
            if !self.seen[a] && !self.seen[b] {
                continue;
            }
            let (Some(from), Some(to)) = (place(&graph.nodes[a]), place(&graph.nodes[b])) else {
                continue;
            };
            let ink = match ((scene.link_state)(index), way) {
                (LinkState::Off, _) => Ink::Off,
                (LinkState::Stale, _) => Ink::Stale,
                (LinkState::Open, Way::Ground) => Ink::Ground,
                (LinkState::Open, Way::Jump) => Ink::Jump,
                (LinkState::Open, Way::Climb) => Ink::Climb,
                (LinkState::Open, Way::Fly) => Ink::Air,
            };
            let nearest = from.distance(camera.origin).min(to.distance(camera.origin));
            self.line(camera, [from, to], ink, faded(nearest));
        }
    }

    /// A node's mark: a square on the ground, a box in the air, a box with a pointer on a ladder.
    fn node(&mut self, camera: &Camera, node: &Node, at: Vec3, alpha: f32) {
        let ink = match node.node_type {
            NODE_AIR => Ink::Air,
            NODE_CLIMB => Ink::Climb,
            _ => Ink::Ground,
        };
        if ink == Ink::Ground {
            let corner = |x: f32, y: f32| at + Vec3::new(x, y, 0.) * NODE_HALF;
            let corners = [
                corner(-1., -1.),
                corner(1., -1.),
                corner(1., 1.),
                corner(-1., 1.),
            ];
            for i in 0..4 {
                self.line(camera, [corners[i], corners[(i + 1) % 4]], ink, alpha);
            }
            return;
        }
        for edge in box_edges(Aabb {
            min: at - NODE_HALF,
            max: at + NODE_HALF,
        }) {
            self.line(camera, edge, ink, alpha);
        }
        if ink == Ink::Climb {
            let (sin, cos) = node.yaw.to_radians().sin_cos();
            let ahead = at + Vec3::new(cos, sin, 0.) * FACING;
            self.line(camera, [at, ahead], ink, alpha);
        }
    }
}

/// Where a node is drawn; `None` for one of no use (deleted, in water).
fn place(node: &Node) -> Option<Vec3> {
    let lift = match node.node_type {
        NODE_GROUND => NODE_LIFT,
        NODE_AIR | NODE_CLIMB => 0.,
        _ => return None,
    };
    // Its place for a person's hull, which comes first.
    Some(node.origin + Vec3::Z * (node.hull_z_offsets[0] + lift))
}

fn faded(distance: f32) -> f32 {
    let far = ((distance - FADE_FROM) / (NODE_RANGE - FADE_FROM)).clamp(0., 1.);
    1. - far * (1. - FAINT)
}

impl Survey {
    /// What `debug_geometry 3` draws for this camera, the most telling lines last, and the names
    /// of what ended moves. `look` with the same world comes first.
    pub fn movement(&mut self, scene: &Scene, camera: &Camera) -> (&[Line], &[(Vec2, String)]) {
        let mut movement = std::mem::take(&mut self.movement);
        movement.lines.clear();
        movement.labels.clear();
        movement.update(scene.world, scene.network);
        movement.network(scene, camera);
        let mut met: Vec<(Shape, Ink)> = Vec::new();
        for mover in scene.movers {
            if !in_sight(scene, camera, mover.bounds) {
                continue;
            }
            for edge in box_edges(mover.bounds) {
                movement.line(camera, edge, Ink::Npc, 1.);
            }
            let shapes = mover.contacts.iter();
            met.extend(
                shapes.filter_map(|&(ink, solid)| Some((self.shape_of(scene, solid)?, ink))),
            );
        }
        // Each once, as the most telling of its contacts, and those last.
        met.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
        met.dedup_by_key(|(shape, _)| *shape);
        met.sort_by_key(|(_, ink)| *ink);
        for (shape, ink) in met {
            let segments = self.contact_segments(scene, camera, shape);
            if ink == Ink::Stopped {
                movement.labels.extend(label(scene.world, shape, &segments));
            }
            let lines = segments.into_iter().map(|ends| Line {
                ends,
                ink,
                alpha: 1.,
            });
            movement.lines.extend(lines);
        }
        self.movement = movement;
        (&self.movement.lines, &self.movement.labels)
    }

    /// Something an NPC met, among what can be outlined.
    fn shape_of(&self, scene: &Scene, solid: Solid) -> Option<Shape> {
        match solid {
            Solid::Brush(i) => Some(Shape::Brush(i)),
            Solid::StaticProp(n) => Some(Shape::Prop(n)),
            Solid::Entity(id) if self.index.npcs.contains_key(&id) => Some(Shape::Npc(id)),
            Solid::Entity(id) if brush_model(scene.world, id).is_some() => Some(Shape::Entity(id)),
            Solid::Entity(id) => {
                let mut instances = scene.world.model_instances.iter();
                let index = instances.position(|i| i.entity == Some(id))?;
                Some(Shape::Prop(index))
            }
            Solid::Player | Solid::Unnamed => None,
        }
    }

    fn contact_segments(&self, scene: &Scene, camera: &Camera, shape: Shape) -> Vec<[Vec2; 2]> {
        let edges = match shape {
            // Also the brushes nobody sees: a clip brush is what most needs showing.
            Shape::Entity(id) => {
                let brushes = brush_model(scene.world, id).into_iter();
                let brushes = brushes.flat_map(|m| &m.brushes);
                brushes.flat_map(brush_edges).collect()
            }
            _ => self.index.edges(scene.world, shape),
        };
        let frame = self.index.frame(scene.world, shape, scene.pose);
        let Some(frame) = frame else {
            return Vec::new();
        };
        let place = |frame: Mat4, edge: [Vec3; 2]| edge.map(|p| frame.transform_point3(p));
        edges_seen(camera, edges.into_iter().map(|edge| place(frame, edge)))
    }
}

/// The brushes of an entity whose model is one of the map's.
fn brush_model(world: &World, id: usize) -> Option<&modkit_core::BrushModel> {
    let model = world.entities.get(id)?.get("model")?;
    let model: usize = model.strip_prefix('*')?.parse().ok()?;
    world.brush_models.iter().find(|m| m.id == model)
}

/// Whether an NPC is near, on the image, and its head, middle or feet in view.
fn in_sight(scene: &Scene, camera: &Camera, b: Aabb) -> bool {
    let centre = (b.min + b.max) / 2.;
    centre.distance(camera.origin) <= NPC_RANGE
        && camera.sees((b.min, b.max))
        && [centre.z, b.max.z - 2., b.min.z + 2.]
            .into_iter()
            .any(|z| (scene.clear)(camera.origin, centre.with_z(z)))
}

#[cfg(test)]
mod tests;
