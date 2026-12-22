//! Moving leaves: a door or a window that slides or turns, built to the size of its opening as a
//! brush model of its own, spawned as the Source brush door that moves it, and lit like the
//! room's walls, as a map compiler lights a brush entity where it stands closed.

use crate::Catalog;
use crate::bake::CASTS;
use crate::bars::Bars;
use crate::circuits::{SHUTS, name_door};
use crate::contents::{Contents, Glazed};
use crate::format::{Casing, Hand, Hinge, LeafKit, Motion, Opens, Panel, Picture, Slide};
use crate::geometry::{Aabb, Facing, Rect};
use crate::placed::{Frame, Sheet, add_pane, named, span, spawn_model};
use crate::plan::{Choices, PlacedOpening};
use crate::wall::sides::Line;
use crate::window::outline;
use glam::{Vec2, Vec3};
use modkit_core::{Brush, Surface, World};
use std::collections::BTreeMap;

/// `func_door` and `func_door_rotating` spawnflags (Source SDK `game/server/doors.h`).
const ROTATE_BACKWARDS: u32 = 2;
const ONE_WAY: u32 = 16;
const ROTATE_ROLL: u32 = 64;
const ROTATE_PITCH: u32 = 128;

/// A leaf, its casing or a pane put into the world, for its light.
pub(crate) struct Leaf {
    /// Index of its brush model.
    pub(crate) model: usize,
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
    let first = world.entities.len();
    let leaves = match kit.paired {
        true => pair(kit, slot, (frame, name), catalog, world),
        false => single(kit, slot, (frame, name), catalog, world),
    };
    name_door(&mut world.entities, first, name);
    leaves
}

fn pair(
    kit: &LeafKit,
    slot: &PlacedOpening,
    (frame, name): (&Frame, &str),
    catalog: &Catalog,
    world: &mut World,
) -> Vec<Leaf> {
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
            picture.painted_handle = Some(handle);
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
    let size = kit.size(opening);
    let hinge = hinge(kit, &slot.choices, frame);
    // A leaf that turns is built from the line it turns about, in from its edge by half its
    // thickness: open, it stands beside the side of the opening, not in it.
    let mut pivot = Vec3::ZERO;
    if let Some(h) = hinge {
        let along = if h.axis == a { size.x } else { size.y };
        pivot = h.normal() * (along - kit.thickness) / 2.;
    }
    let mut half = Vec3::splat(kit.thickness / 2.);
    (half[a], half[b]) = (size.x / 2., size.y / 2.);
    let shape = Aabb {
        min: -half - pivot,
        max: half - pivot,
    };
    let at = -Vec2::new(pivot[a], pivot[b]);
    let whole = Rect {
        min: at - size / 2.,
        max: at + size / 2.,
    };
    let paint = |face: &mut Surface, side: Facing| {
        if let Some(picture) = &kit.picture {
            pictured(face, picture, (side, whole), hinge);
        }
    };
    let bars = Bars {
        facing: frame.facing,
        middle: &Line::flat(0.),
        at,
        depth: (-kit.thickness / 2., kit.thickness / 2.),
        panel: edge,
        paint: Some(&paint),
    };
    let panes = Glazed::outlines(&opening.leaf_panes);
    let (surfaces, brushes) = bars.build(&outline(size, None), &panes, true);
    let centre = frame.point(slot, [opening.width / 2., opening.height / 2., 0.]);
    let origin = centre + pivot;
    let mut keys = keys(kit, &slot.choices, frame);
    let shuts = panes.is_empty();
    keys.extend(shuts.then(|| (SHUTS.to_owned(), "1".to_owned())));
    let door = spawn_model(
        world,
        (&kit.classname, name, origin),
        (surfaces, brushes, shape),
        &keys,
    );
    crate::handles::draw(
        slot,
        frame,
        -pivot,
        catalog,
        &mut world.brush_models[door.model].surfaces,
    );
    let mut added = vec![door];
    for (title, pane) in named(name, &opening.leaf_panes) {
        let Some(glass) = catalog.glass(&pane.glass) else {
            continue;
        };
        let (middle, outline) = pane.about_middle();
        let mut at = centre;
        at[a] += middle.x;
        at[b] += middle.y;
        let sheet = Sheet {
            outline: &outline,
            angle: pane.angle,
        };
        let pane = (title.as_str(), at, sheet);
        added.extend(add_pane(glass, pane, Some(name), (None, frame), world));
    }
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
        added.push(spawn_model(
            world,
            ("func_brush", &format!("{name}_frame"), origin),
            (surfaces, brushes, bounds),
            &BTreeMap::from([(CASTS.to_owned(), "1".to_owned())]),
        ));
    }
    added
}

/// A casing around a leaf, about the opening's middle: a frame as large as the opening, and
/// behind the closed leaf, on the side it does not open to, the stop it rests against.
fn cased(
    casing: &Casing,
    panel: &Panel,
    (kit, opening): (&LeafKit, &Contents),
    opening_way: Opens,
    frame: &Frame,
) -> (Vec<Surface>, Vec<Brush>, Aabb) {
    let axis = frame.facing.axis;
    let (a, b) = frame.facing.tangents();
    let size = Vec2::new(opening.width, opening.height);
    let mut half = Vec3::splat(casing.depth / 2.);
    (half[a], half[b]) = (size.x / 2., size.y / 2.);
    let ring = |around: Vec2, by: f32, depth: (f32, f32)| {
        let bars = Bars {
            facing: frame.facing,
            middle: &Line::flat(0.),
            at: Vec2::ZERO,
            depth,
            panel,
            paint: None,
        };
        let hole = outline(around - 2. * by, None);
        bars.build(&outline(around, None), &[&hole], false)
    };
    let deep = half[axis];
    let (mut surfaces, mut brushes) = ring(size, casing.width, (-deep, deep));
    let stop_side = match opening_way {
        Opens::In => -frame.inward,
        Opens::Out => frame.inward,
        Opens::Both => 0.,
    };
    if stop_side != 0. && casing.stop > 0. {
        let leaf = kit.thickness / 2.;
        let depth = match stop_side > 0. {
            true => (leaf, deep),
            false => (-deep, -leaf),
        };
        let (faces, solids) = ring(size - 2. * casing.width, casing.stop, depth);
        surfaces.extend(faces);
        brushes.extend(solids);
    }
    let bounds = Aabb {
        min: -half,
        max: half,
    };
    (surfaces, brushes, bounds)
}

impl LeafKit {
    /// The leaf's width and height in `opening`: what its casing leaves of it.
    pub(crate) fn size(&self, opening: &Contents) -> Vec2 {
        let around = self.casing.as_ref().map_or(0., |c| c.width);
        Vec2::new(opening.width, opening.height) - 2. * around
    }
}

impl Motion {
    /// The edge opposite the handle, as seen from where the opening is listed.
    pub(crate) fn edge(self, hinge: Option<Hinge>, slide: Option<Slide>) -> Hinge {
        match self {
            Self::Turn(turn) => hinge.unwrap_or(turn.hinge),
            Self::Slide(own) => slide.unwrap_or(own).edge(),
        }
    }
}

impl Slide {
    pub(crate) fn edge(self) -> Hinge {
        match self {
            Self::Up => Hinge::Top,
            Self::Down => Hinge::Bottom,
            Self::Left => Hinge::Left,
            Self::Right => Hinge::Right,
        }
    }
}

impl Hinge {
    pub(crate) fn facing(self, front: Facing) -> Facing {
        let (a, b) = front.tangents();
        let (axis, sign) = match self {
            Self::Left => (a, -front.right()),
            Self::Right => (a, front.right()),
            Self::Bottom => (b, -1.),
            Self::Top => (b, 1.),
        };
        Facing { axis, sign }
    }
}

/// The way from the middle of a turning leaf to its hinges.
fn hinge(kit: &LeafKit, choices: &Choices, frame: &Frame) -> Option<Facing> {
    matches!(kit.motion, Motion::Turn(_)).then(|| {
        kit.motion
            .edge(choices.hinge, choices.slide)
            .facing(frame.front)
    })
}

/// Makes a face on one side of a leaf, or a part of that, show the part of a texture a picture
/// names. It is stretched over the `whole` side, upright, and mirrored where its handle would be
/// at the hinges.
fn pictured(
    face: &mut Surface,
    picture: &Picture,
    (side, whole): (Facing, Rect),
    hinge: Option<Facing>,
) {
    let [mut from, mut to] = picture.shown();
    let upright = hinge.filter(|h| h.axis == side.tangents().0);
    if let (Some(handle), Some(hinge)) = (picture.painted_handle, upright) {
        let hinged = if hinge.sign == side.right() {
            Hand::Right
        } else {
            Hand::Left
        };
        if handle == hinged {
            (from.x, to.x) = (to.x, from.x);
        }
    }
    face.material.clone_from(&picture.material);
    span(face, side, whole, [from, to]);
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
    let d = slide.edge().facing(front).normal();
    match slide {
        Slide::Up => "-90 0 0".to_owned(),
        Slide::Down => "90 0 0".to_owned(),
        Slide::Left | Slide::Right => {
            let yaw = d.y.atan2(d.x).to_degrees().rem_euclid(360.);
            format!("0 {yaw} 0")
        }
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
