//! The map's own baked light where an extension's changes reach it: light that a new opening
//! lets through or a new brush or door keeps out, light of new lamps and off new faces, and the
//! shadows of static props that are gone. Everything else keeps the light it was compiled with,
//! and what changes keeps it too, less what came before and more what comes now.

use super::layers::{self, Layer};
use super::page::{self, Normals, Shelf, Texel};
use super::props::Props;
pub(super) use super::scene::Changed;
use super::scene::{FAR, Scene, Shape};
use super::{Gather, add, out, shine};
use crate::circuits::FIRST_STYLE;
use crate::geometry::Aabb;
use glam::{Vec2, Vec3};
use hl2_map_edit::baked;
use modkit_core::{Brush, Lightmap, StyledLightmap, Surface, Vertex, World};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// How far from a change the light off faces is looked at again; its shadow from the sun is
/// followed as far as it falls.
const REACH: f32 = 512.;
/// A change smaller than this share of the light, or than this much, does not show.
const SHOWS: (f32, f32) = (0.02, 0.004);
/// Of so many looks, one tells whether a texel sees a change at all.
const SPARSE: usize = 4;
/// How far off its ground light is looked for, for terrain.
const PUSH: f32 = 1.;

/// The map before an extension's file changed it, as far as its light needs it.
#[derive(Default)]
pub(crate) struct Before {
    brushes: Vec<Brush>,
    materials: Vec<Vec<String>>,
    pub(crate) surfaces: Vec<Surface>,
    removed: BTreeSet<usize>,
    /// How many surfaces and entities there were: those after them are added.
    pub(super) count: (usize, usize),
}

impl Before {
    /// `relights`: the file changes what is solid or shines, not static props and other
    /// materials alone.
    pub(crate) fn new(world: &World, relights: bool) -> Self {
        let removed = world.removed_static_props.clone();
        let count = (world.surfaces.len(), world.entities.len());
        let surfaces = world.surfaces.clone();
        match relights {
            true => Self {
                brushes: world.brushes.clone(),
                materials: world.brush_side_materials.clone(),
                surfaces,
                removed,
                count,
            },
            false => Self {
                surfaces,
                removed,
                count,
                ..Self::default()
            },
        }
    }

    /// How many entities there were.
    pub(crate) fn entities(&self) -> usize {
        self.count.1
    }

    /// Whether the file can not have changed any light.
    pub(crate) fn is_same(&self, world: &World) -> bool {
        self.brushes.is_empty() && self.removed(world).is_empty()
    }

    /// The static props taken out since.
    fn removed(&self, world: &World) -> Vec<usize> {
        let now = world.removed_static_props.difference(&self.removed);
        now.copied().collect()
    }
}

/// A map face whose light changed: the triangles it has, and the texels they use on their page
/// with the light they have now.
pub(super) struct Patch {
    surface: usize,
    triangles: Vec<usize>,
    from: (usize, usize),
    pub(super) texels: (usize, usize),
    light: Vec<Texel>,
    /// All its light by style, if some of it is switched.
    layers: Vec<Layer>,
}

impl Patch {
    fn of(face: &Face, light: Vec<Texel>) -> Self {
        Self {
            surface: face.surface,
            triangles: face.triangles.clone(),
            from: face.from,
            texels: face.texels,
            light,
            layers: Vec::new(),
        }
    }

    /// Takes the layers its face has, those of the extensions' styles as they are `found` now.
    fn switch(&mut self, face: &Face, found: Option<Vec<Layer>>) {
        let own = |layer: &&Layer| match layer.style {
            0 => face.compiled,
            style => style < FIRST_STYLE || found.is_none(),
        };
        self.layers = face.layers.iter().filter(own).cloned().collect();
        self.layers.extend(found.into_iter().flatten());
        if !face.compiled && !self.layers.is_empty() {
            let light = self.light.clone();
            self.layers.insert(0, Layer { style: 0, light });
        }
    }

    /// The record of its switched light at a page and a corner.
    pub(super) fn styled(&self, place: (usize, (usize, usize))) -> Option<StyledLightmap> {
        let some = !self.layers.is_empty();
        some.then(|| layers::styled(&self.layers, place, self.texels))
    }

    /// Its triangles as a surface that is lit from `place` (a page and a corner) of the new
    /// `pages`, where it writes its light.
    pub(super) fn moved(
        &self,
        world: &World,
        (page, corner): (usize, (usize, usize)),
        (pages, base): (&mut [Lightmap], usize),
    ) -> Surface {
        page::put(&mut pages[page], corner, self.texels, &self.light);
        let surface = &world.surfaces[self.surface];
        let old = surface.lightmap.map(|p| page::size(&world.lightmaps[p]));
        let place = |(x, y): (usize, usize)| Vec2::new(x as f32, y as f32);
        let by = place(corner) + 1. - place(self.from);
        let triangles = surface.indices.as_chunks::<3>().0;
        let moved = self.triangles.iter().flat_map(|&n| triangles[n]).map(|i| {
            let mut v = surface.vertices[i as usize].clone();
            v.light_uv = (v.light_uv * old.unwrap_or(Vec2::ONE) + by) / page::size(&pages[page]);
            v
        });
        let vertices: Vec<_> = moved.collect();
        Surface {
            background: false,
            material: surface.material.clone(),
            indices: (0..vertices.len() as u32).collect(),
            vertices,
            lightmap: Some(base + page),
            flex_source: None,
        }
    }
}

/// Takes the patches' triangles out of the surfaces they were on.
pub(super) fn take_out(patches: &[Patch], surfaces: &mut [Surface]) {
    let mut gone = BTreeMap::<usize, HashSet<usize>>::new();
    for patch in patches {
        gone.entry(patch.surface)
            .or_default()
            .extend(&patch.triangles);
    }
    for (surface, gone) in gone {
        let indices = &mut surfaces[surface].indices;
        let all = indices.as_chunks::<3>().0.iter().enumerate();
        let kept = all.filter(|(n, _)| !gone.contains(n)).flat_map(|(_, t)| *t);
        *indices = kept.collect();
    }
}

/// One face of the map: triangles of a surface that share corners and their light there.
struct Face {
    surface: usize,
    triangles: Vec<usize>,
    corners: Vec<[Vec3; 3]>,
    normals: Normals,
    /// Of terrain, the corners again: with the normal of the ground around them, and their place
    /// among the page's texels for their light.
    ground: Vec<[Vertex; 3]>,
    page: usize,
    /// Its part of the page.
    from: (usize, usize),
    texels: (usize, usize),
    /// A point's place and that of one texel farther across and down.
    plane: (Vec3, Vec3, Vec3),
    bounds: Aabb,
    /// All its light by style, if some of it is switched, and whether that is the map compiler's:
    /// no change is followed in its light.
    layers: Vec<Layer>,
    compiled: bool,
}

impl Face {
    fn new(world: &World, surface: usize, triangles: Vec<usize>, hills: &Hills) -> Option<Self> {
        let s = &world.surfaces[surface];
        let page = s.lightmap?;
        let size = page::size(world.lightmaps.get(page)?);
        let all = s.indices.as_chunks::<3>().0;
        let at = |n: usize| all[n].map(|i| &s.vertices[i as usize]);
        let area = |n: &usize| {
            let [a, b, c] = at(*n).map(|v| v.position);
            (b - a).cross(c - a).length()
        };
        let largest = triangles.iter().max_by(|a, b| area(a).total_cmp(&area(b)));
        let [a, b, c] = at(*largest?);
        let texel = |v: &Vertex| v.light_uv * size - 0.5;
        let (s1, s2) = (texel(b) - texel(a), texel(c) - texel(a));
        let det = s1.perp_dot(s2);
        if det.abs() < 1e-3 {
            return None;
        }
        let (p, q) = (b.position - a.position, c.position - a.position);
        let (across, down) = ((p * s2.y - q * s1.y) / det, (q * s1.x - p * s2.x) / det);
        let origin = a.position - across * texel(a).x - down * texel(a).y;
        let uvs = triangles.iter().flat_map(|&n| at(n).map(texel));
        let (lo, hi) = uvs.fold((Vec2::MAX, Vec2::MIN), |(lo, hi), t| (lo.min(t), hi.max(t)));
        let last = size.as_uvec2() - 1;
        // Every texel its filtering reads, a little less than one it only touches.
        let lo = (lo + 0.01).floor().max(Vec2::ZERO).as_uvec2().min(last);
        let hi = (hi - 0.01)
            .ceil()
            .max(Vec2::ZERO)
            .as_uvec2()
            .clamp(lo, last);
        let corners: Vec<_> = triangles
            .iter()
            .map(|&n| at(n).map(|v| v.position))
            .collect();
        let hilly = |v: &Vertex| {
            Some(Vertex {
                normal: *hills.get(&place(v))?,
                light_uv: texel(v),
                ..v.clone()
            })
        };
        let hilly = |n: &usize| {
            let [a, b, c] = at(*n).map(hilly);
            Some([a?, b?, c?])
        };
        let ground = triangles.iter().map(hilly).collect::<Option<_>>();
        let all = corners.iter().flatten();
        let (min, max) = all.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
        let texels = (hi - lo + 1).as_usizevec2();
        Some(Self {
            surface,
            normals: page::normals(Some([a, b, c]), a.normal),
            ground: ground.unwrap_or_default(),
            triangles,
            corners,
            page,
            from: (lo.x as usize, lo.y as usize),
            texels: (texels.x, texels.y),
            plane: (origin, across, down),
            bounds: Aabb { min, max },
            layers: Vec::new(),
            compiled: false,
        })
        .filter(|face| Shelf::takes(face.texels) && a.normal != Vec3::ZERO)
    }

    /// Its texels' numbers.
    fn numbers(&self) -> std::ops::Range<u32> {
        0..(self.texels.0 * self.texels.1) as u32
    }

    /// Where a texel lies among the page's, off its middle by `by`.
    fn spot(&self, n: usize, by: Vec2) -> Vec2 {
        let (x, y) = (n % self.texels.0, n / self.texels.0);
        Vec2::new((self.from.0 + x) as f32, (self.from.1 + y) as f32) + by
    }

    /// A point of a texel, off its middle by `by`, on the face's nearest triangle, a little in
    /// from its edge and off its plane.
    fn point(&self, n: usize, by: Vec2) -> Vec3 {
        if !self.ground.is_empty() {
            return self.on_ground(n, by).0;
        }
        let p = self.loose(n, by);
        let near = self.corners.iter().map(|t| (baked::closest(*t, p), t));
        let near =
            near.min_by(|(a, _), (b, _)| a.distance_squared(p).total_cmp(&b.distance_squared(p)));
        let (p, [a, b, c]) = near.expect("a triangle");
        let way = (a + b + c) / 3. - p;
        p + way.clamp_length_max(0.5) + self.normals[0] * 0.5
    }
    /// The same for a flat face, wherever the texel lies.
    fn loose(&self, n: usize, by: Vec2) -> Vec3 {
        let (spot, (origin, across, down)) = (self.spot(n, by), self.plane);
        origin + across * spot.x + down * spot.y
    }
    /// A point of a texel of terrain, a little off the ground, and the normals there.
    fn on_ground(&self, n: usize, by: Vec2) -> (Vec3, Normals) {
        let spot = self.spot(n, by);
        let weights = self.ground.iter().map(|t| {
            let [a, b, c] = t.each_ref().map(|v| v.light_uv - spot);
            let all = (b - a).perp_dot(c - a);
            let parts = [b.perp_dot(c), c.perp_dot(a), a.perp_dot(b)];
            (t, parts.map(|part| part / all))
        });
        let inside = |w: &[f32; 3]| w.iter().copied().fold(f32::MAX, f32::min);
        let weights = weights.filter(|(_, w)| w[0].is_finite());
        let nearest = weights.max_by(|a, b| inside(&a.1).total_cmp(&inside(&b.1)));
        let Some((triangle, w)) = nearest else {
            return (self.loose(n, by), self.normals);
        };
        let w = w.map(|w| w.max(0.));
        let mean = |of: fn(&Vertex) -> Vec3| {
            let parts = triangle.iter().zip(w).map(|(v, w)| of(v) * w);
            parts.sum::<Vec3>() / w.iter().sum::<f32>()
        };
        let normal = mean(|v| v.normal).normalize_or(self.normals[0]);
        let normals = page::normals(Some(triangle.each_ref()), normal);
        (mean(|v| v.position) + normal * PUSH, normals)
    }
    /// The middle of a texel, wherever it lies, off the face, and the normals there.
    fn middle(&self, n: usize) -> (Vec3, Normals) {
        match self.ground.is_empty() {
            true => {
                let p = self.loose(n, Vec2::ZERO) + self.normals[0] * 0.5;
                (p, self.normals)
            }
            false => self.on_ground(n, Vec2::ZERO),
        }
    }
    /// The light the texel has on its page.
    fn light(&self, world: &World, n: usize) -> Texel {
        let page = &world.lightmaps[self.page];
        let (x, y) = (
            self.from.0 + n % self.texels.0,
            self.from.1 + n / self.texels.0,
        );
        let at = (y * usize::from(page.width) + x) * 4;
        let read = |layer: &[u16]| Vec3::from_array([0, 1, 2].map(|c| page::whole(layer[at + c])));
        let plain = read(&page.rgba);
        match page.bump.as_deref() {
            Some([a, b, c]) => [plain, read(a), read(b), read(c)],
            None => [plain; 4],
        }
    }
}

/// A vertex by its place and its light's.
type Place = ([u32; 3], [u32; 2]);
/// The normal of the ground about each vertex of the terrain, whose own is that of the flat face
/// it was made from.
type Hills = HashMap<Place, Vec3>;

fn place(v: &Vertex) -> Place {
    let (p, t) = (v.position.to_array(), v.light_uv.to_array());
    (p.map(f32::to_bits), t.map(f32::to_bits))
}

fn hills(world: &World) -> Hills {
    // Neighbours meet to less than this.
    let joint = |p: Vec3| (p * 8.).round().as_ivec3();
    let mut sums = HashMap::<_, Vec3>::new();
    for surface in &world.terrain {
        for triangle in surface.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|i| &surface.vertices[i as usize]);
            let up = (b.position - a.position).cross(c.position - a.position);
            let up = up * up.dot(a.normal).signum();
            for v in [a, b, c] {
                *sums.entry(joint(v.position)).or_default() += up;
            }
        }
    }
    let vertices = world.terrain.iter().flat_map(|s| &s.vertices);
    let normal = |v: &Vertex| {
        let sum = sums.get(&joint(v.position)).copied().unwrap_or_default();
        sum.normalize_or(v.normal)
    };
    vertices.map(|v| (place(v), normal(v))).collect()
}

/// The map's lit faces.
fn faces(world: &World) -> Vec<Face> {
    let hills = hills(world);
    let mut faces = Vec::new();
    for (n, surface) in world.surfaces.iter().enumerate() {
        let lit = surface.lightmap.is_some() && !surface.background;
        if !lit || surface.vertices.first().is_none_or(|v| v.skin.is_some()) {
            continue;
        }
        let triangles = surface.indices.as_chunks::<3>().0;
        // Each triangle's number leads to the lowest of those it hangs together with.
        let mut first: Vec<usize> = (0..triangles.len()).collect();
        let mut seen = HashMap::new();
        for (t, corners) in triangles.iter().enumerate() {
            for &i in corners {
                let v = &surface.vertices[i as usize];
                let other = *seen.entry(place(v)).or_insert(t);
                let (a, b) = (root(&mut first, t), root(&mut first, other));
                first[a.max(b)] = a.min(b);
            }
        }
        let mut groups = BTreeMap::<usize, Vec<usize>>::new();
        for t in 0..triangles.len() {
            groups.entry(root(&mut first, t)).or_default().push(t);
        }
        let groups = groups.into_values();
        faces.extend(groups.filter_map(|g| Face::new(world, n, g, &hills)));
    }
    for face in &mut faces {
        let switched = world.lightmap_styles.iter().find(|s| {
            let apart = |a: usize, w: usize, b: usize, x: usize| a + w <= b || b + x <= a;
            s.page == face.page
                && !apart(s.x, s.width, face.from.0, face.texels.0)
                && !apart(s.y, s.height, face.from.1, face.texels.1)
        });
        if let Some(switched) = switched {
            (face.layers, face.compiled) = layers::known(switched, face.from, face.texels);
        }
    }
    faces
}

fn root(first: &mut [usize], mut t: usize) -> usize {
    while first[t] != t {
        first[t] = first[first[t]];
        t = first[t];
    }
    t
}

/// What became of one texel.
enum Now {
    Same,
    /// Inside something solid that was not there.
    Buried,
    Lit(Texel),
}

struct Relight<'a> {
    world: &'a World,
    gather: &'a Gather<'a>,
    before: Scene<'a>,
    changed: Changed,
    /// Every change and every added lamp.
    places: Vec<Aabb>,
    /// Light of the new faces.
    plain: &'a [Vec3],
    /// The way to the sun.
    sun: Option<Vec3>,
}

/// The map's faces whose light is no longer what it was `before`.
pub(super) fn changed(
    world: &World,
    (before, props): (&Before, &Props),
    gather: &Gather,
    plain: &[Vec3],
) -> Vec<Patch> {
    let entities = before.count.1;
    // Where only props went, the map's faces and brushes are what they were.
    let shape = match before.brushes.is_empty() {
        true => Shape {
            entities: &world.entities[..entities],
            gone: &before.removed,
            ..Shape::of(world)
        },
        false => Shape {
            brushes: &before.brushes,
            materials: &before.materials,
            surfaces: &before.surfaces,
            entities: &world.entities[..entities],
            gone: &before.removed,
        },
    };
    let sun = gather.lights.iter().find(|l| l.is_sun());
    let changed = {
        let gone = before.removed(world).into_iter();
        let left = gone.flat_map(|prop| props.boxes(prop));
        let before = (shape.brushes, shape.materials);
        Changed::new(world, before, (&world.entities[entities..], left))
    };
    let lamps = gather.lights.iter().filter(|l| l.added);
    let lamps = lamps.map(|l| Aabb {
        min: l.origin,
        max: l.origin,
    });
    let relight = Relight {
        places: changed.boxes.iter().copied().chain(lamps).collect(),
        world,
        gather,
        before: Scene::new(world, (&shape, props), &[]),
        changed,
        plain,
        sun: sun.and_then(|l| Some(l.arrive(Vec3::ZERO, (0., 0.))?.toward)),
    };
    let faces = faces(world);
    let texels: Vec<(u32, u32)> = (faces.iter().enumerate())
        .filter(|(_, face)| !face.compiled && relight.reaches(face))
        .flat_map(|(f, face)| face.numbers().map(move |n| (f as u32, n)))
        .collect();
    let now = super::in_parallel(&texels, |&(f, n)| {
        relight.texel(&faces[f as usize], n as usize)
    });
    let mut now = now.into_iter();
    let mut patches = BTreeMap::new();
    for part in texels.chunk_by(|a, b| a.0 == b.0) {
        let now: Vec<Now> = now.by_ref().take(part.len()).collect();
        if now.iter().any(|n| matches!(n, Now::Lit(_))) {
            let f = part[0].0 as usize;
            patches.insert(f, relight.patch(&faces[f], &now));
        }
    }
    relight.switch(&faces, &mut patches);
    patches.into_values().collect()
}

impl Relight<'_> {
    /// Whether any of a face may have other light than before.
    fn reaches(&self, face: &Face) -> bool {
        let near = face.bounds.expanded(REACH);
        let meets = |b: &Aabb| b.min.cmple(near.max).all() && b.max.cmpge(near.min).all();
        let sunny = |sun: Vec3| !face.ground.is_empty() || sun.dot(face.normals[0]) > 0.;
        self.sun.is_some_and(sunny) || self.places.iter().any(meets)
    }

    fn texel(&self, face: &Face, n: usize) -> Now {
        let (p, normals) = &face.middle(n);
        let p = *p;
        let sunny = self.sun.filter(|sun| sun.dot(normals[0]) > 0.);
        let near = |b: &Aabb| (p.clamp(b.min, b.max)).distance_squared(p) < REACH * REACH;
        let near = self.places.iter().any(near);
        if !near && !sunny.is_some_and(|sun| self.changed.meets((p, sun), FAR)) {
            return Now::Same;
        }
        let points = self.gather.open(|by| face.point(n, by));
        if points.is_empty() {
            return match self.before.buried(face.point(n, Vec2::ZERO)) {
                true => Now::Same,
                false => Now::Buried,
            };
        }
        let change = self.change(&points, normals, near);
        let old = face.light(self.world, n);
        let shows = change[0].abs().max_element() > SHOWS.0 * old[0].max_element() + SHOWS.1;
        if !shows {
            return Now::Same;
        }
        let lit = self.gather.gather(&points, normals);
        let all = self.gather.finish(&lit, normals, self.plain);
        let now: [Vec3; 4] = std::array::from_fn(|k| {
            // What no longer comes may not have come before either, and what comes now may have:
            // a static prop's shadow is not all its pieces'.
            let now = old[k] + change[k];
            now.clamp(old[k].min(all[k]), old[k].max(all[k]))
        });
        let more = (now[0] - old[0]).abs().max_element();
        match more > SHOWS.0 * old[0].max_element() + SHOWS.1 {
            true => Now::Lit(now),
            false => Now::Same,
        }
    }

    /// What comes now less what came before. `near`: light off faces is looked at too.
    fn change(&self, points: &[Vec3], normals: &Normals, near: bool) -> Texel {
        let (p, scene) = (points[0], &self.gather.scene);
        let mut change = Texel::default();
        for light in &self.gather.lights {
            let Some(ray) = light.arrive(p, (0., 0.)) else {
                continue;
            };
            let limit = ray.source.map_or(FAR, |s| s.distance(p));
            if !light.added && !self.changed.meets((p, ray.toward), limit) {
                continue;
            }
            let now = shine(light, scene, points, normals);
            let was = match light.added {
                true => Texel::default(),
                false => shine(light, &self.before, points, normals),
            };
            for k in 0..4 {
                change[k] += now[k] - was[k];
            }
        }
        if !near {
            return change;
        }
        // Whether a look ends at a change or short of one: what is behind that is not seen,
        // then or now.
        let meets = |way: Vec3| {
            self.changed.meets((p, way), REACH) && {
                let end = self.before.end(p, way);
                self.changed.meets((p, way), end.min(REACH))
            }
        };
        let ways = || {
            self.gather
                .looks
                .iter()
                .map(|look| (*look, out(normals[0], *look)))
        };
        // A change that none of every few looks meets is too small to show.
        if !ways().step_by(SPARSE).any(|(_, way)| meets(way)) {
            return change;
        }
        let weights = self.gather.weights(normals);
        for (look, way) in ways().filter(|(_, way)| meets(*way)) {
            let light = |scene: &Scene| {
                let handed = self.gather.handed(scene, p, way);
                let open = handed
                    .open
                    .map(|(texel, reflects)| self.plain[texel as usize] * reflects);
                handed.light + open.unwrap_or_default()
            };
            let more = light(scene) - light(&self.before);
            add(&mut change, more, &weights, look);
        }
        change
    }

    fn patch(&self, face: &Face, now: &[Now]) -> Patch {
        let light = now.iter().enumerate().map(|(n, now)| match now {
            Now::Lit(light) => *light,
            Now::Same | Now::Buried => face.light(self.world, n),
        });
        let mut light: Vec<Texel> = light.collect();
        let buried = |n: usize| matches!(now[n], Now::Buried);
        super::uncover(&mut light, face.texels, buried, buried);
        Patch::of(face, light)
    }

    /// Has the patches carry the switched light of their faces, and adds those of faces where it
    /// is not what it was: there it is looked for anew, of every lamp that can be switched.
    fn switch(&self, faces: &[Face], patches: &mut BTreeMap<usize, Patch>) {
        let reached = |face: &Face| {
            let flat = face.ground.is_empty();
            let plane = flat.then_some((face.corners[0][0], face.normals[0]));
            layers::reach(&self.gather.switched, (face.bounds, plane), &self.changed)
        };
        let reached: Vec<usize> = (0..faces.len()).filter(|&f| reached(&faces[f])).collect();
        let texels: Vec<(usize, u32)> = (reached.iter())
            .flat_map(|&f| faces[f].numbers().map(move |n| (f, n)))
            .collect();
        let parts = super::in_parallel(&texels, |&(f, n)| {
            let (face, n) = (&faces[f], n as usize);
            let points = self.gather.open(|by| face.point(n, by));
            let normals = face.middle(n).1;
            (!points.is_empty()).then(|| self.gather.switched(&points, &normals))
        });
        let mut found = BTreeMap::new();
        let mut parts = &parts[..];
        for &f in &reached {
            let (own, rest) = parts.split_at(faces[f].numbers().len());
            parts = rest;
            let own = own.iter().map(Option::as_ref);
            found.insert(f, layers::gathered(own, faces[f].texels));
        }
        for (f, face) in faces.iter().enumerate() {
            let found = found.remove(&f);
            let had = face.layers.iter().filter(|l| l.style >= FIRST_STYLE);
            let had: Vec<&Layer> = had.collect();
            let other = |now: &Vec<Layer>| !layers::alike(&had, &now.iter().collect::<Vec<_>>());
            if found.as_ref().is_some_and(other) {
                let light = || face.numbers().map(|n| face.light(self.world, n as usize));
                let patch = || Patch::of(face, light().collect());
                patches.entry(f).or_insert_with(patch);
            }
            if let Some(patch) = patches.get_mut(&f) {
                patch.switch(face, found);
            }
        }
    }
}

#[cfg(test)]
mod tests;
