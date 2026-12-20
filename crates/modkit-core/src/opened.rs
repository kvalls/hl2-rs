use glam::Vec3;
use serde::{Deserialize, Serialize};

/// A box (Source units) a world extension opened where the map's visibility data says solid.
/// Draws touching it are never culled by that data, and an eye inside it reads the map's leaf
/// data (such as which skies show) at `anchor`, a point in the open space it looks onto. The
/// sky shows through it: it is drawn for every eye the data lets see the box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpenedRegion {
    pub min: Vec3,
    pub max: Vec3,
    pub anchor: Vec3,
}
impl OpenedRegion {
    pub fn contains(&self, point: Vec3) -> bool {
        point.cmpge(self.min).all() && point.cmple(self.max).all()
    }
    pub fn overlaps(&self, min: Vec3, max: Vec3) -> bool {
        min.cmple(self.max).all() && max.cmpge(self.min).all()
    }
    /// Where to read leaf data for `eye`: the anchor of the first region holding it.
    pub fn leaf_point(regions: &[Self], eye: Vec3) -> Vec3 {
        regions
            .iter()
            .find(|r| r.contains(eye))
            .map_or(eye, |r| r.anchor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_eye_in_a_region_reads_its_anchor() {
        let region = OpenedRegion {
            min: Vec3::ZERO,
            max: Vec3::splat(8.),
            anchor: Vec3::splat(20.),
        };
        assert!(region.contains(Vec3::splat(8.)) && !region.contains(Vec3::splat(9.)));
        assert!(region.overlaps(Vec3::splat(8.), Vec3::splat(9.)));
        assert!(!region.overlaps(Vec3::splat(9.), Vec3::splat(10.)));
        let at = |eye| OpenedRegion::leaf_point(&[region], eye);
        assert_eq!(at(Vec3::splat(4.)), region.anchor);
        assert_eq!(at(Vec3::splat(9.)), Vec3::splat(9.));
    }
}
