//! What placed openings bring with them: entities from templates (a door, a window frame),
//! breakable glass panes built as brush models of their own, and moving leaves (`leaf`).

use crate::Catalog;
use crate::bake::CASTS;
use crate::bars::{self, Bars, centre};
use crate::circuits::{SHUTS, name_door};
use crate::contents::Glazed;
use crate::format::{EntityKit, GlassKit};
use crate::geometry::{Aabb, Facing, Rect, polygon_brush};
use crate::leaf::{self, Leaf};
use crate::plan::{Facade, PlacedOpening};
use crate::wall::sides::Line;
use glam::{Vec2, Vec3};
use hl2_map_edit::brush::Texture;
use modkit_core::{Brush, BrushModel, Entity, Surface, Vertex, World};
use std::collections::BTreeMap;

pub(crate) const WINDOW: u32 = 2;
pub(crate) const CLOSED_MINS: &str = "_closed_mins";
/// Of a model door's closed panel: the windows in it, four numbers each.
pub(crate) const CLOSED_WINDOWS: &str = "_closed_windows";
pub(crate) const CLOSED_MAXS: &str = "_closed_maxs";

/// One placed opening in world terms: its facing, tangent axes and the middle of its depth.
pub(crate) struct Frame {
    pub(crate) facing: Facing,
    /// Where the middle of what is placed stands across the wall, halfway along the opening.
    pub(crate) depth_mid: f32,
    /// The sign of the way into the room that lists the opening: `facing`'s between rooms,
    /// the other one on a facade.
    pub(crate) inward: f32,
    /// The way the wall faces whoever sees it as the file lists it: from that room, or from the
    /// street on a facade.
    pub(crate) front: Facing,
}

impl Frame {
    /// The frame of an opening of a facade: the room is behind it.
    fn in_facade(slot: &PlacedOpening) -> Self {
        let facing = slot.wall.facing;
        let Rect { min, max } = slot.hole().rect;
        Self {
            facing,
            depth_mid: slot.middle.at((min + max) / 2.),
            inward: -facing.sign,
            front: facing,
        }
    }
    /// The way into the room that lists the opening.
    pub(crate) fn room(&self) -> Facing {
        Facing {
            axis: self.facing.axis,
            sign: self.inward,
        }
    }
    /// A point `along` the opening from its first edge, `up` from the sill, `out` from mid-depth.
    pub(crate) fn point(&self, slot: &PlacedOpening, [along, up, out]: [f32; 3]) -> Vec3 {
        let (a, b) = self.facing.tangents();
        let mut p = Vec3::ZERO;
        p[a] = slot.at[0] - slot.opening.width / 2. + along;
        p[b] = slot.at[1] + up;
        p[self.facing.axis] = self.depth_mid + out * self.facing.sign;
        p
    }
    /// Yaw that turns a template's local +y along the opening's first tangent axis.
    fn yaw(&self) -> f32 {
        if self.facing.tangents().0 == 1 {
            0.
        } else {
            270.
        }
    }
}

/// Appends the entities and glass of every placed opening of `facade`.
pub fn place(
    facade: &Facade,
    catalog: &Catalog,
    world: &mut World,
    leaves: &mut Vec<Leaf>,
) -> usize {
    let slots = facade.placed.iter().enumerate();
    slots
        .map(|(n, slot)| {
            let name = format!("{}_{n}", facade.id);
            let frame = Frame::in_facade(slot);
            place_opening(slot, (&frame, &name), catalog, world, leaves)
        })
        .sum()
}

/// Appends one placed opening's entities, glass and moving leaf, named `name`.
pub(crate) fn place_opening(
    slot: &PlacedOpening,
    (frame, name): (&Frame, &str),
    catalog: &Catalog,
    world: &mut World,
    leaves: &mut Vec<Leaf>,
) -> usize {
    let opening = &slot.opening;
    let first = world.entities.len();
    let mut bounded = false;
    for kit in opening.entities.iter().filter_map(|e| catalog.entity(e)) {
        let origin = frame.point(slot, kit.offset);
        let mut placed_entity = entity(kit, name, origin, frame.yaw() + kit.yaw);
        opening.hardware.select(&mut placed_entity);
        crate::looks::give(&mut placed_entity, opening.look);
        if let Some([min, max]) = kit.closed_bounds {
            if !kit.closed_windows.is_empty() {
                let each = kit.closed_windows.iter().flatten().flatten();
                let each: Vec<String> = each.map(f32::to_string).collect();
                let windows = (CLOSED_WINDOWS.to_owned(), each.join(" "));
                placed_entity.properties.push(windows);
            }
            placed_entity.properties.extend([
                (SHUTS.to_owned(), "1".to_owned()),
                (CASTS.to_owned(), "1".to_owned()),
                (CLOSED_MINS.to_owned(), coordinates(min)),
                (CLOSED_MAXS.to_owned(), coordinates(max)),
            ]);
            bounded = true;
        }
        world.entities.push(placed_entity);
    }
    let placed = world.entities.len() - first;
    if bounded {
        name_door(&mut world.entities, first, name);
    }
    let before = leaves.len();
    if !opening.panes.is_empty() {
        leaves.extend(fixed(slot, (frame, name), catalog, world));
    }
    if let Some(kit) = &opening.leaf {
        leaves.extend(leaf::add(kit, slot, (frame, name), catalog, world));
    }
    placed + (leaves.len() - before)
}

/// A fixed window: its bars, part of the world as the walls are, and its panes.
fn fixed(
    slot: &PlacedOpening,
    (frame, name): (&Frame, &str),
    catalog: &Catalog,
    world: &mut World,
) -> Vec<Leaf> {
    let opening = &slot.opening;
    let bars = opening.frame.as_ref();
    if let Some((bars, panel)) = bars.and_then(|f| Some((f, catalog.panel(&f.panel)?))) {
        let whole = slot.hole().rect;
        let paint = |face: &mut Surface, side: Facing| {
            if let Some(picture) = &opening.picture {
                face.material.clone_from(&picture.material);
                span(face, side, whole, picture.shown());
            }
        };
        let bars = Bars {
            facing: frame.facing,
            middle: &slot.middle,
            at: (whole.min + whole.max) / 2.,
            depth: (-bars.depth / 2., bars.depth / 2.),
            panel,
            paint: Some(&paint),
        };
        let outline = crate::window::outline(opening.size(), opening.rise);
        let (surfaces, brushes) = bars.build(&outline, &Glazed::outlines(&opening.panes), false);
        world.surfaces.extend(surfaces);
        let materials = &mut world.brush_side_materials;
        materials.resize(world.brushes.len(), Vec::new());
        for brush in brushes {
            let sides = brush.planes.len();
            materials.push(vec![panel.material.to_ascii_lowercase(); sides]);
            world.brushes.push(brush);
        }
    }
    let origin = frame.point(slot, [opening.width / 2., opening.height / 2., 0.]);
    let on = (Some(&slot.middle), frame);
    let panes = named(name, &opening.panes);
    let panes = panes.filter_map(|(name, pane)| {
        let sheet = Sheet {
            outline: &pane.outline,
            angle: pane.angle,
        };
        let glass = catalog.glass(&pane.glass)?;
        add_pane(glass, (&name, origin, sheet), None, on, world)
    });
    panes.collect()
}

/// The panes of what is named `name`, each with a name of its own: that of the only one has no
/// number.
pub(crate) fn named<'a>(
    name: &'a str,
    panes: &'a [Glazed],
) -> impl Iterator<Item = (String, &'a Glazed)> {
    panes.iter().enumerate().map(move |(n, pane)| {
        let title = match panes.len() {
            1 => format!("{name}_glass"),
            _ => format!("{name}_glass_{n}"),
        };
        (title, pane)
    })
}

fn coordinates([x, y, z]: [f32; 3]) -> String {
    format!("{x} {y} {z}")
}

pub(crate) fn model_scale(entity: &Entity) -> f32 {
    let scale = entity.get("modelscale").and_then(|s| s.parse::<f32>().ok());
    scale.filter(|s| s.is_finite() && *s > 0.).unwrap_or(1.)
}

pub(crate) fn entity(kit: &EntityKit, name: &str, origin: Vec3, yaw: f32) -> Entity {
    let mut properties = vec![
        ("classname".to_owned(), kit.classname.clone()),
        ("targetname".to_owned(), name.to_owned()),
        ("origin".to_owned(), coordinates(origin.to_array())),
        ("angles".to_owned(), format!("0 {} 0", yaw.rem_euclid(360.))),
    ];
    properties.extend(kit.keyvalues.iter().map(|(k, v)| (k.clone(), v.clone())));
    let mut entity = Entity { properties };
    crate::looks::give(&mut entity, kit.look);
    entity
}

/// A pane to build: its outline, convex and counterclockwise about its entity's origin, and how
/// far its texture is turned, in degrees clockwise as seen from where it is listed.
pub(crate) struct Sheet<'a> {
    pub outline: &'a [Vec2],
    pub angle: f32,
}

/// A pane as a brush model of its own (local to its entity's origin, as a compiled brush entity
/// is) on the `middle` line of its wall, or in the plane of a flat leaf. Both faces show the
/// glass once across. Its entity is attached to `parent`.
pub(crate) fn add_pane(
    kit: &GlassKit,
    (name, origin, pane): (&str, Vec3, Sheet),
    parent: Option<&str>,
    (middle, frame): (Option<&Line>, &Frame),
    world: &mut World,
) -> Option<Leaf> {
    let facing = frame.facing;
    let (a, b) = facing.tangents();
    let half = kit.thickness / 2.;
    let mut brush = polygon_brush(pane.outline, (-half, half), facing, Vec3::ZERO, WINDOW)?;
    let at = Vec2::new(origin[a], origin[b]);
    let slope = middle.map(|line| {
        let slope = line.slope(at + centre(pane.outline));
        slope.about(at, frame.depth_mid)
    });
    if let Some(slope) = slope {
        slope.brush(&mut brush, facing);
    }
    let (min, max) = bars::bounds(pane.outline);
    let surfaces = [1f32, -1.].map(|sign| {
        let axis = facing.axis;
        let side = Facing { axis, sign };
        let corners = pane.outline.iter().map(|p| {
            let mut v = Vec3::ZERO;
            (v[a], v[b], v[axis]) = (p.x, p.y, half * sign);
            v
        });
        let mut face = polygon_face(&kit.material, corners.collect(), side.normal());
        span(&mut face, side, Rect { min, max }, [Vec2::ZERO, Vec2::ONE]);
        if pane.angle != 0. {
            // Seen from behind, the same turn goes the other way.
            let behind = if side == frame.front { 1. } else { -1. };
            turn(&mut face, side, Rect { min, max }, pane.angle * behind);
        }
        if let Some(mapping) = kit.texture {
            tile(&mut face, mapping.into(), origin, frame.front);
        }
        if let Some(slope) = slope {
            slope.surface(&mut face, facing);
        }
        face
    });
    let corners = surfaces.iter().flat_map(|s| &s.vertices);
    let (min, max) = corners.fold((Vec3::MAX, Vec3::MIN), |(min, max), v| {
        (min.min(v.position), max.max(v.position))
    });
    let mut keyvalues = kit.keyvalues.clone();
    keyvalues.extend(parent.map(|p| ("parentname".to_owned(), p.to_owned())));
    Some(spawn_model(
        world,
        (&kit.classname, name, origin),
        (surfaces.into(), vec![brush], Aabb { min, max }),
        &keyvalues,
    ))
}

/// Lays `texture` over a face of a pane at `origin`: to the right as seen from the wall's
/// `front`, and up. Both faces take the same, as a picture on the glass shows from behind.
fn tile(face: &mut Surface, texture: Texture, origin: Vec3, front: Facing) {
    let right = Vec3::Z.cross(front.normal());
    for vertex in &mut face.vertices {
        let at = origin + vertex.position;
        let flat = Vec3::new(0., at.dot(right), at.z);
        vertex.uv = texture.uv(flat, Facing { axis: 0, sign: 1. });
    }
}

/// A flat face of a convex outline `corners`, `normal` its way, in `material`.
fn polygon_face(material: &str, corners: Vec<Vec3>, normal: Vec3) -> Surface {
    let clockwise =
        hl2_map_edit::polygon::is_clockwise([corners[0], corners[1], corners[2]], normal);
    let mut indices = Vec::new();
    for i in 1..corners.len() - 1 {
        let tri = if clockwise {
            [0, i as u32, i as u32 + 1]
        } else {
            [0, i as u32 + 1, i as u32]
        };
        indices.extend(tri);
    }
    let vertices = corners
        .into_iter()
        .map(|position| Vertex {
            position,
            uv: Vec2::ZERO,
            color: [255; 4],
            light_uv: Vec2::ZERO,
            skin: None,
            normal,
        })
        .collect();
    Surface {
        background: false,
        material: material.to_owned(),
        vertices,
        indices,
        lightmap: None,
        flex_source: None,
    }
}

/// Maps a texture onto a face that fills `rect` about its middle, once every width of it, turned
/// by `angle` degrees clockwise as seen from in front of it.
fn turn(face: &mut Surface, facing: Facing, rect: Rect, angle: f32) {
    let (a, b) = facing.tangents();
    let (middle, repeat) = ((rect.min + rect.max) / 2., rect.max.x - rect.min.x);
    let (sin, cos) = angle.to_radians().sin_cos();
    for v in &mut face.vertices {
        let x = (v.position[a] - middle.x) * facing.right();
        let y = v.position[b] - middle.y;
        let at = Vec2::new(x * cos - y * sin, -x * sin - y * cos);
        v.uv = at / repeat + 0.5;
    }
}

/// Maps the part `[min, max]` of a texture onto the rectangle a face fills, upright and left to
/// right as seen from in front of it.
pub(crate) fn span(face: &mut Surface, facing: Facing, rect: Rect, [from, to]: [Vec2; 2]) {
    let (a, b) = facing.tangents();
    let size = rect.max - rect.min;
    for v in &mut face.vertices {
        let at = (Vec2::new(v.position[a], v.position[b]) - rect.min) / size;
        let u = if facing.right() > 0. { at.x } else { 1. - at.x };
        v.uv = from + Vec2::new(u, 1. - at.y) * (to - from);
    }
}

/// Appends a brush model of its own (faces and brushes local to `origin`, within `bounds`) and
/// the entity that shows it; returns it for its light.
pub(crate) fn spawn_model(
    world: &mut World,
    (classname, name, origin): (&str, &str, Vec3),
    (surfaces, brushes, bounds): (Vec<Surface>, Vec<Brush>, Aabb),
    keyvalues: &BTreeMap<String, String>,
) -> Leaf {
    let id = world.brush_models.iter().map(|m| m.id).max().unwrap_or(0) + 1;
    let shown: Vec<String> = surfaces.iter().map(|s| s.material.clone()).collect();
    let brushes = brushes.into_iter().map(|b| Brush {
        contents: hl2_map_edit::brush::contents(b.contents, &shown),
        ..b
    });
    let brushes = brushes.collect();
    world.brush_models.push(BrushModel {
        id,
        surfaces,
        brushes,
        mins: bounds.min,
        maxs: bounds.max,
    });
    let mut properties = vec![
        ("classname".to_owned(), classname.to_owned()),
        ("targetname".to_owned(), name.to_owned()),
        ("model".to_owned(), format!("*{id}")),
        ("origin".to_owned(), coordinates(origin.to_array())),
    ];
    properties.extend(keyvalues.iter().map(|(k, v)| (k.clone(), v.clone())));
    world.entities.push(Entity { properties });
    let model = world.brush_models.len() - 1;
    Leaf { model, origin }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tiled_pane_takes_its_part_of_one_picture_from_both_sides() {
        let texture = Texture {
            repeat: 256.,
            offset: glam::Vec2::new(-65., 255.),
            angle: 0.,
        };
        // A wall that faces -x: seen from there, to the right is -y.
        let front = Facing { axis: 0, sign: -1. };
        let corner = Vec3::new(0., 0., 80.);
        for side in [front, Facing { axis: 0, sign: 1. }] {
            let mut face = polygon_face("ivy", vec![corner, Vec3::ZERO, Vec3::Y], side.normal());
            tile(&mut face, texture, Vec3::new(5., -96., 96.), front);
            let uv = face.vertices[0].uv * 256.;
            assert_eq!([uv.x, uv.y], [31., 79.]);
        }
    }
}
