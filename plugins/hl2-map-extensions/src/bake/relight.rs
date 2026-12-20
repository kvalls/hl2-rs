//! The map's own baked light where an extension's changes reach it: light that a new opening
//! lets through or a new brush or door keeps out, light of new lamps and off new faces, and the
//! shadows of static props that are gone. Everything else keeps the light it was compiled with,
//! and what changes keeps it too, less what came before and more what comes now.

use super::page::{self, Normals, Shelf, Texel};
use super::scene::{Changed, FAR, Scene, Shape};
use super::{Gather, Handed, add, out, shine};
use crate::geometry::Aabb;
use glam::{Vec2, Vec3};
use hl2_map_edit::baked;
use modkit_core::{Brush, Lightmap, Surface, Vertex, World};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// How far from a change the light off faces is looked at again; its shadow from the sun is
/// followed as far as it falls.
const REACH: f32 = 512.;
/// A change smaller than this share of the light, or than this much, does not show.
const SHOWS: (f32, f32) = (0.02, 0.004);
/// Of so many looks, one tells whether a texel sees a change at all.
const SPARSE: usize = 4;
/// How far from its foot, and how high, a static prop's shadow is looked for.
const PROP: (f32, f32) = (160., 450.);
/// What lies lower than this below the sun's ray does not shade.
const FLAT: f32 = 16.;

/// The map before an extension's file changed it, as far as its light needs it.
#[derive(Default)]
pub(crate) struct Before {
    brushes: Vec<Brush>,
    materials: Vec<Vec<String>>,
    surfaces: Vec<Surface>,
    removed: BTreeSet<usize>,
}

impl Before {
    /// `builds`: the file changes brushes and faces too, not static props alone.
    pub(crate) fn new(world: &World, builds: bool) -> Self {
        let removed = world.removed_static_props.clone();
        match builds {
            true => Self {
                brushes: world.brushes.clone(),
                materials: world.brush_side_materials.clone(),
                surfaces: world.surfaces.clone(),
                removed,
            },
            false => Self {
                removed,
                ..Self::default()
            },
        }
    }

    /// Whether the file can not have changed any light.
    pub(super) fn is_same(&self, world: &World) -> bool {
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
}

impl Patch {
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
    page: usize,
    /// Its part of the page.
    from: (usize, usize),
    texels: (usize, usize),
    /// A point's place and that of one texel farther across and down.
    plane: (Vec3, Vec3, Vec3),
    bounds: Aabb,
}

impl Face {
    fn new(world: &World, surface: usize, triangles: Vec<usize>) -> Option<Self> {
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
        let all = corners.iter().flatten();
        let (min, max) = all.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
        let texels = (hi - lo + 1).as_usizevec2();
        Some(Self {
            surface,
            normals: page::normals(Some([a, b, c]), a.normal),
            triangles,
            corners,
            page,
            from: (lo.x as usize, lo.y as usize),
            texels: (texels.x, texels.y),
            plane: (origin, across, down),
            bounds: Aabb { min, max },
        })
        .filter(|face| Shelf::takes(face.texels) && a.normal != Vec3::ZERO)
    }

    /// A point of a texel, off its middle by `by`, on the face's nearest triangle, a little in
    /// from its edge and off its plane.
    fn point(&self, n: usize, by: Vec2) -> Vec3 {
        let p = self.loose(n, by);
        let near = self.corners.iter().map(|t| (baked::closest(*t, p), t));
        let near =
            near.min_by(|(a, _), (b, _)| a.distance_squared(p).total_cmp(&b.distance_squared(p)));
        let (p, [a, b, c]) = near.expect("a triangle");
        let way = (a + b + c) / 3. - p;
        p + way.clamp_length_max(0.5) + self.normals[0] * 0.5
    }
    /// The same, wherever the texel lies.
    fn loose(&self, n: usize, by: Vec2) -> Vec3 {
        let (x, y) = (
            self.from.0 + n % self.texels.0,
            self.from.1 + n / self.texels.0,
        );
        let (origin, across, down) = self.plane;
        origin + across * (x as f32 + by.x) + down * (y as f32 + by.y)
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

/// The map's lit faces, without those whose light is switched.
fn faces(world: &World) -> Vec<Face> {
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
                let key = (
                    v.position.to_array().map(f32::to_bits),
                    v.light_uv.to_array().map(f32::to_bits),
                );
                let other = *seen.entry(key).or_insert(t);
                let (a, b) = (root(&mut first, t), root(&mut first, other));
                first[a.max(b)] = a.min(b);
            }
        }
        let mut groups = BTreeMap::<usize, Vec<usize>>::new();
        for t in 0..triangles.len() {
            groups.entry(root(&mut first, t)).or_default().push(t);
        }
        let groups = groups.into_values();
        faces.extend(groups.filter_map(|g| Face::new(world, n, g)));
    }
    faces.retain(|face| {
        !world.lightmap_styles.iter().any(|s| {
            let apart = |a: usize, w: usize, b: usize, x: usize| a + w <= b || b + x <= a;
            s.page == face.page
                && !apart(s.x, s.width, face.from.0, face.texels.0)
                && !apart(s.y, s.height, face.from.1, face.texels.1)
        })
    });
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
    /// The feet of the static props that are gone, and of the others.
    props: (Vec<Vec3>, Vec<Vec3>),
    /// The way to the sun.
    sun: Option<Vec3>,
}

/// The map's faces whose light is no longer what it was `before`; `entities`: the first that
/// was added.
pub(super) fn changed(
    world: &World,
    before: &Before,
    (gather, entities): (&Gather, usize),
    plain: &[Vec3],
) -> Vec<Patch> {
    // Where only props went, the map's faces and brushes are what they were.
    let shape = match before.brushes.is_empty() {
        true => Shape {
            entities: &world.entities[..entities],
            ..Shape::of(world)
        },
        false => Shape {
            brushes: &before.brushes,
            materials: &before.materials,
            surfaces: &before.surfaces,
            entities: &world.entities[..entities],
        },
    };
    let gone = before.removed(world);
    let props = |these_gone: bool| {
        let all = world.model_instances.iter().enumerate();
        let these = all.filter(|(i, p)| {
            let stands = !world.removed_static_props.contains(i);
            p.kind == "static_prop" && if these_gone { gone.contains(i) } else { stands }
        });
        these.map(|(_, p)| p.origin).collect::<Vec<_>>()
    };
    let sun = gather.lights.iter().find(|l| l.is_sun());
    let changed = Changed::new(world, shape.brushes, &world.entities[entities..]);
    let lamps = gather.lights.iter().filter(|l| l.added);
    let lamps = lamps.map(|l| Aabb {
        min: l.origin,
        max: l.origin,
    });
    let relight = Relight {
        places: changed.boxes.iter().copied().chain(lamps).collect(),
        world,
        gather,
        before: Scene::new(world, &shape, &[]),
        changed,
        plain,
        props: (props(true), props(false)),
        sun: sun.and_then(|l| Some(l.arrive(Vec3::ZERO, (0., 0.))?.toward)),
    };
    let faces = faces(world);
    let texels: Vec<(u32, u32)> = (faces.iter().enumerate())
        .filter(|(_, face)| relight.reaches(face))
        .flat_map(|(f, face)| (0..face.texels.0 * face.texels.1).map(move |n| (f as u32, n as u32)))
        .collect();
    let now = super::in_parallel(&texels, |&(f, n)| {
        relight.texel(&faces[f as usize], n as usize)
    });
    let mut now = now.into_iter();
    let mut patches = Vec::new();
    for part in texels.chunk_by(|a, b| a.0 == b.0) {
        let now: Vec<Now> = now.by_ref().take(part.len()).collect();
        if now.iter().any(|n| matches!(n, Now::Lit(_))) {
            patches.push(relight.patch(&faces[part[0].0 as usize], &now));
        }
    }
    patches
}

impl Relight<'_> {
    /// Whether any of a face may have other light than before.
    fn reaches(&self, face: &Face) -> bool {
        let near = face.bounds.expanded(REACH);
        let meets = |b: &Aabb| b.min.cmple(near.max).all() && b.max.cmpge(near.min).all();
        self.sun.is_some_and(|sun| sun.dot(face.normals[0]) > 0.) || self.places.iter().any(meets)
    }

    /// Whether a static prop that is gone shaded `p`, as far as its place tells: the sun's ray
    /// passes one nearer than any other that may shade it.
    fn was_shaded(&self, p: Vec3) -> bool {
        let Some(sun) = self.sun.filter(|_| !self.props.0.is_empty()) else {
            return false;
        };
        let flat = sun.truncate();
        let past = |foot: &Vec3, lowest: f32| {
            let along = (foot - p).truncate().dot(flat) / flat.length_squared().max(1e-6);
            let by = p + sun * along.max(0.) - foot;
            let high = (lowest..PROP.1).contains(&by.z);
            let side = by.truncate().length();
            if high { side } else { f32::MAX }
        };
        let nearest = |feet: &[Vec3], lowest: f32| {
            let all = feet.iter().map(|foot| past(foot, lowest));
            all.fold(f32::MAX, f32::min)
        };
        // The ground about its foot may lie lower than that.
        let gone = nearest(&self.props.0, -FLAT);
        gone < PROP.0 && gone <= nearest(&self.props.1, FLAT)
    }

    fn texel(&self, face: &Face, n: usize) -> Now {
        let normals = &face.normals;
        let p = face.loose(n, Vec2::ZERO) + normals[0] * 0.5;
        let sunny = self.sun.filter(|sun| sun.dot(normals[0]) > 0.);
        let shaded = sunny.is_some() && self.was_shaded(p);
        let near = |b: &Aabb| (p.clamp(b.min, b.max)).distance_squared(p) < REACH * REACH;
        let near = self.places.iter().any(near);
        if !shaded && !near && !sunny.is_some_and(|sun| self.changed.meets((p, sun), FAR)) {
            return Now::Same;
        }
        let points = self.gather.open(|by| face.point(n, by));
        let Some(&middle) = points.first() else {
            return match self.before.buried(face.point(n, Vec2::ZERO)) {
                true => Now::Same,
                false => Now::Buried,
            };
        };
        let change = self.change(&points, normals, near);
        let old = face.light(self.world, n);
        let shows = change[0].abs().max_element() > SHOWS.0 * old[0].max_element() + SHOWS.1;
        let shaded = shaded && {
            let sun = self.sun.expect("a sun");
            self.gather.scene.sees_sky(middle, sun)
        };
        if !shows && !shaded {
            return Now::Same;
        }
        let lit = self.gather.gather(&points, normals);
        let all = self.gather.finish(&lit, normals, self.plain);
        let now: [Vec3; 4] = std::array::from_fn(|k| {
            // What no longer comes may not have come before either, for a static prop's shadow.
            let now = (old[k] + change[k]).max(old[k].min(all[k]));
            if shaded { now.max(all[k]) } else { now }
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
            let light = |scene: &Scene| match self.gather.handed(scene, p, way) {
                Handed::Light(light) => light,
                Handed::Open(texel, reflects) => self.plain[texel as usize] * reflects,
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
        Patch {
            surface: face.surface,
            triangles: face.triangles.clone(),
            from: face.from,
            texels: face.texels,
            light,
        }
    }
}
