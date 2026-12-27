//! Building in the 3D skybox. The map's `sky_camera` shows that miniature `scale` times as large,
//! so what a file places there is given as seen from the map: the skybox is copied at that size,
//! the ordinary builders work on the copy, and only what they changed goes back, small again and
//! marked as background. Nothing there moves or can be used: doors and panes become faces, models
//! stand unsolid, and lamps reach as much less far as they are smaller.

use crate::overlays;
use glam::{EulerRot, Quat, Vec3};
use hl2_map_edit::brush;
use hl2_map_edit::geometry::Aabb;
use modkit_core::{Brush, Entity, OpenedRegion, Surface, Vertex, World, parse_vec3};
use serde::Deserialize;

/// Said of a file's entry for the skybox of a map without one.
pub(crate) const NO_SKY: &str = "the map has no 3D skybox";
/// How far past its faces a brush of the skybox may reach.
const BEYOND: f32 = 128.;

/// Where a file's entry goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Space {
    #[default]
    Map,
    Sky,
}

/// How the map sees its 3D skybox.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Miniature {
    origin: Vec3,
    scale: f32,
}

impl Miniature {
    pub fn of(world: &World) -> Option<Self> {
        let camera = world.background_camera.as_ref()?;
        Some(Self {
            origin: camera.origin,
            scale: camera.scale,
        })
    }
    /// Where a point of the skybox appears, in the map's coordinates.
    pub fn seen(&self, p: Vec3) -> Vec3 {
        (p - self.origin) * self.scale
    }
    /// Where in the skybox what appears at `p` is.
    pub fn placed(&self, p: Vec3) -> Vec3 {
        self.origin + p / self.scale
    }
    pub fn scale(&self) -> f32 {
        self.scale
    }
    fn surface(&self, mut s: Surface, to: impl Fn(Vec3) -> Vec3, background: bool) -> Surface {
        s.vertices
            .iter_mut()
            .for_each(|v| v.position = to(v.position));
        s.background = background;
        s
    }
    fn seen_brush(&self, b: &Brush) -> Brush {
        let mut b = b.clone();
        for p in &mut b.planes {
            p.distance = (p.distance - p.normal.dot(self.origin)) * self.scale;
        }
        b
    }
    fn placed_brush(&self, mut b: Brush) -> Brush {
        for p in &mut b.planes {
            p.distance = p.normal.dot(self.origin) + p.distance / self.scale;
        }
        b
    }
}

/// The skybox as it appears from the map, as a world of its own.
pub(crate) struct Copy {
    pub world: World,
    camera: Miniature,
    /// The places in the map of the copy's first brushes, faces and overlays.
    brushes: Vec<usize>,
    faces: Vec<usize>,
    overlays: Vec<usize>,
}

/// The copy of `world`'s skybox, if it has one.
pub(crate) fn copy(world: &World) -> Option<Copy> {
    let camera = Miniature::of(world)?;
    let faces: Vec<usize> = (0..world.surfaces.len())
        .filter(|&i| world.surfaces[i].background)
        .collect();
    let points = faces
        .iter()
        .flat_map(|&i| world.surfaces[i].vertices.iter());
    let mut reach = points.map(|v| Aabb {
        min: v.position,
        max: v.position,
    });
    let first = reach.next();
    let reach = first.map(|first| {
        let all = reach.fold(first, |a, b| Aabb {
            min: a.min.min(b.min),
            max: a.max.max(b.max),
        });
        all.expanded(BEYOND)
    });
    let inside = |i: &usize| {
        let both = reach.zip(brush::bounds(world, *i));
        both.is_some_and(|(r, b)| b.min.cmpge(r.min).all() && b.max.cmple(r.max).all())
    };
    let brushes: Vec<usize> = (0..world.brushes.len()).filter(inside).collect();
    let overlays: Vec<usize> = (0..world.overlays.len())
        .filter(|&i| world.overlays[i].background)
        .collect();
    let seen = |s: &Surface| camera.surface(s.clone(), |p| camera.seen(p), false);
    let copy = World {
        name: world.name.clone(),
        brushes: (brushes.iter())
            .map(|&i| camera.seen_brush(&world.brushes[i]))
            .collect(),
        brush_side_materials: (brushes.iter())
            .map(|&i| {
                world
                    .brush_side_materials
                    .get(i)
                    .cloned()
                    .unwrap_or_default()
            })
            .collect(),
        surfaces: faces.iter().map(|&i| seen(&world.surfaces[i])).collect(),
        overlays: overlays.iter().map(|&i| seen(&world.overlays[i])).collect(),
        material_surfaceprops: world.material_surfaceprops.clone(),
        ..World::default()
    };
    Some(Copy {
        world: copy,
        camera,
        brushes,
        faces,
        overlays,
    })
}

/// Builds on the copy of the skybox with `build`, which returns what became of the brush sides it
/// moved, and puts what changed into `world`. False: the map has no skybox.
pub(crate) fn within(world: &mut World, build: impl FnOnce(&mut World) -> overlays::Sides) -> bool {
    let Some(mut sky) = copy(world) else {
        return false;
    };
    let before = sky.world.clone();
    let sides = build(&mut sky.world);
    overlays::follow(&mut sky.world, &before.surfaces, &sides);
    sky.put_back(&before, world);
    true
}

fn same_brush(a: &Brush, b: &Brush) -> bool {
    let plane = |p: &modkit_core::Plane| (p.normal, p.distance);
    a.contents == b.contents && a.planes.iter().map(plane).eq(b.planes.iter().map(plane))
}

fn same_vertex(a: &Vertex, b: &Vertex) -> bool {
    (a.position, a.uv, a.light_uv, a.color) == (b.position, b.uv, b.light_uv, b.color)
}

fn same_face(a: &Surface, b: &Surface) -> bool {
    a.material == b.material
        && a.indices == b.indices
        && a.vertices.len() == b.vertices.len()
        && std::iter::zip(&a.vertices, &b.vertices).all(|(a, b)| same_vertex(a, b))
}

/// What grows around all that was put into the skybox.
#[derive(Default)]
struct Reach(Option<Aabb>);

impl Reach {
    fn add(&mut self, s: &Surface) {
        for &i in &s.indices {
            let p = s.vertices[i as usize].position;
            let b = self.0.get_or_insert(Aabb { min: p, max: p });
            (b.min, b.max) = (b.min.min(p), b.max.max(p));
        }
    }
}

impl Copy {
    fn put_back(mut self, before: &World, world: &mut World) {
        let camera = self.camera;
        let mut built = std::mem::take(&mut self.world);
        let mut reach = Reach::default();
        let mut materials = std::mem::take(&mut built.brush_side_materials).into_iter();
        for (k, b) in std::mem::take(&mut built.brushes).into_iter().enumerate() {
            let sides = materials.next().unwrap_or_default();
            match self.brushes.get(k) {
                Some(&i) => {
                    let changed = !same_brush(&b, &before.brushes[k])
                        || before.brush_side_materials.get(k) != Some(&sides);
                    if changed {
                        world.brushes[i] = camera.placed_brush(b);
                        if let Some(own) = world.brush_side_materials.get_mut(i) {
                            *own = sides;
                        }
                    }
                }
                None => {
                    world
                        .brush_side_materials
                        .resize(world.brushes.len(), Vec::new());
                    world.brushes.push(camera.placed_brush(b));
                    world.brush_side_materials.push(sides);
                }
            }
        }
        for (k, face) in std::mem::take(&mut built.surfaces).into_iter().enumerate() {
            let (old, own) = (before.surfaces.get(k), self.faces.get(k));
            if old.is_some_and(|old| same_face(old, &face)) {
                continue;
            }
            let mut small = camera.surface(face.clone(), |p| camera.placed(p), true);
            if let (Some(old), Some(&i)) = (old, own) {
                // The corners it had stay to the bit, or a change to the running map would
                // take every one of them for new.
                for (n, v) in face.vertices.iter().enumerate() {
                    if old.vertices.get(n).is_some_and(|o| same_vertex(o, v)) {
                        small.vertices[n] = world.surfaces[i].vertices[n].clone();
                    }
                }
                reach.add(&small);
                world.surfaces[i] = small;
            } else {
                reach.add(&small);
                world.surfaces.push(small);
            }
        }
        for (k, overlay) in std::mem::take(&mut built.overlays).into_iter().enumerate() {
            let Some(&i) = self.overlays.get(k) else {
                continue;
            };
            if !same_face(&before.overlays[k], &overlay) {
                world.overlays[i] = camera.surface(overlay, |p| camera.placed(p), true);
            }
        }
        for face in still(camera, &mut built, world) {
            reach.add(&face);
            world.surfaces.push(face);
        }
        // The map's visibility data must not take what stands in solid space for unseen.
        let opened = built.opened.iter().map(|r| OpenedRegion {
            min: camera.placed(r.min),
            max: camera.placed(r.max),
            anchor: camera.placed(r.anchor),
        });
        world.opened.extend(opened);
        world.opened.extend(reach.0.map(|b| OpenedRegion {
            min: b.min,
            max: b.max,
            anchor: camera.origin,
        }));
    }
}

/// Adds the entities built on the copy that only show or shine; the faces of brush entities are
/// returned, to stand where the entity would have.
fn still(camera: Miniature, built: &mut World, world: &mut World) -> Vec<Surface> {
    let mut faces = Vec::new();
    for entity in std::mem::take(&mut built.entities) {
        let origin = entity.origin();
        let model = entity.get("model").map(str::to_owned);
        if let Some(id) = model.as_deref().and_then(|m| m.strip_prefix('*')) {
            let id = id.parse::<usize>().ok();
            let own = built.brush_models.iter().find(|m| Some(m.id) == id);
            let angles = parse_vec3(entity.get("angles").unwrap_or("0 0 0")).unwrap_or(Vec3::ZERO);
            let turn = Quat::from_euler(
                EulerRot::ZYX,
                angles.y.to_radians(),
                angles.x.to_radians(),
                angles.z.to_radians(),
            );
            for face in own.into_iter().flat_map(|m| &m.surfaces) {
                let to = |p| camera.placed(origin + turn * p);
                let mut face = camera.surface(face.clone(), to, true);
                face.vertices
                    .iter_mut()
                    .for_each(|v| v.normal = turn * v.normal);
                faces.push(face);
            }
            continue;
        }
        let entity = match entity.class() {
            "light" | "light_spot" => lamp(camera, entity),
            _ if model.is_some_and(|m| m.to_ascii_lowercase().ends_with(".mdl")) => {
                prop(camera, entity)
            }
            _ => continue,
        };
        world.background_entities.push(world.entities.len());
        world.entities.push(entity);
    }
    faces
}

fn set(entity: &mut Entity, key: &str, value: String) {
    let found = entity.properties.iter_mut();
    match found.into_iter().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
        Some((_, own)) => *own = value,
        None => entity.properties.push((key.to_owned(), value)),
    }
}

fn text(p: Vec3) -> String {
    format!("{} {} {}", p.x, p.y, p.z)
}

/// A lamp's light with its reach made as small as the lamp.
fn lamp(camera: Miniature, mut entity: Entity) -> Entity {
    let origin = camera.placed(entity.origin());
    set(&mut entity, "origin", text(origin));
    for key in ["_fifty_percent_distance", "_zero_percent_distance"] {
        let reach = entity.get(key).and_then(|v| v.trim().parse::<f32>().ok());
        if let Some(reach) = reach {
            set(&mut entity, key, (reach / camera.scale).to_string());
        }
    }
    entity
}

/// A model as one that only stands there.
fn prop(camera: Miniature, mut entity: Entity) -> Entity {
    let origin = camera.placed(entity.origin());
    let size = entity
        .get("modelscale")
        .and_then(|v| v.trim().parse::<f32>().ok());
    entity.properties.retain(|(key, _)| {
        !["targetname", "parentname"]
            .iter()
            .any(|k| key.eq_ignore_ascii_case(k))
    });
    set(&mut entity, "classname", "prop_dynamic".into());
    set(&mut entity, "origin", text(origin));
    set(&mut entity, "solid", "0".into());
    set(
        &mut entity,
        "modelscale",
        (size.unwrap_or(1.) / camera.scale).to_string(),
    );
    entity
}

#[cfg(test)]
mod tests;
