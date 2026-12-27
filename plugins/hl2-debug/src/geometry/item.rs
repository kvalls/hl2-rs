//! Single things in numbers, for a message's snapshot (`crate::messages`): what the crosshair is
//! on, and the props and brush entities around the player.

use super::outline::angles;
use super::shape::{Met, Pose, Shape, corners};
use super::{Camera, Survey, distance_to, tenth, tenths};
use glam::Vec3;
use hl2_map_edit::{brush, command, geometry::Aabb};
use modkit_core::World;
use serde::Serialize;

/// Most things listed around the player, and how far they are looked for.
const NEARBY_LIMIT: usize = 64;
const NEARBY_RANGE: f32 = 1024.;

/// A brush, a brush entity or a prop.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    /// `brush`, `entity`, `static prop` or `npc`.
    pub kind: &'static str,
    /// The index of the brush, of the entity, or of the static prop among the map's models.
    pub id: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<[f32; 3]>,
    /// Pitch, yaw and roll, degrees.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub angles: Option<[f32; 3]>,
    /// The box around it in the world.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[[f32; 3]; 2]>,
    /// Along its own axes, as it is scaled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<[f32; 3]>,
    /// Of a brush, those of the side aimed at.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<String>,
    pub distance: f32,
}

/// What the crosshair is on.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Aim {
    #[serde(flatten)]
    pub item: Item,
    /// The exact point aimed at.
    pub point: [f32; 3],
    /// The brush side it is on (`-x` ... `+z`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
    /// As `debug_geometry` describes it, with the point on that side or in the thing's own frame.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<String>,
}

impl Item {
    /// An entity by number, with nothing yet known about its place.
    pub fn entity(world: &World, kind: &'static str, id: usize, distance: f32) -> Self {
        let entity = &world.entities[id];
        let key = |key| entity.get(key).filter(|v| !v.is_empty()).map(str::to_owned);
        Self {
            kind,
            id,
            class: Some(entity.class().to_owned()),
            name: key("targetname"),
            model: key("model"),
            origin: None,
            angles: None,
            bounds: None,
            size: None,
            materials: Vec::new(),
            distance: tenth(distance),
        }
    }

    /// Its short name in a message's line: `func_door 212`, `brush 40`, `static prop 7`.
    pub fn label(&self) -> String {
        format!("{} {}", self.class.as_deref().unwrap_or(self.kind), self.id)
    }
}

impl Survey {
    /// What the crosshair of `camera` is on.
    pub fn aim(&mut self, world: &World, camera: &Camera, pose: Pose) -> Option<Aim> {
        self.index.update(world);
        let picker = brush::Picker::new(world, brush::VISIBLE);
        let (met, details) = self.crosshair(world, (camera, pose), &picker)?;
        let mut item = self.item(world, met.shape, pose, met.distance)?;
        if let Some(hit) = met.side {
            item.materials = side_materials(world, hit);
        }
        Some(Aim {
            item,
            point: tenths(met.point),
            side: side_of(met),
            details: details.lines,
        })
    }

    /// Props and brush entities around a point, nearest first.
    pub fn nearby(&mut self, world: &World, from: Vec3, pose: Pose) -> Vec<Item> {
        let mut found = self.near(world, from, NEARBY_RANGE, pose);
        found.truncate(NEARBY_LIMIT);
        found
    }

    /// Every prop and brush entity within `range` of a point, nearest first.
    pub fn near(&mut self, world: &World, from: Vec3, range: f32, pose: Pose) -> Vec<Item> {
        self.index.update(world);
        let shapes = self.index.shapes().collect();
        self.items(world, shapes, (from, range), pose)
    }

    /// The map's own visible brushes within `range` of a point, nearest first.
    pub fn brushes_near(&self, world: &World, from: Vec3, range: f32, pose: Pose) -> Vec<Item> {
        let seen = |i: &usize| world.brushes[*i].contents & brush::VISIBLE != 0;
        let shapes = (0..world.brushes.len()).filter(seen).map(Shape::Brush);
        self.items(world, shapes.collect(), (from, range), pose)
    }

    fn items(
        &self,
        world: &World,
        shapes: Vec<Shape>,
        (from, range): (Vec3, f32),
        pose: Pose,
    ) -> Vec<Item> {
        let mut found: Vec<(f32, Shape)> = (shapes.into_iter())
            .filter_map(|shape| {
                let distance = distance_to(self.world_box(world, shape, pose)?, from);
                (distance <= range).then_some((distance, shape))
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        found
            .into_iter()
            .filter_map(|(distance, shape)| self.item(world, shape, pose, distance))
            .collect()
    }

    fn world_box(&self, world: &World, shape: Shape, pose: Pose) -> Option<Aabb> {
        let frame = self.index.frame(world, shape, pose)?;
        let points = corners(self.index.bounds(world, shape)?).map(|p| frame.transform_point3(p));
        let (min, max) = (points.iter()).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &p| {
            (lo.min(p), hi.max(p))
        });
        Some(Aabb { min, max })
    }

    fn item(&self, world: &World, shape: Shape, pose: Pose, distance: f32) -> Option<Item> {
        let mut item = match shape {
            Shape::Entity(id) => Item::entity(world, "entity", id, distance),
            Shape::Npc(id) => Item::entity(world, "npc", id, distance),
            Shape::Prop(n) => match world.model_instances[n].entity {
                Some(id) if id < world.entities.len() => {
                    Item::entity(world, "entity", id, distance)
                }
                _ => plain("static prop", n, distance),
            },
            Shape::Brush(i) => plain("brush", i, distance),
        };
        if let Shape::Prop(n) = shape {
            item.model = Some(world.model_instances[n].model.clone());
        }
        let frame = self.index.frame(world, shape, pose)?;
        let (scale, rotation, origin) = frame.to_scale_rotation_translation();
        if !matches!(shape, Shape::Brush(_)) {
            item.origin = Some(tenths(origin));
            item.angles = Some(tenths(angles(rotation)));
        }
        item.bounds = (self.world_box(world, shape, pose)).map(|b| [tenths(b.min), tenths(b.max)]);
        item.size = (self.index.bounds(world, shape)).map(|b| tenths((b.max - b.min) * scale));
        let materials = self.index.materials(world, shape).into_iter();
        item.materials = materials.map(str::to_owned).collect();
        Some(item)
    }
}

fn plain(kind: &'static str, id: usize, distance: f32) -> Item {
    Item {
        kind,
        id,
        class: None,
        name: None,
        model: None,
        origin: None,
        angles: None,
        bounds: None,
        size: None,
        materials: Vec::new(),
        distance: tenth(distance),
    }
}

fn side_of(met: Met) -> Option<String> {
    met.side
        .map(|hit| command::side_name(command::facing_of(hit.normal)))
}

/// The material of a brush's side, then what else is drawn there (paint, or a stain over it).
fn side_materials(world: &World, hit: brush::Hit) -> Vec<String> {
    // Not only boxes: the plane that faces the same way.
    let recorded = world.brushes.get(hit.brush).and_then(|brush| {
        let mut planes = brush.planes.iter();
        let plane = planes.position(|p| p.normal.dot(hit.normal) > 0.999)?;
        world
            .brush_side_materials
            .get(hit.brush)?
            .get(plane)
            .cloned()
    });
    let facing = command::facing_of(hit.normal);
    let sides = brush::sides(world, hit.brush).unwrap_or_default();
    let side = sides.into_iter().find(|s| s.facing == facing);
    let mut found: Vec<String> = recorded.into_iter().collect();
    found.extend(side.and_then(|s| s.face).map(|f| f.0));
    found.retain(|m| !m.is_empty());
    found.dedup();
    found
}
