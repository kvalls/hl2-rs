//! Moving leaves: a sliding door or a tilting window sash built to the size of its opening as a
//! brush model of its own, spawned as the Source brush door that moves it, and lit like the
//! room's walls, as a map compiler lights a brush entity where it stands closed.

use crate::Catalog;
use crate::format::{LeafKit, Motion, Opening, Picture, Slide};
use crate::geometry::{Aabb, Facing, Rect, box_face, quad, rect_minus};
use crate::placed::{Frame, span, spawn_model};
use crate::plan::PlacedOpening;
use glam::{Vec2, Vec3};
use hl2_map_edit::baked::{Lit, nearest, touching};
use hl2_map_edit::brush::{side_at, side_rect};
use modkit_core::{Surface, World};
use std::collections::BTreeMap;

const SOLID: u32 = 1;
const WINDOW: u32 = 2;
/// Thickness of a sash's glass.
const GLASS: f32 = 0.4;
/// How far around a leaf the map's light is looked for, for its side to the street.
const STREET_LIGHT: f32 = 96.;

/// `func_door` and `func_door_rotating` spawnflags (Source SDK `game/server/doors.h`).
const ROTATE_BACKWARDS: u32 = 2;
const ROTATE_ROLL: u32 = 64;
const ROTATE_PITCH: u32 = 128;

/// A leaf put into the world, for its light.
pub(crate) struct Leaf {
    /// Index of its brush model, and how many of its surfaces, from the first, are lit (its
    /// glass is not).
    model: usize,
    lit: usize,
    origin: Vec3,
    /// The way its outer side faces, when it stands in a facade.
    street: Option<Facing>,
}

/// Builds the leaf `kit` into the opening at `slot` and appends its entity.
pub(crate) fn add(
    kit: &LeafKit,
    (slot, opening): (&PlacedOpening, &Opening),
    (frame, name): (&Frame, &str),
    catalog: &Catalog,
    world: &mut World,
) -> Option<Leaf> {
    let edge = catalog.panel(&kit.edge)?;
    let (a, b) = frame.facing.tangents();
    let axis = frame.facing.axis;
    // A sliding leaf is built around its middle, a tilting one up from its lower edge, about
    // which it turns.
    let foot = match kit.motion {
        Motion::Slide(_) => opening.height / 2.,
        Motion::Tilt(_) => 0.,
    };
    let origin = frame.point(slot, opening, [opening.width / 2., foot, 0.]);
    let mut shape = Aabb {
        min: Vec3::splat(-kit.thickness / 2.),
        max: Vec3::splat(kit.thickness / 2.),
    };
    (shape.min[a], shape.max[a]) = (-opening.width / 2., opening.width / 2.);
    (shape.min[b], shape.max[b]) = (-foot, opening.height - foot);

    let (mut surfaces, mut glass) = (Vec::new(), Vec::new());
    let mut brushes = vec![shape.brush(SOLID)];
    let window = kit.pane.as_ref().map(|pane| {
        let mut hole = shape;
        for t in [a, b] {
            (hole.min[t], hole.max[t]) = (shape.min[t] + pane.frame, shape.max[t] - pane.frame);
        }
        (hole, pane)
    });
    for sign in [1f32, -1.] {
        let side = Facing { axis, sign };
        let (at, rect) = (side_at(shape, side), side_rect(shape, side));
        match (&window, &kit.picture) {
            (Some((hole, pane)), _) => {
                for part in rect_minus(rect, &[side_rect(*hole, side)]) {
                    surfaces.push(quad(&edge.material, side, at, part, edge.repeat));
                }
                let rect = side_rect(*hole, side);
                let mut face = quad(&pane.material, side, GLASS / 2. * sign, rect, 1.);
                span(&mut face, side, rect, [Vec2::ZERO, Vec2::ONE]);
                glass.push(face);
            }
            (None, Some(picture)) => surfaces.push(pictured(picture, side, at, rect)),
            (None, None) => surfaces.push(quad(&edge.material, side, at, rect, edge.repeat)),
        }
    }
    for (axis, sign) in [(a, 1f32), (a, -1.), (b, 1.), (b, -1.)] {
        let out = Facing { axis, sign };
        let at = side_at(shape, out);
        surfaces.push(box_face(&edge.material, out, at, shape, edge.repeat));
        // The frame's inner sides face the glass.
        if let Some((hole, _)) = &window {
            let inner = Facing { axis, sign: -sign };
            let at = side_at(*hole, out);
            surfaces.push(box_face(&edge.material, inner, at, *hole, edge.repeat));
        }
    }
    if let Some((hole, _)) = &window {
        let mut through = *hole;
        (through.min[axis], through.max[axis]) = (shape.min[axis] - 1., shape.max[axis] + 1.);
        brushes = shape
            .subtract(through)
            .into_iter()
            .map(|b| b.brush(SOLID))
            .collect();
        let mut pane = *hole;
        (pane.min[axis], pane.max[axis]) = (-GLASS / 2., GLASS / 2.);
        brushes.push(pane.brush(WINDOW));
    }
    let lit = surfaces.len();
    surfaces.append(&mut glass);
    let model = spawn_model(
        world,
        (&kit.classname, name, origin),
        (surfaces, brushes, shape),
        &keys(kit, slot.slide, frame),
    );
    let outside = frame.inward != frame.facing.sign;
    Some(Leaf {
        model,
        lit,
        origin,
        street: outside.then_some(frame.facing),
    })
}

/// A face showing the part of a texture a picture names, upright and unmirrored.
fn pictured(picture: &Picture, side: Facing, at: f32, rect: Rect) -> Surface {
    let size = Vec2::from(picture.texture_px);
    let [x0, y0, x1, y1] = picture.face_px;
    let part = [Vec2::new(x0, y0) / size, Vec2::new(x1, y1) / size];
    let mut face = quad(&picture.material, side, at, rect, 1.);
    span(&mut face, side, rect, part);
    face
}

/// The descriptor's keyvalues with those of its motion: a slide's `movedir` (a placement's
/// `slide` before the descriptor's own), a tilt's axis, side and `distance`.
fn keys(kit: &LeafKit, slide: Option<Slide>, frame: &Frame) -> BTreeMap<String, String> {
    let room = frame.room();
    let mut keys = kit.keyvalues.clone();
    let mut set = |key: &str, value: String| keys.insert(key.to_owned(), value);
    match kit.motion {
        Motion::Slide(own) => {
            set("movedir", movedir(slide.unwrap_or(own), room));
        }
        Motion::Tilt(degrees) => {
            let along = room.tangents().0;
            let (mut flags, axis) = match along {
                0 => (ROTATE_ROLL, Vec3::X),
                _ => (ROTATE_PITCH, Vec3::Y),
            };
            // Turning about the axis takes the top to `axis × up`.
            if axis.cross(Vec3::Z).dot(room.normal()) < 0. {
                flags |= ROTATE_BACKWARDS;
            }
            let own = kit.keyvalues.get("spawnflags");
            let own = own.and_then(|f| f.parse::<u32>().ok()).unwrap_or(0);
            set("spawnflags", (own | flags).to_string());
            set("distance", degrees.to_string());
        }
    }
    keys
}

/// The `movedir` angles of a slide, left and right as seen from inside the room the wall faces
/// with `room`.
fn movedir(slide: Slide, room: Facing) -> String {
    let right = (-room.normal()).cross(Vec3::Z);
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

/// Copies the leaves' faces to the end of the world's, where they stand closed, for the room's
/// bake to light with its own; the side a leaf turns to the street takes the light of the
/// nearest map face that looks the same way. `take_back` ends the loan.
pub(crate) fn lend(world: &mut World, leaves: &[Leaf]) -> Vec<(usize, usize)> {
    let mut lent = Vec::new();
    for leaf in leaves {
        for i in 0..leaf.lit {
            let mut face = world.brush_models[leaf.model].surfaces[i].clone();
            for v in &mut face.vertices {
                v.position += leaf.origin;
            }
            let normal = face.vertices[0].normal;
            if leaf.street.is_some_and(|s| s.normal() == normal) {
                light_from_map(world, &mut face);
                copy_light(&face, &mut world.brush_models[leaf.model].surfaces[i]);
            } else {
                world.surfaces.push(face);
                lent.push((leaf.model, i));
            }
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

fn light_from_map(world: &World, face: &mut Surface) {
    let normal = face.vertices[0].normal;
    let corners = face.vertices.iter().map(|v| v.position);
    let (lo, hi) = corners.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
    let around = Aabb { min: lo, max: hi }.expanded(STREET_LIGHT);
    let lit: Vec<Lit> = touching(world, around)
        .filter(|(_, t)| t[0].normal.dot(normal) > 0.99)
        .filter_map(|(surface, triangle)| Lit::new(surface, triangle))
        .collect();
    let Some(lit) = nearest(&lit, (lo + hi) / 2., normal) else {
        return;
    };
    face.lightmap = Some(lit.page);
    for v in &mut face.vertices {
        v.light_uv = lit.at(v.position);
    }
}
