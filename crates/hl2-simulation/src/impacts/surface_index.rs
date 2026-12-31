//! Where on a surface list an impact lands: its receiver, its decal and the baked light under it.
//! The static world's surfaces (map faces and static props, batched by material across the map)
//! hold every triangle of the map, so for them a tree of triangle boxes picks the few a mark can
//! reach; the triangles are still tested exactly and in the same order, so the results do not
//! change.
use glam::Vec3 as GVec3;
use modkit_core::{decals, Surface, World};
use rapier3d::parry::{
    bounding_volume::{Aabb, BoundingVolume},
    math::Vector,
    partitioning::{Bvh, BvhBuildStrategy},
};

/// A lightmap sample may fall outside its triangle: barycentric weights down to -0.01 reach up
/// to 2% of the triangle's extent past its box (plus rounding).
const SAMPLE_SLACK: f32 = 0.02;
const SAMPLE_MARGIN: f32 = 0.05;
/// How far off a lightmapped face a sample point may lie.
const SAMPLE_DEPTH: f32 = 1.;

/// The triangles of a surface list by box: one leaf per triangle of a drawn surface.
pub(crate) struct SurfaceIndex {
    tree: Bvh,
    build_time: std::time::Duration,
    /// Whether the leaves are the miniature sky's surfaces, not the world's.
    background: bool,
    /// (surface, triangle) of each leaf; stale for the leaves in `free`.
    triangles: Vec<(u32, u32)>,
    /// Leaves a live edit took out of the tree, for the next ones it adds.
    free: Vec<u32>,
    /// Drawn triangle counts in the immutable map geometry, in surface order.
    surface_triangles: Vec<usize>,
}

fn drawn_triangles(surface: &Surface) -> usize {
    if surface.background {
        0
    } else {
        surface.indices.len() / 3
    }
}

fn aabb((min, max): (GVec3, GVec3)) -> Aabb {
    Aabb::new(
        Vector::new(min.x, min.y, min.z),
        Vector::new(max.x, max.y, max.z),
    )
}

/// The box of every point that can sample triangle `t` of `surface`.
fn triangle_box(surface: &Surface, t: u32) -> Aabb {
    let corners = [0, 1, 2].map(|k| {
        let index = surface.indices[3 * t as usize + k];
        surface.vertices[index as usize].position
    });
    let min = corners[0].min(corners[1]).min(corners[2]);
    let max = corners[0].max(corners[1]).max(corners[2]);
    let slack = (max - min) * SAMPLE_SLACK + GVec3::splat(SAMPLE_MARGIN);
    aabb((min - slack, max + slack))
}

impl SurfaceIndex {
    pub fn new(surfaces: &[Surface]) -> Self {
        Self::layer(surfaces, false)
    }
    /// The world's triangles, and the miniature sky's where a sun can shine through them.
    pub(super) fn of_world(world: &World) -> (Option<Self>, Option<Self>) {
        let sky = world.background_camera.is_some()
            && world.entities.iter().any(|e| e.class() == "env_sun");
        (
            Some(Self::new(&world.surfaces)),
            sky.then(|| Self::layer(&world.surfaces, true)),
        )
    }
    pub(super) fn layer(surfaces: &[Surface], background: bool) -> Self {
        let started = std::time::Instant::now();
        let triangles: Vec<(u32, u32)> = decals::all_triangles(surfaces)
            .filter(|&(s, _)| surfaces[s].background == background)
            .map(|(s, t)| (s as u32, t as u32))
            .collect();
        let tree = Bvh::from_iter(
            BvhBuildStrategy::default(),
            (triangles.iter().enumerate())
                .map(|(leaf, &(s, t))| (leaf, triangle_box(&surfaces[s as usize], t))),
        );
        Self {
            tree,
            background,
            triangles,
            free: Vec::new(),
            surface_triangles: surfaces.iter().map(drawn_triangles).collect(),
            build_time: started.elapsed(),
        }
    }
    /// Takes the triangles of the surfaces `changed` lists (edited, or appended to the list)
    /// anew; the rest of the tree stays, as building it again takes a frame or two.
    fn update(&mut self, surfaces: &[Surface], changed: &[usize]) {
        let changed: std::collections::BTreeSet<usize> = changed.iter().copied().collect();
        let mut taken = vec![false; self.triangles.len()];
        for &leaf in &self.free {
            taken[leaf as usize] = true;
        }
        for (leaf, &(s, _)) in self.triangles.iter().enumerate() {
            if !taken[leaf] && changed.contains(&(s as usize)) {
                self.tree.remove(leaf as u32);
                self.free.push(leaf as u32);
            }
        }
        self.surface_triangles.resize(surfaces.len(), 0);
        for &s in &changed {
            let Some(surface) = surfaces.get(s) else {
                continue;
            };
            self.surface_triangles[s] = drawn_triangles(surface);
            if surface.background != self.background {
                continue;
            }
            for t in 0..(surface.indices.len() / 3) as u32 {
                let leaf = self.free.pop().unwrap_or(self.triangles.len() as u32);
                if leaf as usize == self.triangles.len() {
                    self.triangles.push((s as u32, t));
                } else {
                    self.triangles[leaf as usize] = (s as u32, t);
                }
                self.tree.insert(triangle_box(surface, t), leaf);
            }
        }
    }
    /// Clones of this map share its static geometry. A changed batch layout needs a full scan.
    pub fn covers(&self, surfaces: &[Surface]) -> bool {
        self.surface_triangles.len() == surfaces.len()
            && self
                .surface_triangles
                .iter()
                .copied()
                .eq(surfaces.iter().map(drawn_triangles))
    }
    /// The drawn triangles whose boxes meet `bounds`, as (surface, triangle) in order.
    pub fn near(&self, bounds: (GVec3, GVec3)) -> Vec<(usize, usize)> {
        let bounds = aabb(bounds);
        let leaves = self.tree.intersect_aabb(&bounds);
        let mut near: Vec<(usize, usize)> = leaves
            .map(|leaf| self.triangles[leaf as usize])
            .map(|(s, t)| (s as usize, t as usize))
            .collect();
        near.sort_unstable();
        near
    }
}

impl super::Impacts {
    /// Notes the `$surfaceprop` of a material loaded after the map, for the marks and sounds
    /// of hits on faces that show it.
    pub fn material_loaded(&mut self, material: String, surfaceprop: Option<String>) {
        let prop = surfaceprop.unwrap_or_else(|| "default".into());
        self.surfaceprops.entry(material).or_insert(prop);
    }

    /// Updates the static surface indexes after an editor changed the `changed` surfaces of
    /// the live map, so marks land only where faces still are.
    pub fn surfaces_changed(&mut self, world: &World, changed: &[usize]) {
        let indexes = [&mut self.world_index, &mut self.sky_index];
        for index in indexes.into_iter().flatten() {
            index.update(&world.surfaces, changed);
        }
    }
}

#[derive(serde::Serialize)]
struct IndexReport {
    triangles: usize,
    payload_bytes: usize,
    build_ms: f64,
}

impl super::Impacts {
    /// Intersect actual map triangles, including batched static props regardless
    /// of solidity. The caller decides which UVs and faces write depth.
    pub fn static_depth_blocked(
        &self,
        surfaces: &[Surface],
        background: bool,
        origin: GVec3,
        direction: GVec3,
        distance: f32,
        opaque: impl Fn(usize, glam::Vec2, bool) -> bool,
    ) -> bool {
        let Some(index) = (if background {
            &self.sky_index
        } else {
            &self.world_index
        }) else {
            return false;
        };
        let ray = rapier3d::parry::query::Ray::new(
            Vector::from_array(origin.to_array()),
            Vector::from_array(direction.to_array()),
        );
        index
            .tree
            .cast_ray(&ray, distance, |leaf, max| {
                let (s, t) = index.triangles[leaf as usize];
                let surface = surfaces.get(s as usize)?;
                let indices = surface.indices.as_chunks::<3>().0.get(t as usize)?;
                let corners = indices.map(|i| &surface.vertices[i as usize]);
                let (hit, w, front) = modkit_core::studio_decals::ray_triangle(
                    corners.map(|v| v.position),
                    origin,
                    direction,
                    max,
                )?;
                let uv = corners[0].uv * w.x + corners[1].uv * w.y + corners[2].uv * w.z;
                (hit > 0.01 && opaque(s as usize, uv, front)).then_some(hit)
            })
            .is_some()
    }

    /// Map-load diagnostic. Payload counts used triangle records and BVH heap storage.
    pub fn decal_index_report(&self) -> Option<impl serde::Serialize> {
        let index = self.world_index.as_ref()?;
        let bytes = std::mem::size_of_val(index.triangles.as_slice())
            + std::mem::size_of_val(index.surface_triangles.as_slice())
            + index.tree.heap_memory_size();
        Some(IndexReport {
            triangles: index.triangles.len(),
            payload_bytes: bytes,
            build_ms: index.build_time.as_secs_f64() * 1000.,
        })
    }
}

/// The triangles of surface `s` in a sorted (surface, triangle) list.
fn of_surface(near: &[(usize, usize)], s: usize) -> impl Iterator<Item = usize> + '_ {
    let start = near.partition_point(|&(n, _)| n < s);
    let end = near.partition_point(|&(n, _)| n <= s);
    near[start..end].iter().map(|&(_, t)| t)
}

/// The drawn triangles whose boxes meet `bounds`, in order: from the index where there is one,
/// else by one look at every box (a model has a few thousand).
fn near_triangles(
    surfaces: &[Surface],
    index: Option<&SurfaceIndex>,
    bounds: (GVec3, GVec3),
) -> Vec<(usize, usize)> {
    if let Some(index) = index {
        return index.near(bounds);
    }
    let bounds = aabb(bounds);
    decals::all_triangles(surfaces)
        .filter(|&(s, _)| !surfaces[s].background)
        .filter(|&(s, t)| triangle_box(&surfaces[s], t as u32).intersects(&bounds))
        .collect()
}

/// Whether a small mark at `center` reaches one of the triangles of surface `s` in `near`.
fn touches(
    surfaces: &[Surface],
    s: usize,
    near: &[(usize, usize)],
    center: GVec3,
    normal: GVec3,
) -> bool {
    decals::touches_triangles(&surfaces[s], of_surface(near, s), center, normal, 0.15)
}

/// The first surface a small mark at the hit reaches; else, within `gap` along the normal, the
/// surface nearest the hit (a static prop's drawn mesh off its collision hull).
pub(super) fn receiver<'s>(
    surfaces: &'s [Surface],
    index: Option<&SurfaceIndex>,
    center: GVec3,
    normal: GVec3,
    gap: f32,
) -> Option<(&'s Surface, GVec3)> {
    // Every triangle a mark within `gap` of the hit can reach.
    let (min, max) = decals::reach(center, normal, 0.15);
    let offset = normal.abs() * gap;
    let near = near_triangles(surfaces, index, (min - offset, max + offset));
    if let Some(s) = (0..surfaces.len()).find(|&s| touches(surfaces, s, &near, center, normal)) {
        return Some((&surfaces[s], center));
    }
    if gap <= 0. {
        return None;
    }
    let mut nearest = None;
    let mut distance = gap;
    for (s, surface) in surfaces.iter().enumerate().filter(|(_, s)| !s.background) {
        // A surface with no triangle near the hit takes no mark, whatever its planes.
        if of_surface(&near, s).next().is_none() {
            continue;
        }
        for triangle in surface.indices.as_chunks::<3>().0 {
            let p = triangle.map(|i| surface.vertices[i as usize].position);
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
            let facing = normal.dot(n);
            if facing.abs() < 0.85 {
                continue;
            }
            let offset = (p[0] - center).dot(n) / facing;
            if offset.abs() >= distance {
                continue;
            }
            let projected = center + normal * offset;
            if touches(surfaces, s, &near, projected, normal) {
                nearest = Some((surface, projected));
                distance = offset.abs();
            }
        }
    }
    nearest
}

/// The triangles with a part within `reach` of `center`, along each axis.
pub(super) fn around(
    surfaces: &[Surface],
    index: Option<&SurfaceIndex>,
    center: GVec3,
    reach: f32,
) -> Vec<(usize, usize)> {
    near_triangles(surfaces, index, (center - reach, center + reach))
}

/// Baked light (linear) at `point` on the lightmapped face of `surfaces` it lies on.
pub(super) fn lightmap_light(
    world: &World,
    surfaces: &[Surface],
    index: Option<&SurfaceIndex>,
    point: GVec3,
    normal: GVec3,
) -> Option<GVec3> {
    let normal = normal.normalize_or_zero();
    let near = |index: &SurfaceIndex| {
        let reach = GVec3::splat(SAMPLE_DEPTH + SAMPLE_MARGIN);
        index.near((point - reach, point + reach))
    };
    match index {
        Some(index) => sample(world, surfaces, near(index), point, normal),
        None => sample(
            world,
            surfaces,
            decals::all_triangles(surfaces),
            point,
            normal,
        ),
    }
}

fn sample(
    world: &World,
    surfaces: &[Surface],
    triangles: impl IntoIterator<Item = (usize, usize)>,
    point: GVec3,
    normal: GVec3,
) -> Option<GVec3> {
    for (s, t) in triangles {
        let surface = &surfaces[s];
        let Some(lightmap) = surface.lightmap.and_then(|i| world.lightmaps.get(i)) else {
            continue;
        };
        if surface.background {
            continue;
        }
        let v = [0, 1, 2].map(|k| &surface.vertices[surface.indices[3 * t + k] as usize]);
        let (a, b, c) = (v[0].position, v[1].position, v[2].position);
        let n = (b - a).cross(c - a);
        if n.length_squared() < 1e-8
            || n.normalize().dot(normal).abs() < 0.85
            || (point - a).dot(n.normalize()).abs() > SAMPLE_DEPTH
        {
            continue;
        }
        // Barycentric coordinates of the point projected onto the triangle.
        let (e0, e1, e2) = (b - a, c - a, point - a);
        let (d00, d01, d11) = (e0.dot(e0), e0.dot(e1), e1.dot(e1));
        let (d20, d21) = (e2.dot(e0), e2.dot(e1));
        let denom = d00 * d11 - d01 * d01;
        if denom.abs() < 1e-8 {
            continue;
        }
        let w1 = (d11 * d20 - d01 * d21) / denom;
        let w2 = (d00 * d21 - d01 * d20) / denom;
        let w0 = 1. - w1 - w2;
        if w0 < -0.01 || w1 < -0.01 || w2 < -0.01 {
            continue;
        }
        let uv = v[0].light_uv * w0 + v[1].light_uv * w1 + v[2].light_uv * w2;
        let x = ((uv.x * f32::from(lightmap.width)) as usize).min(usize::from(lightmap.width) - 1);
        let y =
            ((uv.y * f32::from(lightmap.height)) as usize).min(usize::from(lightmap.height) - 1);
        let texel = (y * usize::from(lightmap.width) + x) * 4;
        let rgb = lightmap.rgba.get(texel..texel + 3)?;
        return Some(GVec3::new(half(rgb[0]), half(rgb[1]), half(rgb[2])));
    }
    None
}

/// IEEE half-float bits to f32.
fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1. } else { 1. };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f32::from(bits & 0x3ff);
    sign * match exponent {
        0 => mantissa * 2f32.powi(-24),
        31 => f32::INFINITY,
        e => (1. + mantissa / 1024.) * 2f32.powi(e - 15),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::static_prop_decals::on_model;
    use glam::Vec2;
    use modkit_core::studio_decals;
    use modkit_core::{Lightmap, Vertex};

    fn quad(surface: &mut Surface, corners: [GVec3; 4]) {
        let base = surface.vertices.len() as u32;
        for (k, position) in corners.into_iter().enumerate() {
            let light_uv = Vec2::new((k % 2) as f32, (k / 2) as f32) * 0.5 + 0.25;
            let (uv, color, skin, normal) = (Vec2::ZERO, [255; 4], None, GVec3::ZERO);
            (surface.vertices).push(Vertex {
                position,
                uv,
                color,
                light_uv,
                skin,
                normal,
            });
        }
        (surface.indices).extend([base, base + 1, base + 2, base + 2, base + 1, base + 3]);
    }

    #[test]
    fn ray_skips_holes_and_separates_miniature_geometry() {
        let mut surfaces = surfaces();
        for (i, s) in surfaces.iter_mut().enumerate() {
            s.indices.clear();
            s.vertices.clear();
            let p = GVec3::Z * i as f32;
            quad(s, [p, p + GVec3::X, p + GVec3::Y, p + GVec3::X + GVec3::Y]);
            for v in &mut s.vertices {
                v.uv = v.position.truncate();
            }
        }
        let impacts = super::super::Impacts {
            world_index: Some(SurfaceIndex::new(&surfaces)),
            sky_index: Some(SurfaceIndex::layer(&surfaces, true)),
            ..Default::default()
        };
        let hit = |sky, max, layer| {
            impacts.static_depth_blocked(
                &surfaces,
                sky,
                GVec3::new(0.25, 0.5, 4.),
                -GVec3::Z,
                max,
                |i, uv, front| {
                    assert!(front);
                    assert!(uv.distance(Vec2::new(0.25, 0.5)) < 1e-5);
                    i == layer
                },
            )
        };
        assert!(!hit(false, 2.5, 1));
        assert!(hit(false, 3.5, 1));
        assert!(!hit(false, 5., 3));
        assert!(hit(true, 1.5, 3));
        assert!(!hit(true, 5., 1));
    }

    /// Synthetic batches spanning the map like material batches: floor tiles of three materials,
    /// a wall in pieces, a huge plane 0.4 above the floor, a background quad and a sliver.
    fn surfaces() -> Vec<Surface> {
        let mut surfaces: Vec<Surface> = (0..4)
            .map(|m| Surface {
                background: m == 3,
                material: format!("m{m}"),
                vertices: Vec::new(),
                indices: Vec::new(),
                lightmap: Some(0),
                flex_source: None,
            })
            .collect();
        let p = GVec3::new;
        for i in 0..8 {
            for j in 0..8 {
                let (x, y) = (-64. + 16. * i as f32, -64. + 16. * j as f32);
                let corners = [
                    p(x, y, 0.),
                    p(x + 16., y, 0.),
                    p(x, y + 16., 0.),
                    p(x + 16., y + 16., 0.),
                ];
                quad(&mut surfaces[(i + j) % 3], corners);
            }
        }
        for k in 0..4 {
            let y = -64. + 32. * k as f32;
            quad(
                &mut surfaces[1],
                [
                    p(10., y, 0.),
                    p(10., y + 32., 0.),
                    p(10., y, 64.),
                    p(10., y + 32., 64.),
                ],
            );
        }
        let far = 1000.;
        quad(
            &mut surfaces[2],
            [
                p(-far, -far, 0.4),
                p(far, -far, 0.4),
                p(-far, far, 0.4),
                p(far, far, 0.4),
            ],
        );
        quad(
            &mut surfaces[3],
            [
                p(-8., -8., 0.1),
                p(8., -8., 0.1),
                p(-8., 8., 0.1),
                p(8., 8., 0.1),
            ],
        );
        quad(
            &mut surfaces[0],
            [
                p(0., 0., 0.2),
                p(1., 0., 0.2),
                p(2., 0., 0.2),
                p(3., 0., 0.2),
            ],
        );
        surfaces
    }

    /// `receiver` by testing every triangle for every plane.
    fn scanned_receiver(
        surfaces: &[Surface],
        center: GVec3,
        normal: GVec3,
        gap: f32,
    ) -> Option<(&Surface, GVec3)> {
        let touches = |surface: &Surface, at| {
            let all = 0..surface.indices.len() / 3;
            decals::touches_triangles(surface, all, at, normal, 0.15)
        };
        if let Some(surface) = surfaces.iter().find(|s| touches(s, center)) {
            return Some((surface, center));
        }
        let (mut nearest, mut distance) = (None, gap);
        for surface in surfaces.iter().filter(|s| !s.background) {
            for triangle in surface.indices.as_chunks::<3>().0 {
                let p = triangle.map(|i| surface.vertices[i as usize].position);
                let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                let facing = normal.dot(n);
                let offset = (p[0] - center).dot(n) / facing;
                let projected = center + normal * offset;
                if facing.abs() >= 0.85 && offset.abs() < distance && touches(surface, projected) {
                    nearest = Some((surface, projected));
                    distance = offset.abs();
                }
            }
        }
        nearest
    }

    /// A model's mesh, which has no index: a ball of 2,304 triangles hit off its collision hull.
    #[test]
    fn a_curved_mesh_receives_what_scanning_every_triangle_finds() {
        let mut ball = Surface {
            background: false,
            material: "ball".into(),
            vertices: Vec::new(),
            indices: Vec::new(),
            lightmap: None,
            flex_source: None,
        };
        let at = |ring: usize, step: usize| {
            let (up, around) = (ring as f32 * 0.131, step as f32 * 0.1309);
            GVec3::new(around.cos() * up.sin(), around.sin() * up.sin(), up.cos()) * 12.
        };
        for (ring, step) in (0..24).flat_map(|r| (0..48).map(move |s| (r, s))) {
            let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(r, s)| at(ring + r, step + s));
            quad(&mut ball, corners);
        }
        let surfaces = [ball];
        let mut received = 0;
        for i in 0..400 {
            let turn = i as f32;
            let normal = GVec3::new((turn * 2.4).cos(), (turn * 2.4).sin(), (turn * 0.7).cos());
            let normal = normal.normalize();
            let center = normal * (11. + (turn * 0.37).sin() * 2.);
            let of = |found: Option<(&Surface, GVec3)>| found.map(|(_, at)| at);
            let found = of(receiver(&surfaces, None, center, normal, 1.5));
            let wanted = of(scanned_receiver(&surfaces, center, normal, 1.5));
            assert_eq!(found, wanted, "{i}");
            received += usize::from(found.is_some());
        }
        assert!((100..400).contains(&received), "{received}");
    }

    #[test]
    fn the_index_finds_what_scanning_every_triangle_finds() {
        let surfaces = surfaces();
        let index = SurfaceIndex::new(&surfaces);
        assert!(index.covers(&surfaces));
        // The same triangles as models' meshes, which have no baked light.
        let mut models = surfaces.clone();
        models.iter_mut().for_each(|s| s.lightmap = None);
        let rgba = (0..16).map(|i| 0x3c00 + i * 64).collect();
        let world = World {
            lightmaps: vec![Lightmap {
                width: 2,
                height: 2,
                rgba,
                bump: None,
            }],
            ..Default::default()
        };
        let normals = [
            GVec3::Z,
            -GVec3::Z,
            GVec3::X,
            GVec3::new(1., 0., 1.).normalize(),
            GVec3::new(0.3, 0.2, 0.93).normalize(),
        ];
        let (mut received, mut marked, mut lit) = (0, 0, 0);
        for x in (0..20).map(|i| -70. + 7.3 * i as f32) {
            for y in (0..20).map(|i| -70. + 7.3 * i as f32) {
                for z in [0., 0.3, -0.4, 1., 5.] {
                    let center = GVec3::new(x, y, z);
                    for normal in normals {
                        for gap in [0., 1.5] {
                            let of = |found: Option<(&Surface, GVec3)>| {
                                found.map(|(s, at)| (std::ptr::from_ref(s), at))
                            };
                            let wanted = of(scanned_receiver(&surfaces, center, normal, gap));
                            for index in [Some(&index), None] {
                                let found = of(receiver(&surfaces, index, center, normal, gap));
                                assert_eq!(found, wanted, "{center} {normal} {gap}");
                            }
                            received += usize::from(wanted.is_some());
                        }
                        for radius in [2., 6.] {
                            let places = |marks: Vec<decals::DecalVertex>| {
                                let of = marks.iter().map(|v| (v.position, v.uv));
                                of.collect::<Vec<_>>()
                            };
                            let shot = (center, glam::Quat::IDENTITY, -normal, radius);
                            let mark = |near| places(on_model(&models, near, shot));
                            let on_wall = |near| {
                                let at = (center, normal, radius);
                                places(decals::on_faces_triangles(
                                    &surfaces, near, at.0, at.1, at.2,
                                ))
                            };
                            let all: Vec<_> = decals::all_triangles(&surfaces).collect();
                            let wanted = (mark(all.clone()), on_wall(all));
                            for index in [Some(&index), None] {
                                let near = |reach| around(&surfaces, index, center, reach);
                                let on_models = mark(near(studio_decals::reach(radius)));
                                let on_walls = on_wall(near(decals::faces_reach(radius)));
                                let found = (on_models, on_walls);
                                assert_eq!(found, wanted, "{center} {normal} {radius}");
                            }
                            marked += usize::from(!wanted.0.is_empty() && !wanted.1.is_empty());
                        }
                        let light =
                            |index| lightmap_light(&world, &surfaces, index, center, normal);
                        assert_eq!(light(Some(&index)), light(None), "{center} {normal}");
                        lit += usize::from(light(None).is_some());
                    }
                }
            }
        }
        // Not vacuous: plenty of hits, marks and samples on each path.
        assert!(
            received > 1000 && marked > 1000 && lit > 1000,
            "{received} {marked} {lit}"
        );
    }

    /// Every query on an index updated through many edits finds what a new one does.
    #[test]
    fn an_updated_index_finds_what_a_new_one_finds() {
        let mut surfaces = surfaces();
        let mut world = SurfaceIndex::new(&surfaces);
        let mut sky = SurfaceIndex::layer(&surfaces, true);
        for round in 0..40_usize {
            let from = round * 7 % surfaces.len();
            let half = surfaces[from].indices.len() / 6 * 3;
            let mut moved = surfaces[from].clone();
            moved.indices = surfaces[from].indices.split_off(half);
            let mut changed = vec![from, surfaces.len()];
            surfaces.push(moved);
            if round % 5 == 4 {
                let gone = round * 3 % surfaces.len();
                surfaces[gone].indices.clear();
                changed.extend([gone, gone]);
            }
            world.update(&surfaces, &changed);
            sky.update(&surfaces, &changed);
            assert!(world.covers(&surfaces) && sky.covers(&surfaces));
            let new = SurfaceIndex::new(&surfaces);
            let new_sky = SurfaceIndex::layer(&surfaces, true);
            for x in -5..5 {
                for size in [4., 40., 4000.] {
                    let at = GVec3::new(x as f32 * 13., x as f32 * -9., 0.);
                    let bounds = (at - size, at + size);
                    assert_eq!(world.near(bounds), new.near(bounds), "{round} {at} {size}");
                    assert_eq!(sky.near(bounds), new_sky.near(bounds), "{round} {at}");
                }
            }
        }
    }

    #[test]
    fn the_index_skips_background_triangles_and_notices_a_changed_list() {
        let mut surfaces = surfaces();
        let index = SurfaceIndex::new(&surfaces);
        let everywhere = (GVec3::splat(-2000.), GVec3::splat(2000.));
        assert!(index
            .near(everywhere)
            .iter()
            .all(|&(s, _)| !surfaces[s].background));
        // Redistribute one triangle without changing the total number of indices.
        let start = surfaces[0].indices.len() - 3;
        let triangle = surfaces[0].indices.split_off(start);
        surfaces[1].indices.extend(triangle);
        assert!(!index.covers(&surfaces));
    }
}
