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

    /// Where a line from outside first gets into a liquid, as a part of the line.
    pub fn enter(&self, start: Vec3, end: Vec3) -> Option<(f32, Liquid)> {
        (self.0.iter())
            .filter_map(|volume| Some((volume.span(start, end)?.0, volume.liquid)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// How far a point is under the surface, straight up; 0 outside. Water may be made of
    /// several brushes, one on top of the other.
    pub fn depth(&self, point: Vec3) -> f32 {
        const REACH: f32 = 8192.;
        let mut top = point;
        loop {
            let above = top + Vec3::Z * REACH;
            let higher = (self.0.iter())
                .filter(|volume| volume.holds(top))
                .filter_map(|volume| volume.span(top, above))
                .fold(0f32, |higher, (_, leave)| higher.max(leave * REACH));
            if higher < 0.01 {
                return top.z - point.z;
            }
            top.z += higher;
        }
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

    /// The part of a line inside, as fractions of the line.
    fn span(&self, start: Vec3, end: Vec3) -> Option<(f32, f32)> {
        let (mut enter, mut leave) = (0f32, 1f32);
        for plane in &self.planes {
            let from = plane.normal.dot(start) - plane.distance;
            let to = plane.normal.dot(end) - plane.distance;
            if from > 0. && to > 0. {
                return None;
            }
            if from > 0. {
                enter = enter.max(from / (from - to));
            } else if to > 0. {
                leave = leave.min(from / (from - to));
            }
        }
        (enter < leave).then_some((enter, leave))
    }

    fn holds(&self, point: Vec3) -> bool {
        point.cmpge(self.min).all()
            && point.cmple(self.max).all()
            && (self.planes.iter()).all(|plane| plane.normal.dot(point) <= plane.distance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_in_the_liquid_whose_brush_holds_it() {
        // A cube of 16 units around `x`, its top cut off by a slope.
        let pool = |x: f32, contents| {
            let sides = Vec3::AXES.into_iter().flat_map(|n| [n, -n]);
            let mut planes: Vec<_> = sides
                .map(|normal| Plane {
                    normal,
                    distance: 8. + normal.x * x,
                })
                .collect();
            let normal = Vec3::new(1., 0., 1.).normalize();
            planes.push(Plane {
                normal,
                distance: normal.x * x,
            });
            Brush { planes, contents }
        };
        let brushes = [pool(0., 0x20), pool(100., CONTENTS_SLIME), pool(200., 1)];
        let liquids = Liquids::new(&brushes);
        assert_eq!(liquids.at(Vec3::Z * -4.), Some(Liquid::Water));
        assert_eq!(liquids.at(Vec3::new(4., 0., 4.)), None, "over the slope");
        assert_eq!(liquids.at(Vec3::Z * -9.), None, "under the floor");
        let slime = liquids.at(Vec3::new(100., 0., -4.));
        assert_eq!(slime, Some(Liquid::Slime));
        assert_eq!(liquids.at(Vec3::new(200., 0., -4.)), None, "solid");
        assert!(Liquids::new(&brushes[2..]).is_empty());
    }

    fn pool(min: Vec3, max: Vec3) -> Brush {
        let planes = Vec3::AXES.into_iter().enumerate().flat_map(|(axis, unit)| {
            let plane = |normal, distance| Plane { normal, distance };
            [plane(unit, max[axis]), plane(-unit, -min[axis])]
        });
        Brush {
            contents: 0x20,
            planes: planes.collect(),
        }
    }

    /// Two pools, one on top of the other: the surface is at 100.
    fn liquids() -> Liquids {
        let (low, high) = (Vec3::new(-50., -50., 0.), Vec3::new(50., 50., 60.));
        Liquids::new(&[pool(low, high), pool(low.with_z(60.), high.with_z(100.))])
    }

    #[test]
    fn a_line_from_above_meets_the_surface() {
        let hit = liquids().enter(Vec3::Z * 120., Vec3::Z * 20.);
        let (part, liquid) = hit.unwrap();
        assert!(
            (part - 0.2).abs() < 1e-5 && liquid == Liquid::Water,
            "{part}"
        );
        assert_eq!(liquids().enter(Vec3::Z * 120., Vec3::Z * 101.), None);
        let beside = Vec3::X * 60.;
        assert_eq!(liquids().enter(beside + Vec3::Z * 120., beside), None);
    }

    #[test]
    fn depth_counts_through_water_of_several_brushes() {
        let liquids = liquids();
        for (height, depth) in [(110., 0.), (99., 1.), (30., 70.)] {
            let found = liquids.depth(Vec3::Z * height);
            assert!((found - depth).abs() < 0.05, "{height}: {found}");
        }
    }
}
