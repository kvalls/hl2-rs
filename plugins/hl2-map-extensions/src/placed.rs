//! What placed openings bring with them: entities from templates (a door, a window frame),
//! breakable glass panes built as brush models of their own, and moving leaves (`leaf`).

use crate::Catalog;
use crate::format::{EntityKit, Facade, GlassKit, Opening};
use crate::geometry::{Aabb, Facing, Rect, quad};
use crate::leaf::{self, Leaf};
use crate::plan::PlacedOpening;
use glam::{Vec2, Vec3};
use modkit_core::{Brush, BrushModel, Entity, Surface, World};
use std::collections::BTreeMap;

const SOLID: u32 = 1;

/// One placed opening in world terms: its facing, tangent axes and the middle of its depth.
pub(crate) struct Frame {
    pub(crate) facing: Facing,
    pub(crate) depth_mid: f32,
    /// The sign of the way into the room that lists the opening: `facing`'s between rooms,
    /// the other one on a facade.
    pub(crate) inward: f32,
}

impl Frame {
    /// The frame of openings cut `depth` through a facade: the room is behind it.
    fn in_facade(facing: Facing, depth: (f32, f32)) -> Self {
        Self {
            facing,
            depth_mid: (depth.0 + depth.1) / 2.,
            inward: -facing.sign,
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
    pub(crate) fn point(
        &self,
        slot: &PlacedOpening,
        opening: &Opening,
        [along, up, out]: [f32; 3],
    ) -> Vec3 {
        let (a, b) = self.facing.tangents();
        let mut p = Vec3::ZERO;
        p[a] = slot.at[0] - opening.width / 2. + along;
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
    (facing, depth): (Facing, (f32, f32)),
    catalog: &Catalog,
    world: &mut World,
    leaves: &mut Vec<Leaf>,
) -> usize {
    let frame = Frame::in_facade(facing, depth);
    let mut placed = 0;
    for (n, slot) in facade.placed.iter().enumerate() {
        let name = format!("{}_{n}", facade.id);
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
    let Some(opening) = catalog.opening(&slot.opening) else {
        return 0;
    };
    let mut placed = 0;
    for kit in opening.entities.iter().filter_map(|e| catalog.entity(e)) {
        let origin = frame.point(slot, opening, kit.offset);
        world
            .entities
            .push(entity(kit, name, origin, frame.yaw() + kit.yaw));
        placed += 1;
    }
    if let Some(glass) = opening.glass.as_deref().and_then(|g| catalog.glass(g)) {
        let centre = [opening.width / 2., opening.height / 2., 0.];
        let origin = frame.point(slot, opening, centre);
        let size = Vec2::new(opening.width, opening.height);
        add_pane(
            glass,
            (&format!("{name}_glass"), origin, size),
            frame,
            world,
        );
        placed += 1;
    }
    if let Some(kit) = opening.leaf.as_deref().and_then(|l| catalog.leaf(l)) {
        let added = leaf::add(kit, (slot, opening), (frame, name), catalog, world);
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
/// is), with both faces showing the glass once across, and its entity.
fn add_pane(
    kit: &GlassKit,
    (name, origin, size): (&str, Vec3, Vec2),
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
            face
        })
        .collect();
    spawn_model(
        world,
        (&kit.classname, name, origin),
        (surfaces, vec![pane.brush(SOLID)], pane),
        &kit.keyvalues,
    );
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

/// Fills every recognized opening of `facade` (`holes`, tangent-plane rectangles) with a pane
/// of its `glass` or its moving `leaf`, sized to the hole; the facade texture's painted frame
/// stays around it.
pub fn glaze(
    facade: &Facade,
    (facing, depth, holes): (Facing, (f32, f32), &[Rect]),
    catalog: &Catalog,
    world: &mut World,
    leaves: &mut Vec<Leaf>,
) -> usize {
    let frame = Frame::in_facade(facing, depth);
    if let Some(kit) = facade.leaf.as_deref().and_then(|l| catalog.leaf(l)) {
        let before = leaves.len();
        for (n, hole) in holes.iter().enumerate() {
            let size = hole.max - hole.min;
            let opening = Opening {
                id: kit.id.clone(),
                width: size.x,
                height: size.y,
                entities: Vec::new(),
                glass: None,
                leaf: None,
            };
            let slot = PlacedOpening {
                opening: kit.id.clone(),
                at: [hole.min.x + size.x / 2., hole.min.y],
                slide: None,
            };
            let name = format!("{}_window_{n}", facade.id);
            let added = leaf::add(kit, (&slot, &opening), (&frame, &name), catalog, world);
            leaves.extend(added);
        }
        return leaves.len() - before;
    }
    let Some(kit) = facade.glass.as_deref().and_then(|g| catalog.glass(g)) else {
        return 0;
    };
    let (a, b) = facing.tangents();
    for (n, hole) in holes.iter().enumerate() {
        let centre = (hole.min + hole.max) / 2.;
        let mut origin = Vec3::ZERO;
        (origin[a], origin[b], origin[facing.axis]) = (centre.x, centre.y, frame.depth_mid);
        let name = format!("{}_pane_{n}", facade.id);
        add_pane(kit, (&name, origin, hole.max - hole.min), &frame, world);
    }
    holes.len()
}
