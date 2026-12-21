//! Moving leaves: a sliding or hinged door or a tilting window sash, built to the size of its opening as a
//! brush model of its own, spawned as the Source brush door that moves it, and lit like the
//! room's walls, as a map compiler lights a brush entity where it stands closed.

use crate::Catalog;
use crate::bake::CASTS;
use crate::format::{
    Casing, Hand, Hinge, LeafKit, Motion, Opening, Opens, Pane, Panel, Picture, Slide, Window,
};
use crate::geometry::{Aabb, Facing, Rect, quad, rect_minus};
use crate::placed::{Frame, add_pane, span, spawn_model};
use crate::plan::{Choices, PlacedOpening};
use glam::{Vec2, Vec3};
use hl2_map_edit::brush::{side_at, side_rect};
use modkit_core::{Brush, Surface, World};
use std::collections::BTreeMap;

const SOLID: u32 = 1;

/// The glass of a window that names none, in a leaf with none of its own.
const WINDOW_GLASS: &str = "glass.window";

/// `func_door` and `func_door_rotating` spawnflags (Source SDK `game/server/doors.h`).
const ROTATE_BACKWARDS: u32 = 2;
const ONE_WAY: u32 = 16;
const ROTATE_ROLL: u32 = 64;
const ROTATE_PITCH: u32 = 128;

/// A leaf put into the world, for its light.
pub(crate) struct Leaf {
    /// Index of its brush model.
    model: usize,
    pub(crate) origin: Vec3,
}

/// Builds the leaf `kit` into the opening at `slot`, in its casing if it has one, and appends
/// their entities.
pub(crate) fn add(
    kit: &LeafKit,
    slot: &PlacedOpening,
    (frame, name): (&Frame, &str),
    catalog: &Catalog,
    world: &mut World,
) -> Vec<Leaf> {
    if !kit.paired {
        return single(kit, slot, (frame, name), catalog, world);
    }
    let mut half = slot.clone();
    half.opening.width *= 0.5;
    let mut leaves = Vec::with_capacity(2);
    for (hinge, sign, handle) in [
        (Hinge::Left, -1., Hand::Right),
        (Hinge::Right, 1., Hand::Left),
    ] {
        half.at[0] = slot.at[0] + sign * frame.front.right() * half.opening.width / 2.;
        half.choices.hinge = Some(hinge);
        let mut part = kit.clone();
        part.keyvalues.insert("slavename".into(), name.into());
        if let Some(picture) = &mut part.picture {
            let middle = (picture.face_px[0] + picture.face_px[2]) / 2.;
            picture.face_px[if sign < 0. { 2 } else { 0 }] = middle;
            // Mirror the back so the same painted edge meets its partner.
            picture.handle = Some(handle);
        }
        leaves.extend(single(&part, &half, (frame, name), catalog, world));
    }
    leaves
}

fn single(
    kit: &LeafKit,
    slot: &PlacedOpening,
    (frame, name): (&Frame, &str),
    catalog: &Catalog,
    world: &mut World,
) -> Vec<Leaf> {
    let opening = &slot.opening;
    let Some(edge) = catalog.panel(&kit.edge) else {
        return Vec::new();
    };
    let (a, b) = frame.facing.tangents();
    let axis = frame.facing.axis;
    let size = kit.size(opening);
    let hinge = hinge(kit, &slot.choices, frame);
    // A leaf that turns is built from the line it turns about, in from its edge by half its
    // thickness: open, it stands beside the side of the opening, not in it.
    let mut pivot = Vec3::ZERO;
    if let Some(h) = hinge {
        let along = if h.axis == a { size.x } else { size.y };
        pivot = h.normal() * (along - kit.thickness) / 2.;
    }
    let mut shape = Aabb {
        min: Vec3::splat(-kit.thickness / 2.),
        max: Vec3::splat(kit.thickness / 2.),
    };
    (shape.min[a], shape.max[a]) = (-size.x / 2., size.x / 2.);
    (shape.min[b], shape.max[b]) = (-size.y / 2., size.y / 2.);
    let glazing = Glazing::of(kit, slot.choices.windows.as_deref(), size);
    let cut = |g: &Glazing| {
        let Rect { min, max } = g.rect;
        let (x0, x1) = if frame.front.right() > 0. {
            (min.x, max.x)
        } else {
            (size.x - max.x, size.x - min.x)
        };
        let mut hole = shape;
        (hole.min[a], hole.max[a]) = (shape.min[a] + x0, shape.min[a] + x1);
        (hole.min[b], hole.max[b]) = (shape.min[b] + min.y, shape.min[b] + max.y);
        hole
    };
    let holes: Vec<Aabb> = glazing.iter().map(cut).collect();
    let local = |mut s: Aabb| {
        s.min -= pivot;
        s.max -= pivot;
        s
    };
    let shape = local(shape);
    let face = |side: Facing, at: f32, part: Rect| match &kit.picture {
        Some(p) => pictured(p, (side, at), (side_rect(shape, side), part), hinge),
        None => edge.quad(side, at, part),
    };
    let cuts: Vec<Aabb> = holes.iter().map(|h| local(*h)).collect();
    let (surfaces, brushes) = ring(shape, &cuts, axis, (edge, &face), true);
    let centre = frame.point(slot, [opening.width / 2., opening.height / 2., 0.]);
    let origin = centre + pivot;
    let model = spawn_model(
        world,
        (&kit.classname, name, origin),
        (surfaces, brushes, shape),
        &keys(kit, &slot.choices, frame),
    );
    for (n, (listed, hole)) in glazing.iter().zip(&holes).enumerate() {
        let Some(glass) = catalog.glass(&listed.kit) else {
            continue;
        };
        let size = hole.max - hole.min;
        let pane = match holes.len() {
            1 => format!("{name}_glass"),
            _ => format!("{name}_glass_{n}"),
        };
        let at = centre + (hole.min + hole.max) / 2.;
        let pane = (pane.as_str(), at, Vec2::new(size[a], size[b]), listed.angle);
        add_pane(glass, pane, Some(name), frame, world);
    }
    let mut added = vec![Leaf { model, origin }];
    let casing = kit.casing.as_ref();
    if let Some((casing, panel)) = casing.and_then(|c| Some((c, catalog.panel(&c.panel)?))) {
        let origin = centre;
        let (surfaces, brushes, bounds) = cased(
            casing,
            panel,
            (kit, opening),
            opens(kit, &slot.choices),
            frame,
        );
        let model = spawn_model(
            world,
            ("func_brush", &format!("{name}_frame"), origin),
            (surfaces, brushes, bounds),
            &BTreeMap::from([(CASTS.to_owned(), "1".to_owned())]),
        );
        added.push(Leaf { model, origin });
    }
    added
}

/// A casing around a leaf, about the opening's middle: a frame as large as the opening, and
/// behind the closed leaf, on the side it does not open to, the stop it rests against.
fn cased(
    casing: &Casing,
    panel: &Panel,
    (kit, opening): (&LeafKit, &Opening),
    opening_way: Opens,
    frame: &Frame,
) -> (Vec<Surface>, Vec<Brush>, Aabb) {
    let axis = frame.facing.axis;
    let (a, b) = frame.facing.tangents();
    let mut half = Vec3::splat(casing.depth / 2.);
    (half[a], half[b]) = (opening.width / 2., opening.height / 2.);
    let outer = Aabb {
        min: -half,
        max: half,
    };
    let hole = shrunk(outer, axis, casing.width);
    let face = |side: Facing, at: f32, part: Rect| panel.quad(side, at, part);
    let (mut surfaces, mut brushes) = ring(outer, &[hole], axis, (panel, &face), false);
    let stop_side = match opening_way {
        Opens::In => -frame.inward,
        Opens::Out => frame.inward,
        Opens::Both => 0.,
    };
    if stop_side != 0. {
        let mut stop = hole;
        if stop_side > 0. {
            stop.min[axis] = kit.thickness / 2.;
        } else {
            stop.max[axis] = -kit.thickness / 2.;
        }
        let opening = shrunk(stop, axis, casing.stop);
        let (faces, solids) = ring(stop, &[opening], axis, (panel, &face), false);
        surfaces.extend(faces);
        brushes.extend(solids);
    }
    (surfaces, brushes, outer)
}

/// `shape` less `by` on its four sides around `axis`.
fn shrunk(shape: Aabb, axis: usize, by: f32) -> Aabb {
    let mut inset = Vec3::splat(by);
    inset[axis] = 0.;
    Aabb {
        min: shape.min + inset,
        max: shape.max - inset,
    }
}

/// `shape` with `holes` through it along `hole_axis`: its front and back made by `face`, the sides
/// of the holes (and the `outer` ones), and its brushes.
fn ring(
    shape: Aabb,
    holes: &[Aabb],
    hole_axis: usize,
    (panel, face): (&Panel, &dyn Fn(Facing, f32, Rect) -> Surface),
    outer: bool,
) -> (Vec<Surface>, Vec<Brush>) {
    let mut surfaces = Vec::new();
    for axis in 0..3 {
        for sign in [1f32, -1.] {
            let side = Facing { axis, sign };
            let at = side_at(shape, side);
            if axis == hole_axis {
                let cuts: Vec<Rect> = holes.iter().map(|h| side_rect(*h, side)).collect();
                let parts = rect_minus(side_rect(shape, side), &cuts).into_iter();
                surfaces.extend(parts.map(|part| face(side, at, part)));
                continue;
            }
            if outer {
                surfaces.push(panel.box_face(side, at, shape));
            }
            let inner = Facing { axis, sign: -sign };
            surfaces.extend(holes.iter().map(|hole| {
                let at = side_at(*hole, side);
                panel.box_face(inner, at, *hole)
            }));
        }
    }
    let mut bars = vec![shape];
    for hole in holes {
        let mut through = *hole;
        through.min[hole_axis] -= 1.;
        through.max[hole_axis] += 1.;
        bars = bars.iter().flat_map(|b| b.subtract(through)).collect();
    }
    (surfaces, bars.iter().map(|b| b.brush(SOLID)).collect())
}

/// A pane of the glass in a leaf: its descriptor, and the rectangle it fills from the leaf's
/// bottom left corner, as seen from where the opening is listed.
pub(crate) struct Glazing {
    pub kit: String,
    pub rect: Rect,
    pub angle: f32,
}

impl Glazing {
    /// The panes of a leaf `size` big: those the map file `listed`, or the leaf's own.
    pub fn of(leaf: &LeafKit, listed: Option<&[Window]>, size: Vec2) -> Vec<Self> {
        let own = leaf.pane.as_ref();
        let pane = |kit: &str, min: Vec2, max: Vec2, angle: f32| Self {
            kit: kit.to_owned(),
            rect: Rect { min, max },
            angle,
        };
        let Some(listed) = listed else {
            let all = |p: &Pane| pane(&p.glass, Vec2::splat(p.frame), size - p.frame, 0.);
            return own.map(all).into_iter().collect();
        };
        let kit = own.map_or(WINDOW_GLASS, |p| &p.glass);
        let placed = listed.iter().map(|w| {
            let min = Vec2::new(w.x, w.y);
            let max = min + Vec2::new(w.width, w.height);
            pane(w.glass.as_deref().unwrap_or(kit), min, max, w.angle)
        });
        placed.collect()
    }
}

impl LeafKit {
    /// The leaf's width and height in `opening`: what its casing leaves of it.
    pub(crate) fn size(&self, opening: &Opening) -> Vec2 {
        let around = self.casing.as_ref().map_or(0., |c| c.width);
        Vec2::new(opening.width, opening.height) - 2. * around
    }
}

/// The way from the middle of a turning leaf to its hinges.
fn hinge(kit: &LeafKit, choices: &Choices, frame: &Frame) -> Option<Facing> {
    let Motion::Turn(own) = kit.motion else {
        return None;
    };
    let (a, b) = frame.facing.tangents();
    let right = frame.front.right();
    let (axis, sign) = match choices.hinge.unwrap_or(own.hinge) {
        Hinge::Left => (a, -right),
        Hinge::Right => (a, right),
        Hinge::Bottom => (b, -1.),
        Hinge::Top => (b, 1.),
    };
    Some(Facing { axis, sign })
}

/// The `part` of a leaf's face `whole`, which shows the part of a texture a picture names,
/// upright, and mirrored where its handle would be at the hinges.
fn pictured(
    picture: &Picture,
    (side, at): (Facing, f32),
    (whole, part): (Rect, Rect),
    hinge: Option<Facing>,
) -> Surface {
    let size = Vec2::from(picture.texture_px);
    let [mut x0, y0, mut x1, y1] = picture.face_px;
    let upright = hinge.filter(|h| h.axis == side.tangents().0);
    if let (Some(handle), Some(hinge)) = (picture.handle, upright) {
        let hinged = if hinge.sign == side.right() {
            Hand::Right
        } else {
            Hand::Left
        };
        if handle == hinged {
            (x0, x1) = (x1, x0);
        }
    }
    let shown = [Vec2::new(x0, y0) / size, Vec2::new(x1, y1) / size];
    let mut face = quad(&picture.material, side, at, part, 1.);
    span(&mut face, side, whole, shown);
    face
}

/// Which way a turning leaf opens: the map file's choice, else the descriptor's.
fn opens(kit: &LeafKit, choices: &Choices) -> Opens {
    let own = match kit.motion {
        Motion::Turn(own) => own.opens,
        Motion::Slide(_) => Opens::In,
    };
    choices.opens.unwrap_or(own)
}

/// The descriptor's keyvalues with those of its motion: a slide's `movedir`, or a turn's axis,
/// side and `distance`. What the map file chose goes before the descriptor's own.
fn keys(kit: &LeafKit, choices: &Choices, frame: &Frame) -> BTreeMap<String, String> {
    let room = frame.room();
    let mut keys = kit.keyvalues.clone();
    let mut set = |key: &str, value: String| keys.insert(key.to_owned(), value);
    // Light goes in through its panes, not through it.
    set(CASTS, "1".to_owned());
    match kit.motion {
        Motion::Slide(own) => {
            set(
                "movedir",
                movedir(choices.slide.unwrap_or(own), frame.front),
            );
        }
        Motion::Turn(own) => {
            let hinge = hinge(kit, choices, frame).expect("a turn");
            let (mut flags, axis) = match (hinge.axis, frame.facing.tangents().0) {
                (2, 0) => (ROTATE_ROLL, Vec3::X),
                (2, _) => (ROTATE_PITCH, Vec3::Y),
                _ => (0, Vec3::Z),
            };
            let opening = opens(kit, choices);
            // Turning about the axis takes the edge across from the hinges to `axis × free`.
            let free = -hinge.normal();
            let mut backwards = axis.cross(free).dot(room.normal()) < 0.;
            if opening == Opens::Out {
                backwards = !backwards;
            }
            if opening == Opens::Both {
                backwards = false;
            }
            if backwards {
                flags |= ROTATE_BACKWARDS;
            }
            let own_flags = kit.keyvalues.get("spawnflags");
            let mut own_flags = own_flags.and_then(|f| f.parse::<u32>().ok()).unwrap_or(0);
            if opening == Opens::Both {
                own_flags &= !ONE_WAY;
                set("opens_away", "1".to_owned());
            }
            set("spawnflags", (own_flags | flags).to_string());
            set("distance", choices.turn.unwrap_or(own.degrees).to_string());
        }
    }
    keys
}

/// The `movedir` angles of a slide, left and right as seen by someone the wall faces with `front`.
fn movedir(slide: Slide, front: Facing) -> String {
    let right = (-front.normal()).cross(Vec3::Z);
    let level = |d: Vec3| {
        let yaw = d.y.atan2(d.x).to_degrees().rem_euclid(360.);
        format!("0 {yaw} 0")
    };
    match slide {
        Slide::Up => "-90 0 0".to_owned(),
        Slide::Down => "90 0 0".to_owned(),
        Slide::Left => level(-right),
        Slide::Right => level(right),
    }
}

/// Copies the leaves' faces to the end of the world's, where they stand closed, to be lit
/// with the rest. `take_back` ends the loan.
pub(crate) fn lend(world: &mut World, leaves: &[Leaf]) -> Vec<(usize, usize)> {
    let mut lent = Vec::new();
    for leaf in leaves {
        for i in 0..world.brush_models[leaf.model].surfaces.len() {
            let mut face = world.brush_models[leaf.model].surfaces[i].clone();
            for v in &mut face.vertices {
                v.position += leaf.origin;
            }
            world.surfaces.push(face);
            lent.push((leaf.model, i));
        }
    }
    lent
}

/// Gives the lent faces back with their light.
pub(crate) fn take_back(world: &mut World, lent: &[(usize, usize)]) {
    let first = world.surfaces.len() - lent.len();
    for (face, &(model, i)) in world.surfaces.drain(first..).zip(lent) {
        copy_light(&face, &mut world.brush_models[model].surfaces[i]);
    }
}

fn copy_light(from: &Surface, to: &mut Surface) {
    to.lightmap = from.lightmap;
    for (v, lit) in to.vertices.iter_mut().zip(&from.vertices) {
        v.light_uv = lit.light_uv;
    }
}
