//! Light that can be switched, each style's in a layer of its own beside the plain light: what
//! comes straight from its lamps, as the map's compiler keeps it. No bounced light, no light of
//! models.

use super::doors::{Numbers, Open};
use super::lights::Light;
use super::page::{Normals, Texel};
use super::relight::Changed;
use super::{Gather, level, shine, uncover};
use crate::circuits::FIRST_STYLE;
use crate::geometry::Aabb;
use glam::Vec3;
use modkit_core::{StyleSamples, StyledLightmap};
use std::collections::BTreeSet;

/// A face whose layer is nowhere brighter than this has none.
const SHOWS: f32 = 0.004;

/// The light one style gives a face's texels.
#[derive(Clone)]
pub(super) struct Layer {
    pub(super) style: u16,
    pub(super) light: Vec<Texel>,
}

/// What a layer has: the light of a style (0: of all that burns steadily) that comes with these
/// doors open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Key {
    pub(super) of: u16,
    pub(super) open: Open,
}

/// What a texel gets of each layer that reaches it.
pub(super) type Parts = Vec<(Key, Texel)>;

impl Gather<'_> {
    /// The switched light at a texel's points.
    pub(super) fn switched(&self, points: &[Vec3], normals: &Normals) -> Parts {
        let mut parts = Parts::new();
        for light in &self.switched {
            let (shut, through) = shine(light, &self.scene, points, normals);
            for (open, arrives) in [(Open::NO, shut)].into_iter().chain(through) {
                if arrives[0] == Vec3::ZERO {
                    continue;
                }
                let key = Key {
                    of: light.style,
                    open,
                };
                match parts.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, sum)) => sum.iter_mut().zip(arrives).for_each(|(sum, l)| *sum += l),
                    None => parts.push((key, arrives)),
                }
            }
        }
        parts
            .iter_mut()
            .for_each(|(_, light)| *light = level(*light));
        parts
    }
}

/// The layers of a face of `size` texels: the style parts of each texel, `None` for one inside
/// something solid.
pub(super) fn gathered<'a>(
    texels: impl Iterator<Item = Option<&'a Parts>> + Clone,
    size: (usize, usize),
    numbers: &mut Numbers,
) -> Vec<Layer> {
    let mut layers = Vec::<Layer>::new();
    for (n, parts) in texels.clone().enumerate() {
        for (key, light) in parts.into_iter().flatten() {
            let style = numbers.style(*key);
            let known = layers.iter().position(|l| l.style == style);
            let layer = known.unwrap_or_else(|| {
                let light = vec![Texel::default(); size.0 * size.1];
                layers.push(Layer { style, light });
                layers.len() - 1
            });
            layers[layer].light[n] = *light;
        }
    }
    layers.retain(|layer| {
        let enough = numbers.enough(layer.style).unwrap_or(SHOWS);
        let shows = |t: &Texel| t[0].abs().max_element() > enough;
        layer.light.iter().any(shows)
    });
    layers.sort_by_key(|layer| layer.style);
    if !layers.is_empty() {
        let hidden: Vec<bool> = texels.map(|parts| parts.is_none()).collect();
        for layer in &mut layers {
            uncover(&mut layer.light, size, |n| hidden[n], |n| hidden[n]);
        }
    }
    layers
}

/// The record of a face with `layers`, all it has, at a corner of a page, its border's.
pub(super) fn styled(
    layers: &[Layer],
    (page, corner): (usize, (usize, usize)),
    (width, height): (usize, usize),
) -> StyledLightmap {
    let samples = |k: usize| -> StyleSamples {
        let of = |l: &Layer| (l.style, l.light.iter().map(|t| t[k].to_array()).collect());
        layers.iter().map(of).collect()
    };
    StyledLightmap {
        page,
        x: corner.0 + 1,
        y: corner.1 + 1,
        width,
        height,
        styles: samples(0),
        bump_styles: Some([samples(1), samples(2), samples(3)]),
    }
}

/// The layers a face has already on the part of its page from `from` on, and whether they are
/// partly the map compiler's, whose light no change follows.
pub(super) fn known(
    face: &StyledLightmap,
    from: (usize, usize),
    (width, height): (usize, usize),
) -> (Vec<Layer>, bool) {
    let place = |n: usize| {
        let x = (from.0 + n % width).saturating_sub(face.x);
        let y = (from.1 + n / width).saturating_sub(face.y);
        y.min(face.height - 1) * face.width + x.min(face.width - 1)
    };
    let layer = |(i, (style, plain)): (usize, &(u16, Vec<[f32; 3]>))| {
        let bumps = face.bump_styles.as_ref();
        let texel = |n: usize| -> Texel {
            std::array::from_fn(|k| {
                let bump = k.checked_sub(1).zip(bumps);
                let samples = bump.map_or(plain, |(k, bumps)| &bumps[k][i].1);
                Vec3::from(samples[place(n)])
            })
        };
        Layer {
            style: *style,
            light: (0..width * height).map(texel).collect(),
        }
    };
    let layers = face.styles.iter().enumerate().map(layer).collect();
    let compiled = |(style, _): &(u16, _)| (1..FIRST_STYLE).contains(style);
    (layers, face.styles.iter().any(compiled))
}

/// Whether two sets of layers of a face show the same light.
pub(super) fn alike(a: &[&Layer], b: &[&Layer]) -> bool {
    let close = |(a, b): (&Texel, &Texel)| (a[0] - b[0]).abs().max_element() <= SHOWS;
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.style == b.style && a.light.iter().zip(&b.light).all(close))
}

/// Whether the switched light of a flat face, or of terrain (no `plane`: a point of it and its normal), may be other than
/// before: a new lamp reaches it, or something changed between it and one that was there.
pub(super) fn reach(
    lights: &[Light],
    (bounds, plane): (Aabb, Option<(Vec3, Vec3)>),
    changed: &Changed,
) -> bool {
    lights.iter().any(|light| {
        let near = light.origin.clamp(bounds.min, bounds.max);
        let before = plane.is_none_or(|(p, n)| (light.origin - p).dot(n) > 0.);
        let between = || {
            let (min, max) = (bounds.min.min(light.origin), bounds.max.max(light.origin));
            changed.within(Aabb { min, max })
        };
        before && light.brightest(near) > SHOWS && (light.added || between())
    })
}

/// The layers of a cube of light by style, from those of its sides; what shows on none is left
/// out.
pub(super) fn of_cube(sides: &[Parts; 6], numbers: &mut Numbers) -> Vec<(u16, [Vec3; 6])> {
    let keys: BTreeSet<Key> = sides.iter().flatten().map(|(key, _)| *key).collect();
    let light = |key: Key| {
        sides.each_ref().map(|parts| {
            let own = parts.iter().find(|(k, _)| *k == key);
            own.map_or(Vec3::ZERO, |(_, light)| light[0])
        })
    };
    let all = keys.into_iter().map(|key| (key, light(key)));
    let shows = |(_, cube): &(Key, [Vec3; 6])| cube.iter().any(|l| l.abs().max_element() > SHOWS);
    all.filter(shows)
        .map(|(key, cube)| (numbers.style(key), cube))
        .collect()
}
