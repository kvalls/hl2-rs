//! What made the brushes a generator added to a world, for tools: a path naming the part it
//! built (a map extension's `station_west/ground/hall/wall_min_y`) and the frame that part's
//! own numbers are measured in, so a point on it reads back in those numbers.

use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// A run of `World::brushes` one part of a generator made. Brush indices never move (a deleted
/// brush is emptied in place), so the range stays valid for the world's life.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    pub path: String,
    pub brushes: Range<usize>,
    pub frame: Option<Frame>,
}

/// Where a part measures from: `origin`, and the unit axes its two numbers run along.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub origin: Vec3,
    pub axes: [Vec3; 2],
}

impl Frame {
    /// A point in the frame's two numbers.
    pub fn local(&self, point: Vec3) -> [f32; 2] {
        let d = point - self.origin;
        self.axes.map(|axis| d.dot(axis))
    }
}

impl Provenance {
    /// The part that made brush `index`: the last one listed holding it.
    pub fn of(list: &[Self], index: usize) -> Option<&Self> {
        list.iter().rev().find(|p| p.brushes.contains(&index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_brush_finds_its_part_and_a_point_reads_in_its_frame() {
        let wall = Provenance {
            path: "b/g/hall/wall_min_y".into(),
            brushes: 10..12,
            frame: Some(Frame {
                origin: Vec3::new(-100., -50., 0.),
                axes: [Vec3::X, Vec3::Z],
            }),
        };
        let list = [wall.clone()];
        assert_eq!(Provenance::of(&list, 11), Some(&wall));
        assert_eq!(Provenance::of(&list, 12), None);
        let frame = wall.frame.unwrap();
        assert_eq!(frame.local(Vec3::new(110., -58., 64.)), [210., 64.]);
    }
}
