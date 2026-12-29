//! Static props without baked vertices sample reflected light at their own origins.
//! Borrow the BSP only while building the meshes. No ray or surface data survives the load.
use super::Bsp;
use crate::{f32le, i16le, i32le, lighting, u16le, vec3};
use glam::Vec3;
use modkit_core::lighting::{EmitType, LightingData, CUBE_AXES};

/// Project the frequency-four subdivision of an icosahedron onto the unit sphere.
/// Its vertices, edges and face interiors contribute 12, 90 and 60 directions.
fn directions() -> Vec<Vec3> {
    let phi = (1. + 5_f32.sqrt()) * 0.5;
    let mut rays = Vec::with_capacity(162);
    for x in [-1., 1.] {
        for z in [-phi, phi] {
            rays.extend([
                Vec3::new(x, 0., z),
                Vec3::new(z, x, 0.),
                Vec3::new(0., z, x),
            ]);
        }
    }
    for i in 0..12 {
        let a = rays[i];
        for j in i + 1..12 {
            let b = rays[j];
            if a.dot(b) <= 0. {
                continue;
            }
            rays.extend([3. * a + b, a + b, a + 3. * b]);
            for k in j + 1..12 {
                let c = rays[k];
                if a.dot(c) > 0. && b.dot(c) > 0. {
                    let sum = a + b + c;
                    rays.extend([sum + a, sum + b, sum + c]);
                }
            }
        }
    }
    for ray in &mut rays {
        *ray = ray.normalize();
    }
    rays
}

pub(crate) struct PropLight<'a> {
    directions: Vec<Vec3>,
    nodes: &'a [[u8; 32]],
    faces: &'a [[u8; 56]],
    info: &'a [[u8; 72]],
    materials: &'a [[u8; 32]],
    samples: &'a [u8],
}

impl<'a> PropLight<'a> {
    pub(crate) fn new(map: &'a Bsp) -> Self {
        let hdr = lighting::choose_hdr(&map.lumps, map.hdr);
        Self {
            directions: directions(),
            nodes: map.lump(5).as_chunks().0,
            faces: map.lump(if hdr { 58 } else { 7 }).as_chunks().0,
            info: map.lump(6).as_chunks().0,
            materials: map.lump(2).as_chunks().0,
            samples: map.lump(if hdr { 53 } else { 8 }),
        }
    }

    pub(crate) fn ambient(&self, data: &LightingData, origin: Vec3) -> Option<[Vec3; 6]> {
        if self.samples.is_empty() || self.nodes.len() != data.nodes.len() {
            return None;
        }
        let sky = data
            .lights
            .iter()
            .find(|l| l.kind == EmitType::SkyAmbient)
            .map_or(Vec3::ZERO, |l| l.intensity);
        let mut hits = 0;
        let cube = gather(&self.directions, |dir| {
            let mut ray = Ray {
                sky: false,
                budget: self.nodes.len(),
                data,
            };
            let end = origin + dir * 57016.32;
            let reflected = self
                .trace(&mut ray, data.root, origin, end, 0)
                .or_else(|| ray.sky.then_some(sky));
            hits += usize::from(reflected.is_some());
            reflected.unwrap_or_default()
        });
        (hits > 0).then_some(cube)
    }

    /// Visit the near child, the node's lightmap rectangles, then the far child.
    /// A sky surface is the fallback if no lit surface was hit along this ray.
    fn trace(&self, ray: &mut Ray<'_>, id: i32, a: Vec3, b: Vec3, depth: usize) -> Option<Vec3> {
        if id < 0 || depth >= 128 || ray.budget == 0 {
            return None;
        }
        ray.budget -= 1;
        let index = id as usize;
        let node = ray.data.nodes.get(index)?;
        let da = node.normal.dot(a) - node.distance;
        let db = node.normal.dot(b) - node.distance;
        let side = usize::from(da < 0.);
        let near = node.children[side];
        if side == usize::from(db < 0.) {
            return self.trace(ray, near, a, b, depth + 1);
        }
        let hit = a.lerp(b, da / (da - db));
        if let Some(light) = self.trace(ray, near, a, hit, depth + 1) {
            return Some(light);
        }
        let record = self.nodes.get(index)?;
        let start = usize::from(u16le(record, 24).ok()?);
        let count = usize::from(u16le(record, 26).ok()?);
        for f in self.faces.get(start..start + count)? {
            if let Some(light) = self.sample(f, hit, &mut ray.sky) {
                return Some(light);
            }
        }
        self.trace(ray, node.children[1 - side], hit, b, depth + 1)
    }

    fn sample(&self, face: &[u8], p: Vec3, sky: &mut bool) -> Option<Vec3> {
        let info = self
            .info
            .get(usize::try_from(i16le(face, 10).ok()?).ok()?)?;
        let flags = i32le(info, 64).ok()?;
        if flags & 6 != 0 {
            *sky = true;
            return None;
        }
        if flags & 0x80 != 0 || i16le(face, 12).ok()? >= 0 {
            return None;
        }
        let base = usize::try_from(i32le(face, 20).ok()?).ok()?;
        let coord = |axis: usize| {
            let offset = 32 + axis * 16;
            let value = vec3(info, offset).ok()?.dot(p) + f32le(info, offset + 12).ok()?
                - i32le(face, 28 + axis * 4).ok()? as f32;
            let size = i32le(face, 36 + axis * 4).ok()?;
            (value >= 0. && value <= size as f32).then_some((value as usize, size as usize + 1))
        };
        let (x, width) = coord(0)?;
        let (y, _) = coord(1)?;
        let offset = base.checked_add((y.checked_mul(width)?.checked_add(x)?).checked_mul(4)?)?;
        let color = lighting::decode(self.samples.get(offset..)?.first_chunk()?);
        let material = self
            .materials
            .get(usize::try_from(i32le(info, 68).ok()?).ok()?)?;
        Some(Vec3::from_array(color) * vec3(material, 0).ok()?)
    }
}

struct Ray<'a> {
    data: &'a LightingData,
    budget: usize,
    sky: bool,
}

fn gather(rays: &[Vec3], mut sample: impl FnMut(Vec3) -> Vec3) -> [Vec3; 6] {
    let mut cube = [Vec3::ZERO; 6];
    let mut weight = [0.; 6];
    for &dir in rays {
        let color = sample(dir);
        for (i, axis) in CUBE_AXES.iter().enumerate() {
            let w = axis.dot(dir).max(0.);
            cube[i] += color * w;
            weight[i] += w;
        }
    }
    std::array::from_fn(|i| cube[i] / weight[i])
}

#[cfg(test)]
mod tests {
    use super::{directions, gather, Vec3};

    #[test]
    fn ambient_directions_cover_both_sides_evenly() {
        let rays = directions();
        assert_eq!(rays.len(), 162);
        for (i, &v) in rays.iter().enumerate() {
            assert!(v.is_normalized());
            assert!(rays[..i].iter().all(|other| other.dot(v) < 0.999));
        }
        let light = Vec3::new(1.5, 0.3, 0.1);
        let even = gather(&rays, |_| light);
        assert!(even.iter().all(|v| v.abs_diff_eq(light, 1e-5)));
        let half = gather(&rays, |v| if v.x > 0. { light } else { Vec3::ZERO });
        assert!(half[0].abs_diff_eq(light, 1e-5));
        assert_eq!(half[1], Vec3::ZERO);
        assert!(half[2].abs_diff_eq(half[3], 1e-5));
    }
}
