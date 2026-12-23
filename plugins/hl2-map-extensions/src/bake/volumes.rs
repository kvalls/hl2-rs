//! Light samples for the spaces a file adds, which the map has none for: what moving things take
//! their light from there, with the layers of lamps and doors as the walls have them.

use super::doors::{Numbers, Solved};
use super::{Gather, layers};
use glam::Vec3;
use modkit_core::world_extension::{AmbientVolume, ModelAmbient};

/// How far apart samples are across a volume.
const APART: f32 = 64.;
/// Their heights over its floor: a crouched and a standing body's middle.
const HEIGHTS: [f32; 2] = [40., 88.];

impl Gather<'_> {
    /// The samples of each volume, from the light the faces have.
    pub(super) fn volumes(
        &self,
        volumes: &[AmbientVolume],
        from: (&[Vec3], &Solved),
        numbers: &mut Numbers,
    ) -> Vec<Vec<(Vec3, ModelAmbient)>> {
        let samples = volumes.iter().map(|volume| {
            let lit = places(volume).into_iter().filter_map(|place| {
                let (cube, layers) = self.ambient(place, from)?;
                Some((place, cube, layers))
            });
            let lit: Vec<_> = lit.collect();
            let ambient = lit.into_iter().map(|(place, cube, layers)| {
                let light = ModelAmbient {
                    cube,
                    styles: layers::of_cube(&layers, numbers),
                    ..Default::default()
                };
                (place, light)
            });
            ambient.collect()
        });
        samples.collect()
    }
}

/// A grid across the volume, each point in the middle of its cell.
fn places(volume: &AmbientVolume) -> Vec<Vec3> {
    let size = volume.max - volume.min;
    let cells = |length: f32| (length / APART).ceil().max(1.) as usize;
    let (across, along) = (cells(size.x), cells(size.y));
    let heights = HEIGHTS.map(|h| volume.min.z + h.min(size.z / 2.));
    let at =
        |i: usize, of: usize, from: f32, length: f32| from + length * (i as f32 + 0.5) / of as f32;
    let mut all = Vec::new();
    for z in heights {
        for j in 0..along {
            for i in 0..across {
                let x = at(i, across, volume.min.x, size.x);
                all.push(Vec3::new(x, at(j, along, volume.min.y, size.y), z));
            }
        }
    }
    all.dedup();
    all
}
