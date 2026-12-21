//! What placed openings bring with them: entities from templates (a door, a window frame),
//! breakable glass panes built as brush models of their own, and moving leaves (`leaf`).

use crate::Catalog;
use crate::format::{EntityKit, GlassKit};
use crate::geometry::{Aabb, Facing, Rect, quad};
use crate::leaf::{self, Leaf};
use crate::plan::{Facade, PlacedOpening};
use glam::{Vec2, Vec3};
use modkit_core::{Brush, BrushModel, Entity, Surface, Vertex, World};
use std::collections::BTreeMap;

const WINDOW: u32 = 2;

/// One placed opening in world terms: its facing, tangent axes and the middle of its depth.
pub(crate) struct Frame {
    pub(crate) facing: Facing,
    /// Across the wall, from one face to the other.
    pub(crate) span: (f32, f32),
    /// Where what is placed stands across the wall: its middle at first.
    pub(crate) depth_mid: f32,
    /// The plane of the wall's face on the side it is listed from.
    pub(crate) face: f32,
    /// The sign of the way into the room that lists the opening: `facing`'s between rooms,
    /// the other one on a facade.
    pub(crate) inward: f32,
    /// The way the wall faces whoever sees it as the file lists it: from that room, or from the
    /// street on a facade.
    pub(crate) front: Facing,
}

impl Frame {
    /// The frame of openings cut `depth` through a facade: the room is behind it.
    fn in_facade(facing: Facing, depth: (f32, f32)) -> Self {
        Self {
            facing,
            span: (depth.0.min(depth.1), depth.0.max(depth.1)),
            depth_mid: (depth.0 + depth.1) / 2.,
            face: if facing.sign > 0. {
                depth.0.max(depth.1)
            } else {
                depth.0.min(depth.1)
            },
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
    /// The frame of one opening: at its own depth if it has one.
    fn at_depth_of(&self, slot: &PlacedOpening) -> Self {
        let own = slot.choices.depth.map(|d| self.face - d * self.front.sign);
        Self {
            depth_mid: own.unwrap_or(self.depth_mid),
            ..*self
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

/// Appends the entities and glass of every placed opening of `facade`, cut `depth` deep.
pub fn place(
    facade: &Facade,
    depth: (f32, f32),
    catalog: &Catalog,
    world: &mut World,
    leaves: &mut Vec<Leaf>,
) -> usize {
    let mut placed = 0;
    for (n, slot) in facade.placed.iter().enumerate() {
        let name = format!("{}_{n}", facade.id);
        let mut frame = Frame::in_facade(facade.facing, depth);
        if !facade.profile.is_empty()
            && let Some(arch) = &slot.choices.arch
        {
            frame = frame.at_depth_of(slot);
            let half = arch.half_depth();
            frame.span = (frame.depth_mid - half, frame.depth_mid + half);
        }
        placed += place_opening(slot, (&frame, &name), catalog, world, leaves);
    }
    placed
}

/// Appends one placed opening's entities, glass and moving leaf, named `name`.
pub(crate) fn place_opening(
    slot: &PlacedOpening,
    (frame, name): (&Frame, &str),
    catalog: &Catalog,
    world: &mut World,
    leaves: &mut Vec<Leaf>,
) -> usize {
    let frame = &frame.at_depth_of(slot);
    let opening = &slot.opening;
    let mut placed = 0;
    for kit in opening.entities.iter().filter_map(|e| catalog.entity(e)) {
        let origin = frame.point(slot, kit.offset);
        world
            .entities
            .push(entity(kit, name, origin, frame.yaw() + kit.yaw));
        placed += 1;
    }
    if let Some(glass) = opening.glass.as_deref().and_then(|g| catalog.glass(g)) {
        let centre = [opening.width / 2., opening.height / 2., 0.];
        let origin = frame.point(slot, centre);
        let size = Vec2::new(opening.width, opening.height);
        if let Some(arch) = &slot.choices.arch
            && let Some(panel) = catalog.panel(&arch.panel)
        {
            let cells =
                crate::arch::build(world, origin, frame.facing, size, arch, panel, frame.span);
            for (n, cell) in cells.iter().enumerate() {
                add_cell(
                    glass,
                    (&format!("{name}_glass_{n}"), origin, cell),
                    arch.bend.segment(cell[0].x, cell[1].x),
                    frame,
                    world,
                );
                placed += 1;
            }
        } else {
            add_pane(
                glass,
                (&format!("{name}_glass"), origin, size, 0.),
                None,
                frame,
                world,
            );
            placed += 1;
        }
    }
    if let Some(kit) = opening.leaf.as_deref().and_then(|l| catalog.leaf(l)) {
        let added = leaf::add(kit, slot, (frame, name), catalog, world);
        placed += added.len();
        leaves.extend(added);
    }
    placed
}

pub(crate) fn entity(kit: &EntityKit, name: &str, origin: Vec3, yaw: f32) -> Entity {
    let mut properties = vec![
        ("classname".to_owned(), kit.classname.clone()),
        ("targetname".to_owned(), name.to_owned()),
        (
            "origin".to_owned(),
            format!("{} {} {}", origin.x, origin.y, origin.z),
        ),
        ("angles".to_owned(), format!("0 {} 0", yaw.rem_euclid(360.))),
    ];
    properties.extend(kit.keyvalues.iter().map(|(k, v)| (k.clone(), v.clone())));
    Entity { properties }
}

/// A pane as a brush model of its own (local to its entity's origin, as a compiled brush entity
/// is), with both faces showing the glass once across, turned by `angle`, and its entity, attached to `parent`.
pub(crate) fn add_pane(
    kit: &GlassKit,
    (name, origin, size, angle): (&str, Vec3, Vec2, f32),
    parent: Option<&str>,
    frame: &Frame,
    world: &mut World,
) {
    let (a, b) = frame.facing.tangents();
    let mut half = Vec3::ZERO;
    (half[a], half[b], half[frame.facing.axis]) = (size.x / 2., size.y / 2., kit.thickness / 2.);
    let pane = Aabb {
        min: -half,
        max: half,
    };
    let rect = Rect {
        min: Vec2::new(-half[a], -half[b]),
        max: Vec2::new(half[a], half[b]),
    };
    let surfaces = [1f32, -1.]
        .into_iter()
        .map(|sign| {
            let facing = Facing {
                axis: frame.facing.axis,
                sign,
            };
            let mut face = quad(&kit.material, facing, half[facing.axis] * sign, rect, 1.);
            // The texture spans the pane once.
            span(&mut face, facing, rect, [Vec2::ZERO, Vec2::ONE]);
            if angle != 0. {
                // Seen from behind, the same turn goes the other way.
                let behind = if facing == frame.front { 1. } else { -1. };
                turn(&mut face, facing, size.x, angle * behind);
            }
            face
        })
        .collect();
    let mut keyvalues = kit.keyvalues.clone();
    keyvalues.extend(parent.map(|p| ("parentname".to_owned(), p.to_owned())));
    spawn_model(
        world,
        (&kit.classname, name, origin),
        (surfaces, vec![pane.brush(WINDOW)], pane),
        &keyvalues,
    );
}

/// A pane of a convex outline `cell` (in the opening's plane, from `origin`) as a brush model
/// of its own, both faces showing the glass once across, and its entity.
fn add_cell(
    kit: &GlassKit,
    (name, origin, cell): (&str, Vec3, &[Vec2]),
    slope: crate::arch::Slope,
    frame: &Frame,
    world: &mut World,
) {
    let (a, b) = frame.facing.tangents();
    let half = kit.thickness / 2.;
    let Some(mut brush) =
        crate::geometry::polygon_brush(cell, (-half, half), frame.facing, Vec3::ZERO, WINDOW)
    else {
        return;
    };
    slope.brush(&mut brush, frame.facing, Vec3::ZERO);
    let rect = Rect {
        min: cell.iter().copied().reduce(Vec2::min).unwrap_or_default(),
        max: cell.iter().copied().reduce(Vec2::max).unwrap_or_default(),
    };
    let corners: Vec<Vec3> = cell
        .iter()
        .map(|p| {
            let mut v = Vec3::ZERO;
            (v[a], v[b]) = (p.x, p.y);
            v
        })
        .collect();
    let surfaces = [1f32, -1.]
        .into_iter()
        .map(|sign| {
            let normal = frame.facing.normal() * sign;
            let at = half * sign;
            let corners = corners.iter().map(|&p| {
                let mut q = p;
                q[frame.facing.axis] += at;
                q
            });
            let mut face = polygon_face(&kit.material, corners.collect(), normal);
            span(&mut face, frame.facing, rect, [Vec2::ZERO, Vec2::ONE]);
            slope.surface(&mut face, frame.facing, Vec3::ZERO);
            face
        })
        .collect();
    let mut bounds_min = Vec3::ZERO;
    let mut bounds_max = Vec3::ZERO;
    (bounds_min[a], bounds_max[a]) = (rect.min.x, rect.max.x);
    (bounds_min[b], bounds_max[b]) = (rect.min.y, rect.max.y);
    let slope_min = slope.offset(rect.min.x);
    let slope_max = slope.offset(rect.max.x);
    (bounds_min[frame.facing.axis], bounds_max[frame.facing.axis]) = (
        slope_min.min(slope_max) - half,
        slope_min.max(slope_max) + half,
    );
    let bounds = Aabb {
        min: bounds_min,
        max: bounds_max,
    };
    spawn_model(
        world,
        (&kit.classname, name, origin),
        (surfaces, vec![brush], bounds),
        &kit.keyvalues,
    );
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

/// Maps a texture onto a face about its middle, once every `repeat` units, turned by `angle`
/// degrees clockwise as seen from in front of it.
fn turn(face: &mut Surface, facing: Facing, repeat: f32, angle: f32) {
    let (a, b) = facing.tangents();
    let (sin, cos) = angle.to_radians().sin_cos();
    for v in &mut face.vertices {
        let (x, y) = (v.position[a] * facing.right(), v.position[b]);
        let at = Vec2::new(x * cos - y * sin, -x * sin - y * cos);
        v.uv = at / repeat + 0.5;
    }
}

/// Maps the part `[min, max]` of a texture onto the rectangle a face fills, upright and left to
/// right as seen from in front of it.
pub(crate) fn span(face: &mut Surface, facing: Facing, rect: Rect, [from, to]: [Vec2; 2]) {
    let (a, b) = facing.tangents();
    let right = (-facing.normal()).cross(Vec3::Z)[a];
    let size = rect.max - rect.min;
    for v in &mut face.vertices {
        let at = (Vec2::new(v.position[a], v.position[b]) - rect.min) / size;
        let u = if right > 0. { at.x } else { 1. - at.x };
        v.uv = from + Vec2::new(u, 1. - at.y) * (to - from);
    }
}

/// Appends a brush model of its own (faces and brushes local to `origin`, within `bounds`) and
/// the entity that shows it; returns the model's index.
pub(crate) fn spawn_model(
    world: &mut World,
    (classname, name, origin): (&str, &str, Vec3),
    (surfaces, brushes, bounds): (Vec<Surface>, Vec<Brush>, Aabb),
    keyvalues: &BTreeMap<String, String>,
) -> usize {
    let id = world.brush_models.iter().map(|m| m.id).max().unwrap_or(0) + 1;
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
        (
            "origin".to_owned(),
            format!("{} {} {}", origin.x, origin.y, origin.z),
        ),
    ];
    properties.extend(keyvalues.iter().map(|(k, v)| (k.clone(), v.clone())));
    world.entities.push(Entity { properties });
    world.brush_models.len() - 1
}
