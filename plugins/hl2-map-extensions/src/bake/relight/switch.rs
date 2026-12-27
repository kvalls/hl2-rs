//! The switched light of the map's faces and of those of earlier files: what lamps of circuits
//! give is gathered anew where it changed; what comes through doors stays, less what came before
//! and more what comes now, like the plain light.

use super::super::doors::{Numbers, Open, Solved};
use super::super::layers::{self, Key, Layer, Parts};
use super::super::page::{Normals, Texel};
use super::super::{Counts, Gather, in_parallel};
use super::{FAR, Face, Patch, REACH, Relight};
use crate::circuits::FIRST_STYLE;
use crate::geometry::Aabb;
use glam::Vec3;
use std::collections::BTreeMap;

/// A face to look at again: for the light of its lamps, and for that through doors.
#[derive(Clone, Copy)]
struct Again {
    face: usize,
    lamps: bool,
    doors: bool,
}

/// What a texel has now: of circuits' lamps, and the steady light through doors more than before.
struct Found {
    lamps: Parts,
    doors: Parts,
}

impl Relight<'_> {
    /// Has the patches carry the switched light of their faces, and adds those of faces where it
    /// is not what it was.
    pub(super) fn switch(
        &self,
        faces: &[Face],
        patches: &mut BTreeMap<usize, Patch>,
        numbers: &mut Numbers,
    ) {
        let steady = numbers.steady();
        let near = self.changed_doors();
        let again = faces.iter().enumerate().map(|(n, face)| Again {
            face: n,
            lamps: self.lamps_reach(face),
            doors: near.iter().any(|leaf| meets(leaf, &face.bounds))
                || !near.is_empty() && face.layers.iter().any(|l| steady.contains_key(&l.style)),
        });
        let again: Vec<Again> = again.filter(|a| a.lamps || a.doors).collect();
        let texels: Vec<(Again, u32)> = (again.iter())
            .flat_map(|&a| faces[a.face].numbers().map(move |n| (a, n)))
            .collect();
        let was = self.solved.without_new();
        let found = in_parallel(&texels, |&(again, n)| {
            let face = &faces[again.face];
            let had = face.layers.iter().any(|l| steady.contains_key(&l.style));
            let light = patches.get(&again.face).map(|p| p.light[n as usize]);
            self.found((again, face, n as usize), (had, light), &was)
        });
        let mut rest = &found[..];
        for again in again {
            let face = &faces[again.face];
            let (own, others) = rest.split_at(face.numbers().len());
            rest = others;
            let layers = relit((face, again), own, (&steady, numbers));
            let had = face.layers.iter().filter(|l| l.style >= FIRST_STYLE);
            let had: Vec<&Layer> = had.collect();
            if layers::alike(&had, &layers.iter().collect::<Vec<_>>()) {
                continue;
            }
            let light = || face.numbers().map(|n| face.light(self.world, n as usize));
            let patch = patches.entry(again.face);
            let patch = patch.or_insert_with(|| Patch::of(face, light().collect()));
            patch.switch(face, Some(layers));
        }
        for (n, patch) in patches {
            if patch.layers.is_empty() {
                patch.switch(&faces[*n], None);
            }
        }
    }

    /// The leaves of doors with a change near them, as far as light off faces is followed.
    fn changed_doors(&self) -> Vec<Aabb> {
        let leaves = self.gather.scene.leaves();
        leaves
            .filter(|leaf| self.places.iter().any(|place| meets(place, leaf)))
            .collect()
    }

    fn lamps_reach(&self, face: &Face) -> bool {
        let flat = face.ground.is_empty();
        let plane = flat.then_some((face.corners[0][0], face.normals[0]));
        let lamps = &self.gather.switched;
        layers::reach(lamps, (face.bounds, plane), &self.changed)
    }

    /// The switched light of a texel, if it is not inside something solid. `had`: its face has
    /// light through doors; `light` is its plain light if that changed.
    fn found(
        &self,
        (again, face, n): (Again, &Face, usize),
        (had, light): (bool, Option<Texel>),
        was: &Solved,
    ) -> Option<Found> {
        let points = self.gather.open(|by| face.point(n, by));
        let normals = &face.middle(n).1;
        if points.is_empty() {
            return None;
        }
        let lamps = match again.lamps {
            true => self.gather.switched(&points, normals),
            false => Parts::new(),
        };
        let mut doors = Parts::new();
        if again.doors {
            let old = face.light(self.world, n);
            let now = (self.gather, self.solved, light.unwrap_or(old));
            doors = self.through((&points, normals), had, now);
            let before = self.through((&points, normals), had, (&self.before, was, old));
            for (key, light) in before {
                let less = light.map(|l| -l);
                match doors.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, sum)) => sum.iter_mut().zip(less).for_each(|(sum, l)| *sum += l),
                    None => doors.push((key, less)),
                }
            }
        }
        Some(Found { lamps, doors })
    }

    /// The light through doors along the rays that meet a change. Of a face that `had` none,
    /// only those through a leaf: what its neighbours hand on of theirs is too little to see.
    fn through(
        &self,
        (points, normals): (&[Vec3], &Normals),
        had: bool,
        (gather, solved, shut): (&Gather, &Solved, Texel),
    ) -> Parts {
        if !had && gather.scene.leaves().next().is_none() {
            return Parts::new();
        }
        let leaf = |ray, limit| gather.scene.meets_leaf(ray, limit);
        let changed = |ray, limit: f32| self.changed.meets(ray, limit.min(FAR));
        let counts = Counts {
            lamp: &|light, ray, limit| leaf(ray, limit) && (light.added || changed(ray, limit)),
            look: &|ray| (had || leaf(ray, f32::INFINITY)) && changed(ray, REACH),
        };
        let lit = gather.gather_by(points, normals, &counts);
        gather.through(&lit, normals, solved, &shut)
    }
}

/// Whether two places are near enough for light off faces to be followed from one to the other.
fn meets(a: &Aabb, b: &Aabb) -> bool {
    let near = a.expanded(REACH);
    b.min.cmple(near.max).all() && b.max.cmpge(near.min).all()
}

/// All layers of the extensions' styles a face has now.
fn relit(
    (face, again): (&Face, Again),
    found: &[Option<Found>],
    (steady, numbers): (&BTreeMap<u16, Open>, &mut Numbers),
) -> Vec<Layer> {
    let own = face.layers.iter().filter(|l| l.style >= FIRST_STYLE);
    let (doors, lamps): (Vec<&Layer>, Vec<_>) = own.partition(|l| steady.contains_key(&l.style));
    let mut layers: Vec<Layer> = match again.lamps {
        true => {
            let found = found.iter().map(|f| f.as_ref().map(|f| &f.lamps));
            layers::gathered(found, face.texels, numbers)
        }
        false => lamps.into_iter().cloned().collect(),
    };
    if found.iter().flatten().all(|f| f.doors.is_empty()) {
        layers.extend(doors.into_iter().cloned());
    } else {
        let sum = |(n, found): (usize, &Option<Found>)| {
            let had = doors.iter().map(|l| {
                let (of, open) = (0, steady[&l.style]);
                (Key { of, open }, l.light[n])
            });
            let mut sum: Parts = had.collect();
            for (key, more) in &found.as_ref()?.doors {
                match sum.iter_mut().find(|(k, _)| k == key) {
                    Some((_, sum)) => sum.iter_mut().zip(more).for_each(|(sum, l)| *sum += *l),
                    None => sum.push((*key, *more)),
                }
            }
            Some(sum)
        };
        let sums: Vec<Option<Parts>> = found.iter().enumerate().map(sum).collect();
        layers.extend(layers::gathered(
            sums.iter().map(Option::as_ref),
            face.texels,
            numbers,
        ));
    }
    layers.sort_by_key(|l| l.style);
    layers
}
