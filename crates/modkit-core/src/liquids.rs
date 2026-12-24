//! Where water and slime are: the map's liquid brushes (`CONTENTS_WATER`, `CONTENTS_SLIME`).
use crate::{Brush, Plane};
use glam::Vec3;
use serde::Serialize;

pub const CONTENTS_SLIME: u32 = 0x10;
/// MASK_WATER without moving brushes: water and slime.
pub const CONTENTS_LIQUID: u32 = 0x20 | CONTENTS_SLIME;

/// What a point is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Liquid {
    Water,
    Slime,
}

#[derive(Clone, Debug)]
struct Volume {
    min: Vec3,
    max: Vec3,
    planes: Vec<Plane>,
    liquid: Liquid,
}

/// The liquid brushes of a map, asked point by point (`GetPointContents`).
#[derive(Clone, Debug, Default)]
pub struct Liquids(Vec<Volume>);

impl Liquids {
    /// Brushes of other contents are left out.
    pub fn new<'a>(brushes: impl IntoIterator<Item = &'a Brush>) -> Self {
        let wet = |brush: &&Brush| brush.contents & CONTENTS_LIQUID != 0;
        Self(brushes.into_iter().filter(wet).map(Volume::of).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn at(&self, point: Vec3) -> Option<Liquid> {
        (self.0.iter())
            .find(|volume| volume.holds(point))
            .map(|volume| volume.liquid)
    }
}

impl Volume {
    fn of(brush: &Brush) -> Self {
        let (mut min, mut max) = (Vec3::NEG_INFINITY, Vec3::INFINITY);
        for plane in &brush.planes {
            for (axis, unit) in Vec3::AXES.into_iter().enumerate() {
                if plane.normal == unit {
                    max[axis] = max[axis].min(plane.distance);
                } else if plane.normal == -unit {
                    min[axis] = min[axis].max(-plane.distance);
                }
            }
        }
        let liquid = if brush.contents & CONTENTS_SLIME != 0 {
            Liquid::Slime
        } else {
            Liquid::Water
        };
        Self {
            min,
            max,
            planes: brush.planes.clone(),
            liquid,
        }
    }

    fn holds(&self, point: Vec3) -> bool {
        point.cmpge(self.min).all()
            && point.cmple(self.max).all()
            && (self.planes.iter()).all(|plane| plane.normal.dot(point) <= plane.distance)
    }
}
