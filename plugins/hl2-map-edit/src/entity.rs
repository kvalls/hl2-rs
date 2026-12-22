//! Brush entities: a box built like a world brush (the same faces and texture mapping) but
//! local to its own origin, so it can be placed, moved and rotated as an entity, with no map
//! reload. A [`Placed`] record holds everything about one: edits change the record, and the
//! entity and its model are built from it, the same when it is placed and when a map's `edits`
//! file brings it back.

use crate::baked::{self, Lit};
use crate::brush::{self, SIDES, Texture};
use crate::edit::{self, Bounds, TextureSpec};
use crate::geometry::{Aabb, Facing};
use crate::polygon::{self, Polygon};
use glam::{Vec2, Vec3};
use modkit_core::{BrushModel, Entity, Surface, Vertex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A box brush entity to spawn: world bounds, material and texture mapping.
#[derive(Clone, Debug, PartialEq)]
pub struct BrushEntity {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub material: String,
    pub texture: TextureSpec,
}

/// A new pose for a brush entity; a part left out stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub entity: usize,
    pub origin: Option<[f32; 3]>,
    /// Source angles in degrees: pitch, yaw, roll.
    pub angles: Option<[f32; 3]>,
}

/// The class spawned brushes take: solid and drawn, with no behaviour of its own.
pub const CLASS: &str = "func_brush";

/// What one side of a placed brush shows; the texture mapping is in the brush's own frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Side {
    #[serde(with = "crate::material")]
    pub material: String,
    #[serde(default, skip_serializing_if = "edit::is_default")]
    pub texture: TextureSpec,
    /// Of a lifted brush, in place of `texture`: each texture coordinate's change per unit
    /// along the side's two tangent axes, and its value at the brush's origin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping: Option<[[f32; 3]; 2]>,
}

impl Side {
    /// Texture coordinates at a point of the side.
    fn uv(&self, p: Vec3, facing: Facing) -> Vec2 {
        let (a, b) = facing.tangents();
        match self.mapping {
            Some(m) => Vec2::from_array(m.map(|[u, v, at]| u * p[a] + v * p[b] + at)),
            None => Texture::from(self.texture).uv(p, facing),
        }
    }
}

/// A placed brush: a box about its own origin, its pose and its six sides.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placed {
    /// Names the record in its file, from 1; 0 until it is stored.
    pub id: u32,
    pub origin: [f32; 3],
    /// Source angles in degrees: pitch, yaw, roll.
    #[serde(default, skip_serializing_if = "unturned")]
    pub angles: [f32; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// What it is made of (`CONTENTS_*`): solid, unless lifted from a window or grate.
    #[serde(default = "solid", skip_serializing_if = "is_solid")]
    pub contents: u32,
    /// The map brush it was lifted from, whose baked light it keeps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifted: Option<Bounds>,
    /// By name, `-x` to `+z`: all six.
    pub sides: BTreeMap<String, Side>,
}

fn unturned(angles: &[f32; 3]) -> bool {
    *angles == [0.; 3]
}

fn solid() -> u32 {
    brush::SOLID
}

fn is_solid(contents: &u32) -> bool {
    *contents == brush::SOLID
}

impl From<&BrushEntity> for Placed {
    /// The box about its centre, showing the texture where world bounds would put it.
    fn from(spec: &BrushEntity) -> Self {
        let (min, max) = (Vec3::from(spec.min), Vec3::from(spec.max));
        let centre = (min + max) / 2.;
        let half = (max - min) / 2.;
        let TextureSpec {
            repeat,
            offset,
            angle,
        } = spec.texture;
        let side = |facing: Facing| {
            // `Texture::uv` at a point of the box, from its local position. Whole repeats
            // look the same.
            let (a, b) = facing.tangents();
            let offset = [offset[0] + centre[a], offset[1] - centre[b]];
            let texture = TextureSpec {
                repeat,
                offset: offset.map(|v| if repeat > 0. { v.rem_euclid(repeat) } else { v }),
                angle,
            };
            let material = spec.material.to_ascii_lowercase();
            let side = Side {
                material,
                texture,
                mapping: None,
            };
            (facing.name().to_owned(), side)
        };
        Self {
            id: 0,
            origin: centre.to_array(),
            angles: [0.; 3],
            min: (-half).to_array(),
            max: half.to_array(),
            contents: brush::SOLID,
            lifted: None,
            sides: SIDES.into_iter().map(side).collect(),
        }
    }
}

impl Placed {
    /// Refuses a record no brush can be built from.
    pub fn check(&self) -> Result<(), String> {
        let numbers = [self.origin, self.angles, self.min, self.max];
        if !numbers.iter().flatten().all(|v| v.is_finite()) {
            return Err("a number is not finite".into());
        }
        if self.bounds().is_empty() {
            return Err("an empty box: min must be below max on every axis".into());
        }
        if self.sides.len() != SIDES.len() {
            return Err("sides: give all of -x, +x, -y, +y, -z and +z".into());
        }
        for (name, side) in &self.sides {
            edit::facing(name)?;
            edit::check_paint(Some(&side.material), Some(&side.texture))?;
            if !side
                .mapping
                .iter()
                .flatten()
                .flatten()
                .all(|v| v.is_finite())
            {
                return Err(format!("side {name}: a number of mapping is not finite"));
            }
        }
        if let Some(lifted) = self.lifted {
            edit::aabb(lifted)?;
        }
        Ok(())
    }

    fn bounds(&self) -> Aabb {
        Aabb::from_bounds([self.min, self.max])
    }

    /// Its brush model, local to its origin; the host gives it an id. `light` is the baked
    /// light of the map brush it was lifted from ([`crate::lift::light`]), empty for others.
    pub fn model(&self, light: &[Lit]) -> BrushModel {
        let b = self.bounds();
        let faces = |facing: Facing| {
            let side = self.sides.get(facing.name());
            side.map_or_else(Vec::new, |side| faces(side, facing, b, light))
        };
        let sides: Vec<String> = self.sides.values().map(|s| s.material.clone()).collect();
        BrushModel {
            id: 0,
            surfaces: SIDES.into_iter().flat_map(faces).collect(),
            brushes: vec![b.brush(brush::contents(self.contents, &sides))],
            mins: b.min,
            maxs: b.max,
        }
    }

    /// Its entity keys; the host adds the model's.
    pub fn entity(&self) -> Entity {
        let show = |p: [f32; 3]| p.map(|v| v.to_string()).join(" ");
        Entity {
            properties: vec![
                ("classname".into(), CLASS.into()),
                ("origin".into(), show(self.origin)),
                ("angles".into(), show(self.angles)),
            ],
        }
    }

    /// The same model, whatever the id and pose.
    pub fn same_shape(&self, other: &Self) -> bool {
        (self.min, self.max) == (other.min, other.max) && self.sides == other.sides
    }

    pub fn posed(&self, pose: Pose) -> Self {
        Self {
            origin: pose.origin.unwrap_or(self.origin),
            angles: pose.angles.unwrap_or(self.angles),
            ..self.clone()
        }
    }

    /// New bounds about its origin. Each side keeps its material and its texture where it
    /// lay, so a side that does not move shows more or less of the same picture.
    pub fn sized(&self, size: Size) -> Result<Self, String> {
        let (min, max) = (size.min, size.max);
        let sized = Self {
            min,
            max,
            ..self.clone()
        };
        sized.check().map(|()| sized)
    }

    /// A side (or every side) painted: a new material, a new texture mapping in the brush's
    /// own frame, or both; a part left out stays.
    pub fn painted(&self, painting: &Painting) -> Result<Self, String> {
        edit::check_paint(painting.material.as_deref(), painting.texture.as_ref())?;
        let mut painted = self.clone();
        for facing in edit::facings(&painting.side)? {
            let Some(side) = painted.sides.get_mut(facing.name()) else {
                continue;
            };
            if let Some(material) = &painting.material {
                side.material = material.to_ascii_lowercase();
            }
            if let Some(texture) = painting.texture {
                (side.texture, side.mapping) = (texture, None);
            }
        }
        painted.check().map(|()| painted)
    }
}

/// One side's faces: a single one, or lit by `light` where the map brush had light there and,
/// beyond, by the nearest of it.
fn faces(side: &Side, facing: Facing, b: Aabb, light: &[Lit]) -> Vec<Surface> {
    let at = brush::side_at(b, facing);
    let normal = facing.normal();
    let mut whole = brush::face(&side.material, (facing, at), b, side.texture.into());
    for v in &mut whole.vertices {
        v.uv = side.uv(v.position, facing);
    }
    if light.is_empty() {
        return vec![whole];
    }
    let mut rest = vec![whole.vertices.iter().map(|v| v.position).collect()];
    let mut within = b.brush(brush::SOLID).planes;
    within.retain(|p| p.normal.dot(normal).abs() < 0.5);
    // Where the brush was lit; a side moved by a resize keeps it.
    let mut pieces: Vec<(Polygon, &Lit)> = Vec::new();
    let mut own: Vec<Lit> = Vec::new();
    for lit in light.iter().filter(|l| l.normal.dot(normal) > 0.999) {
        let to = at - lit.position[0][facing.axis];
        own.push(lit.clone().moved(normal.abs() * to));
    }
    for lit in &own {
        rest = polygon::outside(rest, &polygon::prism(lit.position, normal));
        pieces.push((polygon::inside(&lit.position, &within), lit));
    }
    for polygon in rest {
        let centre = polygon.iter().sum::<Vec3>() / polygon.len() as f32;
        let nearest = baked::nearest(&own, centre, normal);
        if let Some(lit) = nearest.or_else(|| baked::nearest(light, centre, normal)) {
            pieces.push((polygon, lit));
        }
    }
    let mut pages = BTreeMap::<usize, Surface>::new();
    for (polygon, lit) in pieces {
        let surface = pages.entry(lit.page).or_insert_with(|| Surface {
            lightmap: Some(lit.page),
            vertices: Vec::new(),
            indices: Vec::new(),
            ..whole.clone()
        });
        for position in polygon::triangles(&polygon, normal, true).concat() {
            surface.indices.push(surface.vertices.len() as u32);
            surface.vertices.push(Vertex {
                uv: side.uv(position, facing),
                light_uv: lit.at(position),
                position,
                ..whole.vertices[0].clone()
            });
        }
    }
    pages.into_values().collect()
}

/// Paint for a placed brush entity: `side` is `-x` to `+z` in its own frame, or `all`.
#[derive(Clone, Debug, PartialEq)]
pub struct Painting {
    pub entity: usize,
    pub side: String,
    /// `None` keeps each side's material.
    pub material: Option<String>,
    /// `None` keeps each side's texture mapping.
    pub texture: Option<TextureSpec>,
}

/// New local bounds for a placed brush entity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub entity: usize,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::Sides;
    use modkit_core::{Surface, World};

    fn spec() -> BrushEntity {
        BrushEntity {
            min: [100., 0., 0.],
            max: [164., 32., 16.],
            material: "Dev/Wall".into(),
            texture: TextureSpec {
                repeat: 64.,
                offset: [5., 9.],
                angle: 0.,
            },
        }
    }

    fn top(placed: &Placed) -> Surface {
        let surfaces = placed.model(&[]).surfaces;
        let mut top = surfaces
            .into_iter()
            .filter(|s| s.vertices[0].normal.z > 0.5);
        top.next().unwrap()
    }

    fn uv(placed: &Placed, x: f32) -> glam::Vec2 {
        let top = top(placed);
        let at = |v: &&modkit_core::Vertex| v.position.x == x && v.position.y == -16.;
        top.vertices.iter().find(at).unwrap().uv
    }

    /// The same box as a world brush, up to whole texture repeats, about its centre.
    #[test]
    fn a_spawned_box_is_local_to_its_centre_and_textured_like_a_world_brush() {
        let spec = spec();
        let placed = Placed::from(&spec);
        placed.check().unwrap();
        let entity = placed.entity();
        assert_eq!(entity.get("origin"), Some("132 16 8"));
        assert_eq!(entity.get("classname"), Some(CLASS));
        let model = placed.model(&[]);
        assert_eq!(model.mins, Vec3::new(-32., -16., -8.));
        assert_eq!(model.maxs, Vec3::new(32., 16., 8.));
        assert_eq!((model.surfaces.len(), model.brushes.len()), (6, 1));
        let mut world = World::default();
        let sides = Sides::all(&spec.material, spec.texture.into());
        let (min, max) = (spec.min.into(), spec.max.into());
        brush::add(&mut world, Aabb { min, max }, &sides, brush::SOLID);
        for (own, other) in model.surfaces.iter().zip(&world.surfaces) {
            assert_eq!(
                (&own.material, &own.indices),
                (&other.material, &other.indices)
            );
            for (a, b) in own.vertices.iter().zip(&other.vertices) {
                assert_eq!(a.position + Vec3::new(132., 16., 8.), b.position);
                let apart = a.uv - b.uv;
                assert!((apart - apart.round()).length() < 1e-4, "{apart}");
            }
        }
    }

    #[test]
    fn size_and_paint_keep_what_they_do_not_name() {
        let mut placed = Placed::from(&spec());
        placed.sides.get_mut("+z").unwrap().material = "dev/top".into();
        let size = |min, max| Size {
            entity: 0,
            min,
            max,
        };
        let grown = placed.sized(size([-32., -16., -8.], [96., 16., 40.]));
        let grown = grown.unwrap();
        assert_eq!(grown.model(&[]).maxs, Vec3::new(96., 16., 40.));
        assert_eq!(top(&grown).material, "dev/top");
        assert!(top(&grown).vertices.iter().all(|v| v.position.z == 40.));
        assert_eq!(uv(&grown, -32.), uv(&placed, -32.));
        assert_eq!(uv(&grown, 96.), uv(&placed, -32.) + glam::Vec2::X * 2.);
        assert!(placed.sized(size([0.; 3], [8., 0., 8.])).is_err(), "empty");
        assert!(placed.sized(size([0.; 3], [8., f32::NAN, 8.])).is_err());

        let paint = |side: &str, material: Option<&str>, texture| Painting {
            entity: 0,
            side: side.into(),
            material: material.map(str::to_owned),
            texture,
        };
        // A material alone keeps the mapping, a mapping alone the material.
        let gold = placed
            .painted(&paint("+z", Some("Metal/Gold"), None))
            .unwrap();
        assert_eq!(top(&gold).material, "metal/gold");
        assert_eq!(uv(&gold, 32.), uv(&placed, 32.));
        let others = gold.sides.values().filter(|s| s.material == "dev/wall");
        assert_eq!(others.count(), 5);
        let half = TextureSpec {
            repeat: 32.,
            offset: [0.; 2],
            angle: 0.,
        };
        let finer = placed.painted(&paint("all", None, Some(half))).unwrap();
        assert_eq!(top(&finer).material, "dev/top");
        assert_eq!(uv(&finer, -32.).x, -1.);
        let zero = TextureSpec { repeat: 0., ..half };
        for bad in [
            paint("all", None, Some(zero)),
            paint("+z", None, None),
            paint("up", Some("a"), None),
        ] {
            assert!(placed.painted(&bad).is_err(), "{bad:?}");
        }
    }

    /// A record read back from its JSON is the one written, to the last bit.
    #[test]
    fn a_record_survives_its_json() {
        let turned = Pose {
            entity: 0,
            origin: Some([0.1, -1.0e-3, 12345.678]),
            angles: Some([0., 33.3, 1. / 3.]),
        };
        let placed = Placed::from(&spec()).posed(turned);
        let text = serde_json::to_string(&placed).unwrap();
        assert_eq!(serde_json::from_str::<Placed>(&text).unwrap(), placed);
        let flat = serde_json::to_string(&Placed::from(&spec())).unwrap();
        assert!(!flat.contains("angles"), "{flat}");
        let mut open = placed.clone();
        open.sides.remove("+z");
        assert!(open.check().unwrap_err().contains("all of"));
    }
}
