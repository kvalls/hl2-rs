//! What light meets in the edited world: the solid brushes (with the sky their sides show), the
//! terrain, the static props, and the lit faces that hand light on.

use super::doors::{Doors, Numbers, Open};
use super::props::Props;
use crate::geometry::Aabb;
use crate::miniature::Miniature;
use glam::{Vec2, Vec3};
use hl2_map_edit::{baked, sky};
use modkit_core::{Brush, Entity, StyledLightmap, Surface, World, look};
use std::collections::{BTreeMap, BTreeSet};

/// Solid, opaque and moveable contents stop light (Source SDK `public/bspflags.h`, MASK_OPAQUE).
const OPAQUE: u32 = 0x4081;
/// How far a face may lie from the side of the brush it belongs to, along a ray.
const SKIN: f32 = 2.;
/// Longer than any line through a map.
pub(super) const FAR: f32 = 1e5;
/// A brush entity with this key casts shadows, as the map compiler has it.
pub(crate) const CASTS: &str = "vrad_brush_cast_shadows";

/// Boxes in a tree, for rays.
struct Tree {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

struct Node {
    bounds: Aabb,
    /// Its two children, or the span of `order` it holds.
    span: (u32, u32),
    leaf: bool,
}

impl Tree {
    fn new(boxes: &[Aabb]) -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            order: (0..boxes.len() as u32).collect(),
        };
        if !boxes.is_empty() {
            let mut order = std::mem::take(&mut tree.order);
            tree.split(boxes, &mut order, 0);
            tree.order = order;
        }
        tree
    }

    fn split(&mut self, boxes: &[Aabb], order: &mut [u32], first: u32) -> u32 {
        let bounds = order.iter().map(|&i| boxes[i as usize]);
        let bounds = bounds.reduce(union).expect("a box");
        let me = self.nodes.len();
        let end = first + order.len() as u32;
        self.nodes.push(Node {
            bounds,
            span: (first, end),
            leaf: true,
        });
        if order.len() > 4 {
            let half = cut(boxes, order);
            let (low, high) = order.split_at_mut(half);
            let low = self.split(boxes, low, first);
            let high = self.split(boxes, high, first + half as u32);
            self.nodes[me].span = (low, high);
            self.nodes[me].leaf = false;
        }
        me as u32
    }

    /// Offers `visit` every box the ray enters before `limit`, which it returns anew.
    fn ray(
        &self,
        (from, along): (Vec3, Vec3),
        mut limit: f32,
        mut visit: impl FnMut(usize, f32) -> f32,
    ) {
        let enters = |node: u32, limit: f32| {
            let bounds = self.nodes[node as usize].bounds;
            bounds.ray_entry(from, along, limit)
        };
        let mut stack = Vec::with_capacity(64);
        if !self.nodes.is_empty() && enters(0, limit).is_some() {
            stack.push((0, 0.));
        }
        while let Some((node, at)) = stack.pop() {
            if at > limit {
                continue;
            }
            let node = &self.nodes[node as usize];
            if node.leaf {
                for &i in &self.order[node.span.0 as usize..node.span.1 as usize] {
                    limit = visit(i as usize, limit);
                }
                continue;
            }
            let (a, b) = node.span;
            let mut next = [(a, enters(a, limit)), (b, enters(b, limit))];
            // The nearer one comes off the stack first.
            if next[0].1 < next[1].1 {
                next.swap(0, 1);
            }
            for (child, at) in next {
                stack.extend(at.map(|at| (child, at)));
            }
        }
    }
}

/// Sorts boxes along the axis and returns the place to part them where rays will meet the fewest:
/// the least surface times boxes on both sides.
fn cut(boxes: &[Aabb], order: &mut [u32]) -> usize {
    let sort = |order: &mut [u32], axis: usize| {
        let middle = |i: u32| boxes[i as usize].min[axis] + boxes[i as usize].max[axis];
        order.sort_unstable_by(|&a, &b| middle(a).total_cmp(&middle(b)).then(a.cmp(&b)));
    };
    let surface = |b: Aabb| {
        let size = b.max - b.min;
        size.x * size.y + size.y * size.z + size.z * size.x
    };
    let mut best = (f32::MAX, 0, order.len() / 2);
    for axis in 0..3 {
        sort(order, axis);
        let sides = |ids: &mut dyn Iterator<Item = &u32>| -> Vec<f32> {
            let grown = ids.scan(None, |all: &mut Option<Aabb>, &i| {
                let b = boxes[i as usize];
                let b = all.map_or(b, |a| union(a, b));
                *all = Some(b);
                Some(surface(b))
            });
            grown.collect()
        };
        let (low, high) = (sides(&mut order.iter()), sides(&mut order.iter().rev()));
        for at in 1..order.len() {
            let rest = order.len() - at;
            // Boxes in one place part in the middle.
            let uneven = 1. + 1e-3 * (at.abs_diff(rest) as f32 / order.len() as f32);
            let cost = (low[at - 1] * at as f32 + high[rest - 1] * rest as f32) * uneven;
            if cost < best.0 {
                best = (cost, axis, at);
            }
        }
    }
    sort(order, best.1);
    best.2
}

fn union(a: Aabb, b: Aabb) -> Aabb {
    Aabb {
        min: a.min.min(b.min),
        max: a.max.max(b.max),
    }
}

/// A brush or a piece of a static prop, which stops light.
#[derive(Clone)]
pub(super) struct Solid {
    /// Normal, distance, and whether the side shows the sky.
    sides: Vec<(Vec3, f32, bool)>,
    /// A prop's: a face may go on inside it, where it is dark.
    prop: bool,
}

impl Solid {
    fn new(brush: &Brush, materials: &[String], by: Vec3) -> Option<(Self, Aabb)> {
        let bounds = Aabb::enclosing(brush).filter(|b| !b.is_empty())?;
        let sides = brush.planes.iter().enumerate().map(|(i, plane)| {
            let shows_sky = materials.get(i).is_some_and(|m| sky::is_sky(m));
            (
                plane.normal,
                plane.distance + plane.normal.dot(by),
                shows_sky,
            )
        });
        let bounds = Aabb {
            min: bounds.min + by,
            max: bounds.max + by,
        };
        let sides = sides.collect();
        (brush.contents & OPAQUE != 0)
            .then_some((Self { sides, prop: false }, bounds.expanded(0.1)))
    }

    pub(super) fn prop(sides: Vec<(Vec3, f32)>) -> Self {
        let sides = sides.into_iter().map(|(normal, at)| (normal, at, false));
        Self {
            sides: sides.collect(),
            prop: true,
        }
    }

    /// Where a ray from outside enters, and whether the side there shows the sky.
    fn entry(&self, from: Vec3, along: Vec3, limit: f32) -> Option<(f32, bool)> {
        let (mut enter, mut exit, mut shows_sky) = (f32::NEG_INFINITY, limit, false);
        for &(normal, distance, is_sky) in &self.sides {
            let (gap, speed) = (normal.dot(from) - distance, normal.dot(along));
            if speed.abs() < 1e-7 {
                if gap > 0. {
                    return None;
                }
                continue;
            }
            let t = -gap / speed;
            if speed < 0. {
                if t > enter {
                    (enter, shows_sky) = (t, is_sky);
                }
            } else {
                exit = exit.min(t);
            }
        }
        if self.prop {
            enter = enter.max(0.);
        }
        (enter >= 0. && enter < exit).then_some((enter, shows_sky))
    }
}

/// What a lit face hands on: its place in the map's own baked light, or the one being baked.
#[derive(Clone, Copy)]
pub(super) enum Glow {
    Map { page: usize, uv: [Vec2; 3] },
    New { slot: usize },
}

pub(super) struct Face {
    corners: [Vec3; 3],
    normal: Vec3,
    pub(super) glow: Glow,
    /// Share of the light it gives back.
    pub(super) reflects: Vec3,
    /// Of a look, the light it shows whatever falls on it.
    shines: Option<f32>,
    /// The closed door it is on.
    door: Option<u16>,
    /// It stops light by itself, as terrain has no brush, and no more than that: the same face
    /// is there to hand light on.
    blocks: bool,
}

impl Face {
    fn hit(&self, from: Vec3, along: Vec3) -> Option<f32> {
        let (a, b) = (
            self.corners[1] - self.corners[0],
            self.corners[2] - self.corners[0],
        );
        let h = along.cross(b);
        let det = a.dot(h);
        if det.abs() < 1e-8 {
            return None;
        }
        let s = from - self.corners[0];
        let u = s.dot(h) / det;
        let q = s.cross(a);
        let v = along.dot(q) / det;
        let inside = u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002;
        inside.then(|| b.dot(q) / det)
    }
    /// Lightmap coordinates of a point on it, in the map's own light.
    fn light_uv(&self, uv: [Vec2; 3], p: Vec3) -> Vec2 {
        let w = baked::weights(self.corners, p);
        (0..3).map(|i| uv[i] * w[i].clamp(0., 1.)).sum()
    }
}

/// What a look along a ray ends at.
pub(super) enum Seen<'a> {
    Sky,
    Face(&'a Face, Vec3),
    /// A side with no light of its own, or nothing at all.
    Dark,
}

pub(super) struct Scene<'a> {
    world: &'a World,
    solids: Vec<Solid>,
    solid_tree: Tree,
    /// The leaves of doors that let no light through, closed, with the door's number.
    leaves: Vec<(u16, Solid, Aabb)>,
    doors: usize,
    /// The styles of steady light through doors that the world has already, and the records of
    /// faces on each page that have any.
    opens: BTreeMap<u16, Open>,
    passages: BTreeMap<usize, Vec<usize>>,
    faces: Vec<Face>,
    face_tree: Tree,
    /// Faces that glow and are seen through: they stop no ray and add their light to it.
    lamps: Vec<Face>,
    /// Reflectivity of a material the map has none for: the middle of those it has.
    usual: Vec3,
    /// The map's 3D skybox: its sky camera and the space it takes.
    skybox: Option<(Miniature, Aabb)>,
}

/// What of a world an extension changes.
pub(super) struct Shape<'a> {
    pub(super) brushes: &'a [Brush],
    pub(super) materials: &'a [Vec<String>],
    pub(super) surfaces: &'a [Surface],
    pub(super) entities: &'a [Entity],
    /// Its static props that are gone.
    pub(super) gone: &'a BTreeSet<usize>,
}

impl<'a> Shape<'a> {
    pub(super) fn of(world: &'a World) -> Self {
        Self {
            brushes: &world.brushes,
            materials: &world.brush_side_materials,
            surfaces: &world.surfaces,
            entities: &world.entities,
            gone: &world.removed_static_props,
        }
    }
}

impl<'a> Scene<'a> {
    /// The world as `shape` has it, with `new` (a slot and its surface) among its faces.
    pub(super) fn new(
        world: &'a World,
        (shape, props): (&Shape, &Props),
        new: &[(usize, usize)],
    ) -> Self {
        let materials = shape.materials.iter().map(Vec::as_slice);
        let materials = materials.chain(std::iter::repeat(&[][..]));
        let solids = shape.brushes.iter().zip(materials);
        let solids = solids.filter_map(|(b, m)| Solid::new(b, m, Vec3::ZERO));
        let doors = Doors::of(&world.entities);
        let is_door = |e: &&Entity| doors.number(e).is_some();
        let casters = shape.entities.iter().filter(|e| !is_door(e));
        let casters = casters.flat_map(|e| self::casters(world, e));
        let (solids, boxes): (Vec<_>, Vec<_>) = solids
            .chain(casters)
            .chain(props.without(shape.gone))
            .unzip();
        let leaves = shape
            .entities
            .iter()
            .filter_map(|e| Some((doors.number(e)?, e)));
        let leaves = leaves.flat_map(|(door, e)| {
            self::casters(world, e)
                .into_iter()
                .map(move |(solid, bounds)| (door, solid, bounds))
        });
        let mut scene = Self {
            world,
            leaves: leaves.collect(),
            doors: doors.count(),
            opens: BTreeMap::new(),
            passages: BTreeMap::new(),
            solids,
            solid_tree: Tree::new(&boxes),
            faces: Vec::new(),
            lamps: Vec::new(),
            face_tree: Tree::new(&[]),
            usual: middle(world.reflectivity.values()),
            skybox: skybox(world),
        };
        if scene.doors > 0 {
            scene.opens = Numbers::of(world).steady();
            let records = world.lightmap_styles.iter().enumerate();
            for (i, record) in records {
                if record
                    .styles
                    .iter()
                    .any(|(s, _)| scene.opens.contains_key(s))
                {
                    scene.passages.entry(record.page).or_default().push(i);
                }
            }
        }
        for surface in shape.surfaces {
            scene.add(surface, None, false);
        }
        for surface in &world.terrain {
            scene.add(surface, None, true);
        }
        for &(slot, surface) in new {
            scene.add(&shape.surfaces[surface], Some(slot), false);
        }
        let boxes = scene.faces.iter().map(|f| Aabb {
            min: f.corners[0].min(f.corners[1]).min(f.corners[2]) - 0.1,
            max: f.corners[0].max(f.corners[1]).max(f.corners[2]) + 0.1,
        });
        scene.face_tree = Tree::new(&boxes.collect::<Vec<_>>());
        scene
    }

    fn add(&mut self, surface: &Surface, slot: Option<usize>, blocks: bool) {
        if surface.background || slot.is_none() && surface.lightmap.is_none() && !blocks {
            return;
        }
        let reflects = self.reflects(&surface.material);
        let shines = shines(surface);
        let opacity = look::of(&surface.material).and_then(|l| l.opacity);
        // How much of its light a face gives that is seen through.
        let lamp = shines.zip(opacity.filter(|o| *o < 1.)).map(|(s, o)| s * o);
        let to = match lamp {
            Some(_) => &mut self.lamps,
            None => &mut self.faces,
        };
        for triangle in surface.indices.as_chunks::<3>().0 {
            let at = triangle.map(|i| &surface.vertices[i as usize]);
            if at[0].skin.is_some() {
                continue;
            }
            let glow = match (slot, surface.lightmap) {
                (Some(slot), _) => Glow::New { slot },
                (None, page) => Glow::Map {
                    page: page.unwrap_or(usize::MAX),
                    uv: at.map(|v| v.light_uv),
                },
            };
            let corners = at.map(|v| v.position);
            let on = |(_, solid, b): &&(u16, Solid, Aabb)| {
                // Model leaves have no lightmapped faces of their own.
                if solid.prop {
                    return false;
                }
                let b = b.expanded(0.2);
                corners
                    .iter()
                    .all(|p| p.cmpge(b.min).all() && p.cmple(b.max).all())
            };
            let door = self.leaves.iter().find(on).map(|(door, ..)| *door);
            to.push(Face {
                corners,
                normal: at[0].normal,
                glow,
                reflects,
                shines: lamp.or(shines),
                door,
                blocks,
            });
        }
    }

    fn reflects(&self, material: &str) -> Vec3 {
        let known = &self.world.reflectivity;
        let base = look::base(material);
        let found = known.get(base);
        let found = found.or_else(|| known.get(&base.to_ascii_lowercase()));
        let tint = look::of(material).map_or(Vec3::ONE, |l| l.linear_tint());
        found.copied().unwrap_or(self.usual) * tint
    }

    /// How many doors there are that let no light through when closed.
    pub(super) fn doors(&self) -> usize {
        self.doors
    }

    /// The room the closed leaves take.
    pub(super) fn leaves(&self) -> impl Iterator<Item = Aabb> {
        self.leaves.iter().map(|(_, _, bounds)| *bounds)
    }

    /// Whether a ray may meet a closed leaf before `limit`.
    pub(super) fn meets_leaf(&self, (from, along): (Vec3, Vec3), limit: f32) -> bool {
        let mut leaves = self.leaves.iter();
        leaves.any(|(_, _, bounds)| bounds.ray_entry(from, along, limit).is_some())
    }

    /// The nearest thing that stops the ray before `limit` with every door closed: how far, and
    /// whether it is the sky.
    fn stop(&self, ray: (Vec3, Vec3), limit: f32) -> Option<(f32, bool)> {
        self.stop_past(ray, limit, Open::NO).map(|s| (s.0, s.1))
    }

    /// The same past the `open` doors, and the closed one that stops it, if one does.
    fn stop_past(
        &self,
        ray: (Vec3, Vec3),
        limit: f32,
        open: Open,
    ) -> Option<(f32, bool, Option<u16>)> {
        let mut found = None;
        self.solid_tree.ray(ray, limit, |i, limit| {
            match self.solids[i].entry(ray.0, ray.1, limit) {
                Some((t, sky)) => {
                    found = Some((t, sky));
                    t
                }
                None => limit,
            }
        });
        let limit = found.map_or(limit, |(t, _)| t);
        self.face_tree.ray(ray, limit, |i, limit| {
            let face = &self.faces[i];
            let hit = face.blocks.then(|| face.hit(ray.0, ray.1)).flatten();
            match hit.filter(|t| (0.01..limit).contains(t)) {
                Some(t) => {
                    found = Some((t, false));
                    t
                }
                None => limit,
            }
        });
        let mut shut = None;
        for (door, leaf, bounds) in self.leaves.iter().filter(|(d, ..)| !open.has(*d)) {
            let limit = found.map_or(limit, |(t, _)| t);
            let near = bounds.ray_entry(ray.0, ray.1, limit);
            if let Some((t, _)) = near.and_then(|_| leaf.entry(ray.0, ray.1, limit)) {
                (found, shut) = (Some((t, false)), Some(*door));
            }
        }
        // A room may have its wall or ceiling on a brush of the sky shell: the face there is
        // what a ray meets, not the sky.
        found.map(|(t, sky)| (t, sky && self.met(ray, t, open).is_none(), shut))
    }

    /// The doors that have to be open for a ray to get to the sky, or to `limit`; `None` if it
    /// does not then either.
    pub(super) fn passes(&self, ray: (Vec3, Vec3), limit: Option<f32>) -> Option<Open> {
        let mut open = Open::NO;
        loop {
            match self.stop_past(ray, limit.unwrap_or(FAR), open) {
                None => return limit.map(|_| open),
                Some((_, true, _)) => return limit.is_none().then_some(open),
                Some((_, _, door)) => open = open.with(door?)?,
            }
        }
    }

    /// The face a ray meets on the side that stops it at `t`, and where.
    fn met(&self, (from, along): (Vec3, Vec3), t: f32, open: Open) -> Option<(&Face, Vec3)> {
        let from = from + along * (t - SKIN);
        let mut found = None;
        self.face_tree.ray((from, along), 2. * SKIN, |i, limit| {
            let face = &self.faces[i];
            let gone = face.door.is_some_and(|door| open.has(door));
            let faces_us = !gone && !face.blocks && face.normal.dot(along) < 0.;
            let ours = |x: &f32| faces_us && (0. ..limit).contains(x);
            match face.hit(from, along).filter(ours) {
                Some(x) => {
                    found = Some((face, from + along * x));
                    x
                }
                None => limit,
            }
        });
        found
    }

    /// How far a ray gets.
    pub(super) fn end(&self, from: Vec3, along: Vec3) -> f32 {
        self.stop((from, along), FAR).map_or(FAR, |(t, _)| t)
    }

    /// The doors that have to be open for a ray to reach the sky, if it can.
    pub(super) fn sees_sky(&self, from: Vec3, along: Vec3) -> Option<Open> {
        let open = self.passes((from, along), None)?;
        (!self.hidden_by_skybox(from, along)).then_some(open)
    }

    /// Whether the 3D skybox stands between a place of the map and the sky. The map compiler
    /// continues such a ray from where the sky camera shows the place it started.
    fn hidden_by_skybox(&self, from: Vec3, along: Vec3) -> bool {
        let Some((camera, space)) = &self.skybox else {
            return false;
        };
        let inside = from.cmpge(space.min).all() && from.cmple(space.max).all();
        !inside && self.passes((camera.placed(from), along), None).is_none()
    }

    /// The doors that have to be open for nothing to stand between two points, if that can be.
    pub(super) fn clear(&self, from: Vec3, to: Vec3) -> Option<Open> {
        let way = to - from;
        let length = way.length();
        if length < 1. {
            return Some(Open::NO);
        }
        self.passes((from, way / length), Some(length - 1.))
    }

    /// Whether `p` is inside something solid.
    pub(super) fn buried(&self, p: Vec3) -> bool {
        let mut inside = false;
        self.solid_tree.ray((p, Vec3::Z), 0.1, |i, limit| {
            let solid = &self.solids[i];
            let behind = |(n, distance, _): &(Vec3, f32, bool)| n.dot(p) < distance - 0.01;
            inside |= !solid.prop && solid.sides.iter().all(behind);
            limit
        });
        let behind = |(n, distance, _): &(Vec3, f32, bool)| n.dot(p) < distance - 0.01;
        inside
            || self
                .leaves
                .iter()
                .any(|(_, leaf, _)| leaf.sides.iter().all(behind))
    }

    /// What a look ends at with these doors open, the light of the glowing faces it goes through,
    /// and the closed door it ends at.
    pub(super) fn look(
        &self,
        (from, along): (Vec3, Vec3),
        open: Open,
    ) -> (Seen<'_>, Vec3, Option<u16>) {
        let stop = self.stop_past((from, along), FAR, open);
        let limit = stop.map_or(FAR, |s| s.0);
        let before = |lamp: &&Face| {
            let hit = lamp
                .hit(from, along)
                .filter(|_| lamp.normal.dot(along) < 0.);
            hit.is_some_and(|t| (0.01..limit).contains(&t))
        };
        let lamps = self.lamps.iter().filter(before);
        let through = lamps
            .map(|l| l.reflects * l.shines.unwrap_or_default())
            .sum();
        let seen = match stop {
            None => Seen::Dark,
            Some((_, true, _)) if !self.hidden_by_skybox(from, along) => Seen::Sky,
            Some((_, true, _)) => Seen::Dark,
            Some((t, false, _)) => {
                let met = self.met((from, along), t, open);
                met.map_or(Seen::Dark, |(face, p)| Seen::Face(face, p))
            }
        };
        (seen, through, stop.and_then(|s| s.2))
    }

    /// What more light one of the map's faces hands on with doors open, by the layers it has.
    pub(super) fn passed(&self, face: &Face, p: Vec3) -> Vec<(Open, Vec3)> {
        let Glow::Map { page, uv } = face.glow else {
            return Vec::new();
        };
        let Some(lightmap) = self.passages.get(&page).zip(self.world.lightmaps.get(page)) else {
            return Vec::new();
        };
        let (layers, lightmap) = lightmap;
        let at = (face.light_uv(uv, p) * super::page::size(lightmap)).as_usizevec2();
        let inside = |f: &&StyledLightmap| {
            (f.x..f.x + f.width).contains(&at.x) && (f.y..f.y + f.height).contains(&at.y)
        };
        let own = |i: &usize| &self.world.lightmap_styles[*i];
        let Some(record) = layers.iter().map(own).find(inside) else {
            return Vec::new();
        };
        let texel = (at.y - record.y) * record.width + at.x - record.x;
        let takes = face.reflects * (1. - face.shines.unwrap_or(0.).min(1.));
        let layers = record.styles.iter().filter_map(|(style, light)| {
            let open = self.opens.get(style)?;
            Some((*open, Vec3::from(light[texel]) * takes))
        });
        layers.collect()
    }

    /// The map's own baked light where a look met one of its faces.
    pub(super) fn baked(&self, face: &Face, p: Vec3) -> Vec3 {
        let Glow::Map { page, uv } = face.glow else {
            return Vec3::ZERO;
        };
        let lightmap = self.world.lightmaps.get(page);
        let light = lightmap.map_or(Vec3::ZERO, |l| super::page::sample(l, face.light_uv(uv, p)));
        shown(light, face.shines)
    }
}

/// The light of its own a face's look has.
pub(super) fn shines(surface: &Surface) -> Option<f32> {
    look::of(&surface.material)?.glow
}

/// What a face shows, before its colour, of the light that falls on it: its own takes the place
/// of that, up to all of it, as `$selfillum` does.
pub(super) fn shown(light: Vec3, shines: Option<f32>) -> Vec3 {
    shines.map_or(light, |own| light * (1. - own.min(1.)) + own)
}

/// The space where light may pass otherwise than before: what was opened and what was filled, and
/// what glows otherwise.
pub(super) struct Changed {
    pub(super) boxes: Vec<Aabb>,
    tree: Tree,
}

impl Changed {
    /// Rays that pass this close to a change count as meeting it.
    const NEAR: f32 = 8.;

    /// Between two versions of the map's brushes (an index stays its brush's) with the materials
    /// of their sides, what `entities`
    /// newly shade with, and the room static props left.
    pub(super) fn new(
        world: &World,
        (before, materials): (&[Brush], &[Vec<String>]),
        (entities, left): (&[Entity], impl Iterator<Item = Aabb>),
    ) -> Self {
        let opaque = |b: &&Brush| b.contents & OPAQUE != 0;
        let space = |b: &Brush| (Aabb::enclosing(b), Aabb::of_brush(b).is_some());
        // The sides and the place of a brush of which one glows.
        let glows = |brushes: &[Brush], materials: &[Vec<String>], i: usize| {
            let glow = |m: &String| look::of(m).is_some_and(|l| l.glow.is_some());
            let sides = materials.get(i).filter(|sides| sides.iter().any(glow))?;
            Some((sides.clone(), Aabb::enclosing(brushes.get(i)?)?))
        };
        let (mut old, mut new, mut lit) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..world.brushes.len() {
            let glowed = glows(before, materials, i);
            let glows = glows(&world.brushes, &world.brush_side_materials, i);
            if glowed != glows {
                lit.extend([glowed, glows].into_iter().flatten().map(|(_, b)| b));
            }
            let was = before.get(i).filter(opaque).map(space);
            let is = world.brushes.get(i).filter(opaque).map(space);
            if was != is {
                old.extend(was.and_then(|(b, axial)| Some((b?, axial))));
                new.extend(is.and_then(|(b, axial)| Some((b?, axial))));
            }
        }
        let without = |from: &[(Aabb, bool)], those: &[(Aabb, bool)]| {
            let left = from.iter().flat_map(|&(b, _)| {
                let axial = those.iter().filter(|(_, axial)| *axial);
                axial.fold(vec![b], |left, (hole, _)| {
                    left.into_iter().flat_map(|b| b.subtract(*hole)).collect()
                })
            });
            left.collect::<Vec<_>>()
        };
        let mut boxes = without(&old, &new);
        boxes.extend(without(&new, &old));
        boxes.retain(|b| (b.max - b.min).min_element() > 0.1);
        let added = entities.iter().flat_map(|e| casters(world, e));
        boxes.extend(added.map(|(_, b)| b));
        boxes.extend(left);
        boxes.extend(lit);
        let wide: Vec<_> = boxes.iter().map(|b| b.expanded(Self::NEAR)).collect();
        let tree = Tree::new(&wide);
        Self { boxes, tree }
    }

    /// Whether any of it is in a box.
    pub(super) fn within(&self, space: Aabb) -> bool {
        let space = space.expanded(Self::NEAR);
        let meets = |b: &Aabb| b.min.cmple(space.max).all() && b.max.cmpge(space.min).all();
        self.boxes.iter().any(meets)
    }

    /// Whether a ray meets any of it before `limit`.
    pub(super) fn meets(&self, ray: (Vec3, Vec3), limit: f32) -> bool {
        let mut met = false;
        self.tree.ray(ray, limit, |i, limit| {
            let b = self.boxes[i].expanded(Self::NEAR);
            met |= b.ray_entry(ray.0, ray.1, limit).is_some();
            // Nothing is nearer than behind it: the search ends.
            if met { -1. } else { limit }
        });
        met
    }
}

/// A model door's idle panel, in the same frame as the drawn model. The collision
/// file can describe its bind pose instead, pointing across the doorway.
pub(super) fn panel(entity: &Entity) -> Option<(Aabb, f32)> {
    let vector = |key| modkit_core::parse_vec3(entity.get(key)?);
    let scale = crate::placed::model_scale(entity);
    let panel = Aabb {
        min: vector(crate::placed::CLOSED_MINS)? * scale,
        max: vector(crate::placed::CLOSED_MAXS)? * scale,
    };
    Some((panel, vector("angles")?.y))
}

/// The closed panel in boxes around its windows.
fn closed_panel(entity: &Entity) -> Vec<(Solid, Aabb)> {
    let Some((panel, yaw)) = panel(entity) else {
        return Vec::new();
    };
    let solid = |part: Aabb| {
        let mut brush = part.brush(hl2_map_edit::brush::SOLID);
        crate::angled::Pose::new([0., 0., yaw]).solid(&mut brush);
        let (mut solid, bounds) = Solid::new(&brush, &[], entity.origin())?;
        solid.prop = true;
        Some((solid, bounds))
    };
    around_windows(panel, &windows(entity))
        .into_iter()
        .filter_map(solid)
        .collect()
}

fn windows(entity: &Entity) -> Vec<[[f32; 2]; 2]> {
    let written = entity
        .get(crate::placed::CLOSED_WINDOWS)
        .unwrap_or_default();
    let numbers = written.split_whitespace().filter_map(|n| n.parse().ok());
    let numbers: Vec<f32> = numbers.collect();
    let scale = crate::placed::model_scale(entity);
    let corners = numbers.as_chunks::<4>().0.iter();
    corners
        .map(|[a, b, c, d]| [[a * scale, b * scale], [c * scale, d * scale]])
        .collect()
}

/// What is left of a panel around its windows, which span its width and height.
pub(super) fn around_windows(panel: Aabb, windows: &[[[f32; 2]; 2]]) -> Vec<Aabb> {
    let size = panel.max - panel.min;
    let along = usize::from(size.x <= size.y);
    let mut parts = vec![panel];
    for [low, high] in windows {
        parts = parts
            .into_iter()
            .flat_map(|part| {
                let (from, to) = (part.min[along], part.max[along]);
                let across = (low[0].max(from), high[0].min(to));
                let up = (low[1].max(part.min.z), high[1].min(part.max.z));
                if across.0 >= across.1 || up.0 >= up.1 {
                    return vec![part];
                }
                let cut = |width: (f32, f32), height: (f32, f32)| {
                    let mut own = part;
                    (own.min[along], own.max[along]) = width;
                    (own.min.z, own.max.z) = height;
                    (width.0 < width.1 && height.0 < height.1).then_some(own)
                };
                let whole = (part.min.z, part.max.z);
                [
                    cut((from, across.0), whole),
                    cut((across.1, to), whole),
                    cut(across, (part.min.z, up.0)),
                    cut(across, (up.1, part.max.z)),
                ]
                .into_iter()
                .flatten()
                .collect()
            })
            .collect();
    }
    parts
}

/// The closed panel or brushes of an entity that casts shadows, where it stands.
fn casters(world: &World, entity: &Entity) -> Vec<(Solid, Aabb)> {
    if entity.get(CASTS).is_none_or(|on| on.trim() == "0") {
        return Vec::new();
    }
    if entity.class() == crate::format::MODEL_DOOR {
        return closed_panel(entity);
    }
    let id = entity.get("model").and_then(|m| m.strip_prefix('*'));
    let id = id.and_then(|id| id.parse::<usize>().ok());
    let model = world.brush_models.iter().find(|m| Some(m.id) == id);
    let brushes = model.into_iter().flat_map(|m| &m.brushes);
    let origin = entity.origin();
    brushes.filter_map(|b| Solid::new(b, &[], origin)).collect()
}

fn skybox(world: &World) -> Option<(Miniature, Aabb)> {
    let camera = Miniature::of(world)?;
    let surfaces = world.surfaces.iter().filter(|s| s.background);
    let mut points = surfaces.flat_map(|s| s.vertices.iter().map(|v| v.position));
    let first = points.next()?;
    let start = Aabb {
        min: first,
        max: first,
    };
    let space = points.fold(start, |b, p| Aabb {
        min: b.min.min(p),
        max: b.max.max(p),
    });
    Some((camera, space))
}

fn middle<'c>(colors: impl Iterator<Item = &'c Vec3>) -> Vec3 {
    let mut colors: Vec<Vec3> = colors.copied().collect();
    colors.sort_by(|a, b| a.element_sum().total_cmp(&b.element_sum()));
    colors
        .get(colors.len() / 2)
        .copied()
        .unwrap_or(Vec3::splat(0.3))
}
