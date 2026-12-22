//! Brush edits as data: what a map file lists and a console command appends. Brushes are named
//! by their bounds (to a unit), so an edit list reads the same on any build of the map, and
//! edits apply in order (a reshaped brush is named by its new bounds afterwards).

use crate::brush::{self, Paint, SIDES, Sides, Texture};
use crate::fill;
use crate::geometry::{Aabb, Facing};
use crate::sky;
use glam::Vec2;
use modkit_core::World;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A box as `[[min x, y, z], [max x, y, z]]`.
pub type Bounds = [[f32; 3]; 2];

/// One brush edit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    /// A new solid box: `material` on every side, `sides` overriding some (`"+z": ...`).
    Add {
        min: [f32; 3],
        max: [f32; 3],
        material: String,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        sides: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "is_default")]
        texture: TextureSpec,
        /// Sides that shine by themselves, as a screen does: their light whatever falls on
        /// them, 1 the material as it is.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        glow: BTreeMap<String, f32>,
    },
    Remove {
        brush: Bounds,
    },
    /// Move or resize a brush: its new box; faces are made again with `texture`.
    Reshape {
        brush: Bounds,
        min: [f32; 3],
        max: [f32; 3],
        /// None keeps each face's texture repeat.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        texture: Option<TextureSpec>,
    },
    /// A box cut through a brush; the hole's walls inside it get `material`.
    Cut {
        brush: Bounds,
        hole: Bounds,
        material: String,
        #[serde(default, skip_serializing_if = "is_default")]
        texture: TextureSpec,
    },
    /// One side's material, texture mapping or both.
    Paint {
        brush: Bounds,
        side: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        material: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        texture: Option<TextureSpec>,
    },
}

/// A world-planar texture mapping: units per texture tile and a shift in units.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextureSpec {
    #[serde(default = "default_repeat")]
    pub repeat: f32,
    #[serde(default)]
    pub offset: [f32; 2],
    /// Degrees the texture is turned, clockwise about its origin.
    #[serde(default)]
    pub angle: f32,
}

impl Default for TextureSpec {
    fn default() -> Self {
        Self {
            repeat: default_repeat(),
            offset: [0.; 2],
            angle: 0.,
        }
    }
}

impl From<TextureSpec> for Texture {
    fn from(spec: TextureSpec) -> Self {
        Texture {
            repeat: spec.repeat,
            offset: Vec2::from_array(spec.offset),
            angle: spec.angle,
        }
    }
}

fn default_repeat() -> f32 {
    128.
}

pub(crate) fn is_default(spec: &TextureSpec) -> bool {
    *spec == TextureSpec::default()
}

/// The box of `[min, max]`, rejecting an empty one.
pub fn aabb(b: Bounds) -> Result<Aabb, String> {
    let b = Aabb::from_bounds(b);
    if b.is_empty() {
        return Err(format!("empty box {:?}..{:?}", b.min, b.max));
    }
    Ok(b)
}

/// A side name, `-x` to `+z`.
pub fn facing(side: &str) -> Result<Facing, String> {
    Facing::parse(side).ok_or_else(|| format!("side {side}: use -x, +x, -y, +y, -z or +z"))
}

/// The sides a paint names: one, or `all`.
pub fn facings(side: &str) -> Result<Vec<Facing>, String> {
    if side.eq_ignore_ascii_case("all") {
        return Ok(SIDES.to_vec());
    }
    Facing::parse(side)
        .map(|side| vec![side])
        .ok_or_else(|| format!("side {side}: use -x, +x, -y, +y, -z, +z or all"))
}

/// Refuses a texture mapping without a size.
fn texture(spec: &TextureSpec) -> Result<(), String> {
    (spec.repeat.is_finite() && spec.repeat > 0.)
        .then_some(())
        .ok_or_else(|| format!("texture repeat {}: must be above 0", spec.repeat))
}

/// Checks what a paint puts on a side: something, and a usable texture mapping.
pub fn check_paint(material: Option<&str>, spec: Option<&TextureSpec>) -> Result<(), String> {
    if material.is_none() && spec.is_none() {
        return Err("paint: give a material, a texture or both".into());
    }
    spec.map_or(Ok(()), texture)
}

/// Checks an edit on its own (boxes, sides, texture), before any world is at hand.
pub fn check(edit: &Edit) -> Result<(), String> {
    match edit {
        Edit::Add {
            min,
            max,
            sides,
            texture: spec,
            glow,
            ..
        } => {
            aabb([*min, *max])?;
            for side in sides.keys().chain(glow.keys()) {
                facing(side)?;
            }
            if let Some((side, light)) = glow.iter().find(|(_, l)| !(l.is_finite() && **l >= 0.)) {
                return Err(format!("glow {side} {light}: must be 0 or more"));
            }
            texture(spec)
        }
        Edit::Remove { brush } => aabb(*brush).map(drop),
        Edit::Reshape {
            brush,
            min,
            max,
            texture: spec,
        } => {
            aabb(*brush)?;
            aabb([*min, *max])?;
            spec.as_ref().map_or(Ok(()), texture)
        }
        Edit::Cut {
            brush,
            hole,
            texture: spec,
            ..
        } => {
            aabb(*brush)?;
            aabb(*hole)?;
            texture(spec)
        }
        Edit::Paint {
            brush,
            side,
            material,
            texture: spec,
        } => {
            aabb(*brush)?;
            facings(side)?;
            check_paint(material.as_deref(), spec.as_ref())
        }
    }
}

/// What an edit applied to the live map changed, for the host to refresh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    /// Map brushes whose side materials changed.
    pub painted: Vec<usize>,
    /// Map surfaces whose triangles changed, appended ones included, in order.
    pub surfaces: Vec<usize>,
}

/// Whether the live map takes `edit` as it is (`apply_live`). One that changes what is solid
/// changes the light around it too, for which the map is built again.
pub fn takes_live(world: &World, edit: &Edit) -> bool {
    match edit {
        Edit::Paint { brush, side, .. } => {
            let sides = facings(side).unwrap_or_default();
            named(world, *brush).map_or(true, |index| {
                (sides.into_iter()).all(|facing| brush::paints_live(world, index, facing))
            })
        }
        _ => false,
    }
}

/// Applies an edit the live map takes as it is, the same way `apply` would (today `paint`);
/// `None` for the others.
pub fn apply_live(world: &mut World, edit: &Edit) -> Option<Result<Change, String>> {
    if !takes_live(world, edit) {
        return None;
    }
    let live = |world: &mut World| match edit {
        Edit::Paint {
            brush,
            side,
            material,
            texture,
        } => {
            let index = named(world, *brush)?;
            let paint = Paint {
                material: material.clone(),
                texture: texture.map(Into::into),
            };
            let mut surfaces = std::collections::BTreeSet::new();
            for facing in facings(side)? {
                surfaces.extend(brush::paint_live(world, index, facing, &paint)?);
            }
            Ok(Change {
                painted: vec![index],
                surfaces: surfaces.into_iter().collect(),
            })
        }
        _ => Err("needs a reload".into()),
    };
    Some(check(edit).and_then(|()| live(world)))
}

/// What taking a brush out of `region` brings to light: faces on the solid sides around (their
/// number is returned), and the sky.
fn uncover(world: &mut World, region: Aabb, fallback: &str) -> usize {
    let surfaces = fill::uncovered(world, region, fallback);
    sky::opened(world, region);
    surfaces
}

/// The material a brush shows, for neighbours that have none.
fn most_shown(world: &World, index: usize) -> String {
    let sides = world.brush_side_materials.get(index);
    let shown = sides.and_then(|m| m.iter().find(|m| brush::is_shown(m)));
    shown.cloned().unwrap_or_default()
}

/// The brush with bounds `b`.
pub(crate) fn named(world: &World, b: Bounds) -> Result<usize, String> {
    let b = Aabb::from_bounds(b);
    brush::by_bounds(world, b)
        .ok_or_else(|| format!("no brush with bounds {:?}..{:?}", b.min, b.max))
}

/// Applies one edit; returns how many brushes and surfaces changed.
pub fn apply(world: &mut World, edit: &Edit) -> Result<usize, String> {
    check(edit)?;
    let find = named;
    match edit {
        Edit::Add {
            min,
            max,
            material,
            sides,
            texture,
            glow: _,
        } => {
            let mut all = Sides::all(material, (*texture).into());
            for (side, material) in sides {
                let facing = facing(side)?;
                let i = SIDES.iter().position(|f| *f == facing).unwrap_or_default();
                all.materials[i] = material.to_ascii_lowercase();
            }
            brush::add(world, aabb([*min, *max])?, &all, brush::SOLID);
            Ok(1)
        }
        Edit::Remove { brush } => {
            let index = find(world, *brush)?;
            let shown = most_shown(world, index);
            let changed = brush::remove(world, index)?;
            Ok(changed + 1 + uncover(world, aabb(*brush)?, &shown))
        }
        Edit::Reshape {
            brush,
            min,
            max,
            texture,
        } => {
            let index = find(world, *brush)?;
            let shown = most_shown(world, index);
            let to = aabb([*min, *max])?;
            let changed = brush::reshape(world, index, to, texture.map(Into::into))?;
            Ok(changed + uncover(world, aabb(*brush)?, &shown))
        }
        Edit::Cut {
            brush,
            hole,
            material,
            texture,
        } => {
            let index = find(world, *brush)?;
            let walls = Sides::all(material, (*texture).into());
            let (b, hole) = (aabb(*brush)?, aabb(*hole)?);
            let changed = brush::cut(world, index, hole, &walls)?;
            let open = Aabb {
                min: b.min.max(hole.min),
                max: b.max.min(hole.max),
            };
            Ok(changed + uncover(world, open, material))
        }
        Edit::Paint {
            brush,
            side,
            material,
            texture,
        } => {
            let index = find(world, *brush)?;
            let paint = Paint {
                material: material.clone(),
                texture: texture.map(Into::into),
            };
            let sides = facings(side)?.into_iter();
            sides
                .map(|side| brush::paint(world, index, side, &paint))
                .sum()
        }
    }
}

impl Edit {
    /// A new box with one material on every side.
    pub(crate) fn plain_box([min, max]: Bounds, material: &str, texture: TextureSpec) -> Self {
        Self::Add {
            min,
            max,
            material: material.to_owned(),
            sides: BTreeMap::new(),
            texture,
            glow: BTreeMap::new(),
        }
    }

    /// The sides it makes that shine by themselves: the brush, the side and its light.
    pub fn glows(&self) -> Vec<(Aabb, Facing, f32)> {
        let Edit::Add { min, max, glow, .. } = self else {
            return Vec::new();
        };
        let brush = Aabb::from_bounds([*min, *max]);
        let sides = glow.iter();
        sides
            .filter_map(|(side, light)| Some((brush, Facing::parse(side)?, *light)))
            .collect()
    }

    /// Whether it changes what is solid, and with it the light around.
    pub fn reshapes(&self) -> bool {
        !matches!(self, Edit::Paint { .. })
    }

    /// The materials it puts on faces.
    pub fn materials(&self) -> Vec<&str> {
        match self {
            Edit::Add {
                material, sides, ..
            } => std::iter::once(material.as_str())
                .chain(sides.values().map(String::as_str))
                .collect(),
            Edit::Cut { material, .. } => vec![material.as_str()],
            Edit::Paint { material, .. } => material.as_deref().into_iter().collect(),
            Edit::Remove { .. } | Edit::Reshape { .. } => Vec::new(),
        }
    }
}
