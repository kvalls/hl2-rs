//! Map faces compared triangle by triangle. The load batches faces by material, lightmap page
//! and 3D-skybox flag, so one that changed is found by its triangles, not by its surface.
use crate::assets::DecalLayer;
use modkit_core::{Surface, SurfaceKey, Vertex};
use std::collections::HashMap;

/// Position, texture and lightmap coordinates, normal and colour, bit for bit.
type Corner = [u32; 11];

fn corner(v: &Vertex) -> Corner {
    let [x, y, z] = v.position.to_array().map(f32::to_bits);
    let [u, v_] = v.uv.to_array().map(f32::to_bits);
    let [s, t] = v.light_uv.to_array().map(f32::to_bits);
    let [a, b, c] = v.normal.to_array().map(f32::to_bits);
    [x, y, z, u, v_, s, t, a, b, c, u32::from_le_bytes(v.color)]
}

/// A triangle whichever corner its face lists first; its winding counts.
fn triangle(surface: &Surface, indices: &[u32; 3]) -> [Corner; 3] {
    let corners = indices.map(|i| corner(&surface.vertices[i as usize]));
    let [a, b, c] = corners;
    corners.min([b, c, a]).min([c, a, b])
}

/// A change to a decal's neighbours can change the draw of an otherwise identical
/// triangle. Compare its shared bounds bit for bit, as for positions above.
#[derive(PartialEq, Eq, Hash)]
struct DrawKey {
    surface: SurfaceKey,
    layer: Option<(usize, [u32; 3], [u32; 3])>,
}

fn draw_key(surface: &Surface, layer: Option<DecalLayer>) -> DrawKey {
    DrawKey {
        surface: surface.key(),
        layer: layer.map(|l| {
            let min = l.bounds.min.to_array().map(f32::to_bits);
            let max = l.bounds.max.to_array().map(f32::to_bits);
            (l.order, min, max)
        }),
    }
}

/// How many times each triangle appears, by the surface and layer it draws under.
#[derive(Default)]
pub(crate) struct Triangles(HashMap<DrawKey, HashMap<[Corner; 3], usize>>);

impl Triangles {
    pub(crate) fn of<'a>(surfaces: impl IntoIterator<Item = &'a Surface>) -> Self {
        Self::of_layers(surfaces.into_iter().map(|surface| (surface, None)))
    }

    pub(super) fn of_layers<'a>(
        surfaces: impl IntoIterator<Item = (&'a Surface, Option<DecalLayer>)>,
    ) -> Self {
        let mut all = Self::default();
        for (surface, layer) in surfaces {
            let own = all.0.entry(draw_key(surface, layer)).or_default();
            for t in surface.indices.as_chunks::<3>().0 {
                *own.entry(triangle(surface, t)).or_default() += 1;
            }
        }
        all
    }

    pub(crate) fn count(&self) -> usize {
        self.0.values().flat_map(HashMap::values).sum()
    }

    /// The materials of the triangles in the set.
    pub(crate) fn materials(&self) -> impl Iterator<Item = &str> {
        let shown = self.0.iter().filter(|(_, own)| !own.is_empty());
        shown.map(|(key, _)| key.surface.0.as_str())
    }

    /// Takes the triangles of `surface` out of the set, one for one. Returns the surface with
    /// the triangles the set did not have, or `None` when it had none of them.
    pub(crate) fn take(&mut self, surface: &Surface) -> Option<Surface> {
        self.take_layer(surface, None)
    }

    pub(crate) fn take_layer(
        &mut self,
        surface: &Surface,
        layer: Option<DecalLayer>,
    ) -> Option<Surface> {
        let own = self
            .0
            .get_mut(&draw_key(surface, layer))
            .filter(|own| !own.is_empty())?;
        let mut taken = 0;
        let mut rest = Vec::new();
        for t in surface.indices.as_chunks::<3>().0 {
            let key = triangle(surface, t);
            match own.get_mut(&key) {
                Some(1) => drop(own.remove(&key)),
                Some(n) => *n -= 1,
                None => {
                    rest.extend(t);
                    continue;
                }
            }
            taken += 1;
        }
        (taken > 0).then(|| compact(surface, &rest))
    }

    /// Takes the triangles of `surface` out of the set, one for one, and returns the surface
    /// with those the set had, or `None` when it had none of them.
    pub(crate) fn take_shared(&mut self, surface: &Surface) -> Option<Surface> {
        let rest = self.take(surface)?;
        let shared = Self::of([&rest]).take(surface);
        Some(shared.unwrap_or_else(|| surface.clone()))
    }
}

/// `surface` with only the triangles `indices` and the vertices they use.
fn compact(surface: &Surface, indices: &[u32]) -> Surface {
    let mut places = HashMap::new();
    let mut vertices = Vec::new();
    let indices = indices.iter().map(|&i| {
        *places.entry(i).or_insert_with(|| {
            vertices.push(surface.vertices[i as usize].clone());
            vertices.len() as u32 - 1
        })
    });
    let indices = indices.collect();
    Surface {
        background: surface.background,
        material: surface.material.clone(),
        vertices,
        indices,
        lightmap: surface.lightmap,
        flex_source: None,
    }
}

/// `more`'s triangles at the end of `surface`.
pub(crate) fn append(surface: &mut Surface, more: &Surface) {
    let base = surface.vertices.len() as u32;
    surface.vertices.extend(more.vertices.iter().cloned());
    surface
        .indices
        .extend(more.indices.iter().map(|i| base + i));
}

#[cfg(test)]
pub(super) mod tests {
    use super::{Triangles, append};
    use glam::{Vec2, Vec3};
    use modkit_core::{Surface, Vertex};

    /// One triangle per x.
    pub(crate) fn faces(material: &str, lightmap: Option<usize>, xs: &[f32]) -> Surface {
        let corners = [Vec3::ZERO, Vec3::X * 8., Vec3::Y * 8.];
        let vertices = xs.iter().flat_map(|&x| corners.map(|c| c + Vec3::X * x));
        let vertices = vertices.map(|position| Vertex {
            position,
            uv: Vec2::ZERO,
            color: [255; 4],
            light_uv: Vec2::ZERO,
            skin: None,
            normal: Vec3::Z,
        });
        Surface {
            background: false,
            material: material.into(),
            vertices: vertices.collect(),
            indices: (0..xs.len() as u32 * 3).collect(),
            lightmap,
            flex_source: None,
        }
    }

    /// What stays is found whatever surface and corner it starts from; what went is left in
    /// the set, and a repeated triangle counts each time.
    #[test]
    fn triangles_match_one_for_one_across_surfaces_and_corners() {
        let mut old = faces("brick", Some(1), &[0., 10., 10., 20.]);
        old.indices[..3].rotate_left(1);
        let other = faces("brick", Some(2), &[0.]);
        let mut left = Triangles::of([&old, &other]);
        let new = faces("brick", Some(1), &[10., 30., 0.]);
        let rest = left.take(&new).unwrap();
        assert_eq!((rest.indices.len(), rest.vertices.len()), (3, 3));
        assert_eq!(rest.vertices[0].position, Vec3::X * 30.);
        assert_eq!(left.count(), 3, "10 again, 20, and the one on page 2");
        assert!(left.take(&faces("tile", Some(1), &[0.])).is_none());
        let mut flipped = faces("brick", Some(2), &[0.]);
        flipped.indices.swap(1, 2);
        assert!(left.take(&flipped).is_none(), "its back is another face");
        let mut whole = rest;
        append(&mut whole, &new);
        assert_eq!(whole.indices.len(), 12);
        assert_eq!(whole.indices[3..6], [3, 4, 5]);
    }
}
