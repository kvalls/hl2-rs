//! Baked light for what an extension adds, as the map's compiler would have made it (Source SDK
//! `utils/vrad`): light straight from the sun, the sky and the lamps, shadowed by the edited
//! world, and what every lit face hands on, the map's own with the light it was compiled with.

mod doors;
mod layers;
mod lights;
pub(crate) mod page;
mod props;
mod relight;
mod scene;
#[cfg(test)]
mod tests;
mod volumes;

use doors::{Crossing, Numbers, Open, Solved};
use glam::{Vec2, Vec3};
use layers::{Layer, Parts};
use lights::Light;
use modkit_core::lighting::CUBE_AXES;
use modkit_core::world_extension::{ModelAmbient, ModelShapes, VerticalLight};
use modkit_core::{Surface, World};
use page::{Normals, Slot, Texel};
use props::Props;
pub(crate) use relight::Before;
pub(crate) use scene::CASTS;
use scene::{Glow, Scene, Seen, Shape};
use std::collections::VecDeque;
use std::hash::Hasher;
use std::sync::{Arc, Mutex};

/// Looks from each texel into the half space before it.
const LOOKS: usize = 256;
/// Points across a texel, each way, that its shadows are averaged over.
const ACROSS: usize = 3;
/// How often light may pass between new faces, and the change below which it stops.
const BOUNCES: usize = 64;
const SETTLED: f32 = 1e-3;

/// What one texel gets.
#[derive(Default)]
struct Lit {
    /// Light that is settled: straight from the lights, the sky and the map's own faces.
    settled: Texel,
    /// Looks that ended at a new face: which look, the texel seen and the face's reflectivity.
    open: Vec<(u16, u32, Vec3)>,
    /// What comes straight from lamps that can be switched, by their styles.
    switched: Parts,
    /// What comes straight from the others when doors are open.
    through: Vec<(Open, Texel)>,
    /// Looks that ended at a closed door.
    crossings: Vec<Crossing>,
    /// All of it lies inside something solid.
    buried: bool,
}

/// How many bakes are kept.
const KEPT: usize = 4;

/// What one bake came to: the light of the new faces and the map's own that changed.
#[derive(Default)]
pub(crate) struct Baked {
    new: Vec<Texel>,
    /// All light of each new face by style, for those with some that is switched.
    layers: Vec<Vec<Layer>>,
    old: Vec<relight::Patch>,
    /// Relative to the first entity of this file, like the new texels.
    models: Vec<(usize, ModelAmbient)>,
    /// The samples of the ambient volumes added since, in their order.
    volumes: Vec<Vec<(Vec3, ModelAmbient)>>,
    /// The entities of the layers with light through doors.
    passages: Vec<modkit_core::Entity>,
    /// How many pairs of doors let too little light through to see.
    faint: usize,
}

#[cfg(test)]
impl Baked {
    fn dark(texels: usize, faces: usize) -> Self {
        Self {
            new: vec![Default::default(); texels],
            layers: vec![Vec::new(); faces],
            old: Vec::new(),
            models: Vec::new(),
            volumes: Vec::new(),
            passages: Vec::new(),
            faint: 0,
        }
    }
}

/// The last bakes, so that a map made again from the same files is not lit again: a change to
/// the running map makes both the old version and the new one.
#[derive(Default)]
pub(crate) struct Cache {
    kept: Mutex<VecDeque<(u64, Arc<Baked>)>>,
    /// For tests of shapes: every new face is black, and nothing is solved.
    #[cfg(test)]
    dark: bool,
}

impl Cache {
    #[cfg(test)]
    pub(crate) fn dark() -> Self {
        Self {
            dark: true,
            ..Self::default()
        }
    }
    fn get(&self, key: u64, texels: usize, bake: impl FnOnce() -> Baked) -> Arc<Baked> {
        let lock = || self.kept.lock().unwrap_or_else(|p| p.into_inner());
        let known = |(k, light): &&(u64, Arc<Baked>)| *k == key && light.new.len() == texels;
        if let Some((_, light)) = lock().iter().find(known) {
            return light.clone();
        }
        let light = Arc::new(bake());
        let mut kept = lock();
        kept.truncate(KEPT - 1);
        kept.push_front((key, light.clone()));
        light
    }
}

/// Bakes the unlit faces added since `before`, by the map's lights and those of the entities added
/// since, and the map's own light where the changes reach it; returns the faces to add for the
/// parts of the map's that changed, and how many pairs of doors let too little light through to
/// see. `key` stands for all that went into this world: the same one
/// gives the light `cache` has for it.
pub(crate) fn light(
    world: &mut World,
    models: &dyn ModelShapes,
    (before, cache, key): (&Before, &Cache, u64),
) -> (Vec<Surface>, usize) {
    let unlit = |&i: &usize| {
        let surface = &world.surfaces[i];
        surface.lightmap.is_none() && hl2_map_edit::brush::is_shown(&surface.material)
    };
    let faces: Vec<usize> = (before.count.0..world.surfaces.len())
        .filter(unlit)
        .collect();
    let (slots, mut shelf) = page::lay_out(&world.surfaces, &faces);
    if slots.is_empty() && before.is_same(world) {
        return (Vec::new(), 0);
    }
    let texels = slots.iter().map(Slot::texels).sum();
    let light = cache.get(laid_out(world, key), texels, || {
        #[cfg(test)]
        if cache.dark {
            return Baked::dark(texels, slots.len());
        }
        solve(world, models, &slots, before)
    });
    world.model_ambient.extend(
        light
            .models
            .iter()
            .map(|(i, cube)| (before.count.1 + i, cube.clone())),
    );
    let added = world.ambient_volumes.iter_mut().skip(before.volumes);
    added
        .zip(&light.volumes)
        .for_each(|(volume, samples)| volume.samples.clone_from(samples));
    let places: Vec<_> = light.old.iter().map(|p| shelf.place(p.texels)).collect();
    let mut pages = shelf.blank();
    let base = world.lightmaps.len();
    let new = (&light.new[..], &light.layers[..]);
    let mut styled = page::write(&mut world.surfaces, &slots, new, (&mut pages, base));
    let patches = light.old.iter().zip(&places);
    styled.extend(patches.filter_map(|(patch, &(page, at))| patch.styled((base + page, at))));
    let patches = light.old.iter().zip(places);
    let moved = patches.map(|(patch, place)| patch.moved(world, place, (&mut pages, base)));
    let moved = moved.collect();
    relight::take_out(&light.old, &mut world.surfaces);
    world.lightmaps.extend(pages);
    world.lightmap_styles.extend(styled);
    world.entities.extend(light.passages.iter().cloned());
    (moved, light.faint)
}

/// `key` with the order of the world's faces: those of a wall are grouped by material, so a look
/// that changes no light may still move them.
fn laid_out(world: &World, key: u64) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    hasher.write_u64(key);
    for surface in &world.surfaces {
        hasher.write_usize(surface.indices.len());
        for value in surface
            .vertices
            .first()
            .map_or([0.; 3], |v| v.position.to_array())
        {
            hasher.write_u32(value.to_bits());
        }
    }
    hasher.finish()
}

/// What light can come from in a map file or a descriptor: its text without comments, without
/// the strength of reflections, which shine on no other surface, without the switches and the
/// circuits' state.
pub(crate) fn source(text: &str) -> String {
    let Ok(mut file) = crate::json::parse::<serde_json::Value>(text) else {
        return text.to_owned();
    };
    if let Some(file) = file.as_object_mut() {
        // Nor do the materials shown in place of others, which are put on when all is lit, and the
        // styles that are not in use; what the one in use adds counts by itself.
        let own = ["reflections", "style", "materials", "styles"];
        for key in own.into_iter().chain(crate::outdoors::KEYS) {
            file.remove(key);
        }
        // Whether a circuit starts lit changes none of its light.
        let circuits = file.get_mut("circuits").and_then(|c| c.as_object_mut());
        for circuit in circuits.into_iter().flat_map(|c| c.values_mut()) {
            circuit.as_object_mut().map(|c| c.remove("on"));
        }
    }
    without_lightless(&mut file);
    file.to_string()
}

/// Takes out what changes no light, however deep: the gloss of looks, and what is a switch.
fn without_lightless(value: &mut serde_json::Value) {
    use serde_json::Value;
    match value {
        Value::Array(items) => items.iter_mut().for_each(without_lightless),
        Value::Object(keys) => {
            keys.remove("switch");
            keys.remove("controls");
            if keys.contains_key("base") {
                keys.remove("gloss");
            }
            keys.values_mut().for_each(without_lightless);
            // A look that only reflected is the material as it is.
            if let (1, Some(Value::String(base))) = (keys.len(), keys.get("base")) {
                *value = Value::String(base.clone());
            }
        }
        _ => {}
    }
}

/// What tells the map's lights apart from another version's (its HDR and plain ones differ).
pub(crate) fn hash_lights(world: &World, hasher: &mut impl Hasher) {
    for light in world.lighting.iter().flat_map(|l| &l.lights) {
        for value in (light.origin.to_array().iter()).chain(&light.intensity.to_array()) {
            hasher.write_u32(value.to_bits());
        }
    }
}

/// The light of every texel of `slots`, in their order, and of the map's that changed.
impl Baked {
    /// Whether anything baked carries `style`.
    fn uses(&self, style: u16) -> bool {
        let rooms = self.volumes.iter().flatten().map(|(_, light)| light);
        let mut cubes = self.models.iter().map(|(_, light)| light).chain(rooms);
        let old = self.old.iter().map(relight::Patch::layers);
        let faces = self.layers.iter().map(Vec::as_slice);
        let mut faces = faces.chain(old).flatten();
        cubes.any(|light| light.styles.iter().any(|(own, _)| *own == style))
            || faces.any(|layer| layer.style == style)
    }
}

fn solve(world: &World, models: &dyn ModelShapes, slots: &[Slot], before: &Before) -> Baked {
    let new: Vec<_> = slots
        .iter()
        .enumerate()
        .map(|(i, s)| (i, s.surface))
        .collect();
    let (lights, sky) = lights::all(world, before.count.1);
    let props = Props::new(world, models);
    let gather = Gather {
        scene: Scene::new(world, (&Shape::of(world), &props), &new),
        slots,
        lights,
        switched: lights::switched(world, before.count.1),
        sky,
        looks: looks(),
    };
    let texels: Vec<(u32, u16, u16)> = (slots.iter().enumerate())
        .flat_map(|(n, slot)| {
            let (w, h) = slot.luxels;
            (0..h).flat_map(move |j| (0..w).map(move |i| (n as u32, i as u16, j as u16)))
        })
        .collect();
    let lit = in_parallel(&texels, |&(n, i, j)| {
        gather.texel(&slots[n as usize], (usize::from(i), usize::from(j)))
    });
    let shines: Vec<Option<f32>> = (slots.iter())
        .map(|slot| scene::shines(&world.surfaces[slot.surface]))
        .collect();
    let shines: Vec<Option<f32>> = texels.iter().map(|t| shines[t.0 as usize]).collect();
    let plain = settle(&lit, &shines);
    let mut light: Vec<Texel> = lit
        .iter()
        .zip(&texels)
        .map(|(texel, &(n, ..))| gather.finish(texel, &slots[n as usize].normals, &plain))
        .collect();
    let solved = gather.solved(&lit, &shines, plain);
    let through = gather.layers(&lit, &texels, &solved);
    for slot in slots {
        let buried = |n: usize| lit[slot.first + n].buried;
        let texels = &mut light[slot.first..][..slot.texels()];
        uncover(texels, slot.luxels, buried, buried);
    }
    let mut numbers = Numbers::of(world);
    let layers = slots.iter().map(|slot| {
        let own = slot.first..slot.first + slot.texels();
        let parts = lit[own.clone()].iter().zip(&through[own]);
        let parts = parts.map(|(l, through)| (!l.buried).then_some(through));
        let mut layers = layers::gathered(parts, slot.luxels, &mut numbers);
        if !layers.is_empty() {
            let light = light[slot.first..][..slot.texels()].to_vec();
            layers.insert(0, Layer { style: 0, light });
        }
        layers
    });
    let layers: Vec<_> = layers.collect();
    let plain = light.iter().zip(&shines);
    let plain: Vec<Vec3> = plain.map(|(t, own)| scene::shown(t[0], *own)).collect();
    let old = relight::changed(
        world,
        (before, &props),
        &gather,
        (&plain, &solved, &mut numbers),
    );
    let models = world.entities[before.count.1..]
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            if !matches!(
                e.class(),
                "prop_dynamic" | "prop_dynamic_override" | crate::format::MODEL_DOOR
            ) || e.get("parentname").is_some()
                || e.get("lightingorigin").is_some()
            {
                return None;
            }
            let light = gather.model(e, (&plain, &solved), &mut numbers);
            light.map(|light| (i, light))
        })
        .collect::<Vec<(usize, ModelAmbient)>>();
    let volumes = gather.volumes(
        &world.ambient_volumes[before.volumes..],
        (&plain, &solved),
        &mut numbers,
    );
    let mut baked = Baked {
        new: light,
        layers,
        old,
        models,
        volumes,
        passages: Vec::new(),
        faint: 0,
    };
    baked.passages = numbers.passages(|style| baked.uses(style));
    baked.faint = numbers.faint(&solved.faint, |style| baked.uses(style));
    baked
}

/// Runs `work` on every item on all cores; the results keep the items' order.
fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let chunk = items.len().div_ceil(cores * 128).max(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut parts = std::thread::scope(|scope| {
        let worker = || {
            let mut done = Vec::new();
            loop {
                let n = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(part) = items.chunks(chunk).nth(n) else {
                    return done;
                };
                done.push((n, part.iter().map(&work).collect::<Vec<R>>()));
            }
        };
        let workers: Vec<_> = (0..cores).map(|_| scope.spawn(worker)).collect();
        let done = workers
            .into_iter()
            .flat_map(|w| w.join().expect("a light worker"));
        done.collect::<Vec<_>>()
    });
    parts.sort_by_key(|(n, _)| *n);
    parts.into_iter().flat_map(|(_, part)| part).collect()
}

/// Evenly spread directions about +z, as many toward it as light counts there: every texel
/// looks the same ways, so that neighbours agree.
fn looks() -> Vec<Vec3> {
    let turn = std::f32::consts::PI * (3. - 5f32.sqrt());
    let look = |n: usize| {
        let out = (n as f32 + 0.5) / LOOKS as f32;
        let (sin, cos) = (n as f32 * turn).sin_cos();
        Vec3::new(out.sqrt() * cos, out.sqrt() * sin, (1. - out).sqrt())
    };
    (0..LOOKS).map(look).collect()
}

struct Gather<'a> {
    scene: Scene<'a>,
    slots: &'a [Slot],
    lights: Vec<Light>,
    /// Those that can be switched, by style; none of their light is in any other's.
    switched: Vec<Light>,
    sky: Vec3,
    looks: Vec<Vec3>,
}

impl<'a> Gather<'a> {
    /// The same in the world as it was before, without the lamps that were added.
    fn before(&self, scene: Scene<'a>) -> Self {
        let old = |lights: &[Light]| lights.iter().filter(|l| !l.added).cloned().collect();
        Self {
            scene,
            slots: self.slots,
            lights: old(&self.lights),
            switched: old(&self.switched),
            sky: self.sky,
            looks: self.looks.clone(),
        }
    }
}

impl Gather<'_> {
    fn model(
        &self,
        e: &modkit_core::Entity,
        from: (&[Vec3], &Solved),
        numbers: &mut Numbers,
    ) -> Option<ModelAmbient> {
        if e.class() == crate::format::MODEL_DOOR {
            // The hinge can be inside the jamb. Each direction of the ambient
            // cube samples the side facing it, just clear of the panel.
            let (panel, yaw) = scene::panel(e)?;
            let rotation = glam::Quat::from_rotation_z(yaw.to_radians());
            let centre = e.origin() + rotation * ((panel.min + panel.max) * 0.5);
            let half = (panel.max - panel.min) * 0.5;
            let across = if half.x <= half.y { Vec3::X } else { Vec3::Y };
            let offset = rotation * across * (half.dot(across) + 0.5);
            let side = |axis: Vec3| centre + offset * axis.dot(offset).signum();
            let (cube, layers) = self.cube(side, from);
            return Some(ModelAmbient {
                cube,
                styles: layers::of_cube(&layers, numbers),
                ..Default::default()
            });
        }
        let number = |key| {
            e.get(key)
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|h| h.is_finite())
                .unwrap_or(0.)
        };
        let yaw = e
            .get("angles")
            .and_then(modkit_core::parse_vec3)
            .unwrap_or_default()
            .y
            .to_radians();
        let offset = glam::Quat::from_rotation_z(yaw) * Vec3::X * number("_lightingforward");
        let start = e.origin() + offset + Vec3::Z * number("_lightingheight");
        let (cube, mut layers) = self.ambient(start, from)?;
        let mut light = ModelAmbient {
            cube,
            suppress_self_illum: e.get("_noselfillum") == Some("1"),
            ..Default::default()
        };
        let span = number("_lightingspan");
        if span > 0. {
            let step = span / 11.;
            let mut peak = 0.;
            let mut levels = [0.; 12];
            for (i, level) in levels.iter_mut().enumerate() {
                let there = if i == 0 {
                    Some((light.cube, layers.clone()))
                } else {
                    self.ambient(start + Vec3::Z * (i as f32 * step), from)
                };
                if let Some((cube, own)) = there {
                    *level = cube.iter().sum::<Vec3>().element_sum();
                    if *level > peak {
                        peak = *level;
                        (light.cube, layers) = (cube, own);
                    }
                }
            }
            if peak > 0. {
                light.profile = Some(VerticalLight {
                    base: start.z,
                    step,
                    levels: levels.map(|l| l / peak),
                });
            }
        }
        light.styles = layers::of_cube(&layers, numbers);
        Some(light)
    }

    /// The light of a texel of a new face.
    fn texel(&self, slot: &Slot, at: (usize, usize)) -> Lit {
        let points = self.open(|by| slot.point(at, by));
        match points.is_empty() {
            true => Lit {
                buried: true,
                ..Lit::default()
            },
            false => Lit {
                switched: self.switched(&points, &slot.normals),
                ..self.gather(&points, &slot.normals)
            },
        }
    }

    /// The points spread over a texel that are not inside something solid, the one nearest to
    /// its middle first. `at` gives the point off the middle by (-0.5 to 0.5 of a texel).
    fn open(&self, at: impl Fn(Vec2) -> Vec3) -> Vec<Vec3> {
        let part = |n: usize| (n as f32 + 0.5) / ACROSS as f32 - 0.5;
        let mut parts: Vec<Vec2> = (0..ACROSS * ACROSS)
            .map(|n| Vec2::new(part(n % ACROSS), part(n / ACROSS)))
            .collect();
        parts.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        let points = parts.into_iter().map(at);
        points.filter(|p| !self.scene.buried(*p)).collect()
    }

    /// A fixture pivot can sit on a wall or the floor. Sample just clear of
    /// that surface, using the same shadow and bounce paths as the room. The layers of light
    /// through doors are by the sides of the cube.
    fn ambient(&self, origin: Vec3, from: (&[Vec3], &Solved)) -> Option<([Vec3; 6], [Parts; 6])> {
        let mut point = origin;
        for axis in CUBE_AXES {
            if self.scene.buried(origin + axis) {
                point -= axis;
            }
        }
        if self.scene.buried(point) {
            return None;
        }
        Some(self.cube(|_| point, from))
    }

    fn cube(
        &self,
        point: impl Fn(Vec3) -> Vec3,
        (plain, solved): (&[Vec3], &Solved),
    ) -> ([Vec3; 6], [Parts; 6]) {
        let mut layers: [Parts; 6] = Default::default();
        let mut cube = [Vec3::ZERO; 6];
        for ((axis, cube), layers) in CUBE_AXES.into_iter().zip(&mut cube).zip(&mut layers) {
            let normals = [axis; 4];
            let points = [point(axis)];
            let lit = self.gather(&points, &normals);
            let light = self.finish(&lit, &normals, plain);
            *layers = self.through(&lit, &normals, solved, &light);
            layers.extend(self.switched(&points, &normals));
            *cube = light[0];
        }
        (cube, layers)
    }

    /// The light of a texel with these points.
    fn gather(&self, points: &[Vec3], normals: &Normals) -> Lit {
        self.gather_by(points, normals, &ALL)
    }

    /// The same of nothing but the rays that count, each with how far it goes.
    fn gather_by(&self, points: &[Vec3], normals: &Normals, counts: &Counts) -> Lit {
        let mut settled = Texel::default();
        let mut through = Vec::new();
        for light in &self.lights {
            let lamp = |ray, limit| (counts.lamp)(light, ray, limit);
            let (arrives, more) = shine_by(light, &self.scene, (points, normals), &lamp);
            for (sum, light) in settled.iter_mut().zip(arrives) {
                *sum += light;
            }
            more.into_iter()
                .for_each(|(open, light)| part(&mut through, open, light));
        }
        let mut open = Vec::new();
        let mut crossings = Vec::new();
        let weights = self.weights(normals);
        for (n, look) in self.looks.iter().enumerate() {
            let ray = (points[0], out(normals[0], *look));
            if !(counts.look)(ray) {
                continue;
            }
            let (handed, door) = self.handed(&self.scene, ray, Open::NO);
            if handed.light != Vec3::ZERO {
                add(&mut settled, handed.light, &weights, *look);
            }
            open.extend((handed.open).map(|(texel, reflects)| (n as u16, texel, reflects)));
            for (doors, light) in &handed.known {
                let mut own = Texel::default();
                add(&mut own, *light, &weights, *look);
                part(&mut through, *doors, own);
            }
            crossings.extend(door.map(|door| {
                let past = |open| self.handed(&self.scene, ray, open);
                Crossing::new(n, handed, door, past)
            }));
        }
        Lit {
            settled,
            open,
            through,
            crossings,
            ..Lit::default()
        }
    }

    /// What comes along a look with these doors open, and the closed one it ends at.
    fn handed(&self, scene: &Scene, ray: (Vec3, Vec3), open: Open) -> (Handed, Option<u16>) {
        let (seen, through, door) = scene.look(ray, open);
        let mut known = Vec::new();
        let (light, open) = match seen {
            Seen::Sky => (self.sky, None),
            Seen::Dark => (Vec3::ZERO, None),
            Seen::Face(face, p) => match face.glow {
                Glow::Map { .. } => {
                    known = scene.passed(face, p);
                    (scene.baked(face, p) * face.reflects, None)
                }
                Glow::New { slot } => {
                    let texel = self.slots[slot].texel_at(p) as u32;
                    (Vec3::ZERO, Some((texel, face.reflects)))
                }
            },
        };
        let light = light + through;
        (Handed { light, open, known }, door)
    }

    /// For each of a face's normals, one over all its looks' weights.
    fn weights(&self, normals: &Normals) -> Weights {
        let local = normals.map(|n| into(normals[0], n));
        let all = local.map(|n| self.looks.iter().map(|l| weight(*l, n)).sum::<f32>());
        Weights {
            normals: local,
            scale: all.map(|sum| 1. / sum.max(1e-6)),
        }
    }

    /// The texel's whole light, once the new faces' is settled.
    fn finish(&self, lit: &Lit, normals: &Normals, plain: &[Vec3]) -> Texel {
        level(self.whole(lit, normals, plain))
    }

    fn whole(&self, lit: &Lit, normals: &Normals, plain: &[Vec3]) -> Texel {
        let mut light = lit.settled;
        let weights = self.weights(normals);
        for &(look, texel, reflects) in &lit.open {
            let handed = plain[texel as usize] * reflects;
            add(&mut light, handed, &weights, self.looks[usize::from(look)]);
        }
        light
    }

    /// The layers of every new texel: of switched lamps, and of all light through doors.
    fn layers(&self, lit: &[Lit], texels: &[(u32, u16, u16)], solved: &Solved) -> Vec<Parts> {
        let all: Vec<_> = lit.iter().zip(texels).collect();
        in_parallel(&all, |(lit, (n, ..))| {
            self.layers_of(lit, &self.slots[*n as usize].normals, solved)
        })
    }

    fn layers_of(&self, lit: &Lit, normals: &Normals, solved: &Solved) -> Parts {
        let mut parts = lit.switched.clone();
        if !solved.open.is_empty() && !lit.buried {
            let shut = self.whole(lit, normals, &solved.shut);
            parts.extend(self.through(lit, normals, solved, &shut));
        }
        parts
    }
}

/// Has the three directions together come to the plain light.
fn level(light: Texel) -> Texel {
    let mean = (light[1] + light[2] + light[3]) / 3.;
    let level = Vec3::from_array([0, 1, 2].map(|c| match mean[c] > 0. {
        true => light[0][c] / mean[c],
        false => 0.,
    }));
    [
        light[0],
        light[1] * level,
        light[2] * level,
        light[3] * level,
    ]
}

/// Adds to the light that comes with these doors open.
fn part(parts: &mut Vec<(Open, Texel)>, open: Open, light: Texel) {
    match parts.iter_mut().find(|(o, _)| *o == open) {
        Some((_, sum)) => sum.iter_mut().zip(light).for_each(|(sum, l)| *sum += l),
        None => parts.push((open, light)),
    }
}

struct Handed {
    light: Vec3,
    /// What more it is with doors open, of a face of the map with layers for that.
    known: Vec<(Open, Vec3)>,
    /// And that of a new face: its texel and reflectivity.
    open: Option<(u32, Vec3)>,
}

/// Light straight from one light, averaged over a texel's points: with every door closed, and what
/// more comes with some open.
fn shine(
    light: &Light,
    scene: &Scene,
    points: &[Vec3],
    normals: &Normals,
) -> (Texel, Vec<(Open, Texel)>) {
    shine_by(light, scene, (points, normals), &|_, _| true)
}

type Ray = (Vec3, Vec3);

/// Which rays, from a point along a way, count: those to a lamp, of a length, and the looks.
struct Counts<'a> {
    lamp: &'a dyn Fn(&Light, Ray, f32) -> bool,
    look: &'a dyn Fn(Ray) -> bool,
}

const ALL: Counts = Counts {
    lamp: &|_, _, _| true,
    look: &|_| true,
};

fn shine_by(
    light: &Light,
    scene: &Scene,
    (points, normals): (&[Vec3], &Normals),
    counts: &dyn Fn(Ray, f32) -> bool,
) -> (Texel, Vec<(Open, Texel)>) {
    let (mut shut, mut through) = (Texel::default(), Vec::new());
    for (n, &p) in points.iter().enumerate() {
        let spread = ((n as f32 + 0.5) / points.len() as f32, n as f32 * 0.618_034);
        let Some(ray) = light.arrive(p, spread) else {
            continue;
        };
        // As the compiler, nothing from behind the face, whatever its material's bumps.
        if ray.toward.dot(normals[0]) <= 0. {
            continue;
        }
        let far = ray.source.map_or(f32::INFINITY, |s| s.distance(p));
        if !counts((p, ray.toward), far) {
            continue;
        }
        let arrives = match ray.source {
            Some(source) => scene.clear(p, source),
            None => scene.sees_sky(p, ray.toward),
        };
        let Some(open) = arrives else {
            continue;
        };
        let light = normals.map(|normal| ray.color * ray.toward.dot(normal).max(0.));
        match open == Open::NO {
            true => shut.iter_mut().zip(light).for_each(|(sum, l)| *sum += l),
            false => part(&mut through, open, light),
        }
    }
    let mean = |sum: Texel| sum.map(|light| light / points.len() as f32);
    let through = through.into_iter().map(|(open, sum)| (open, mean(sum)));
    (mean(shut), through.collect())
}

#[derive(Clone, Copy)]
struct Weights {
    normals: [Vec3; 4],
    scale: [f32; 4],
}

/// How much a look counts for a normal, given that looks crowd toward +z.
fn weight(look: Vec3, normal: Vec3) -> f32 {
    look.dot(normal).max(0.) / look.z
}

fn add(sum: &mut Texel, light: Vec3, weights: &Weights, look: Vec3) {
    for (n, sum) in sum.iter_mut().enumerate() {
        *sum += light * weight(look, weights.normals[n]) * weights.scale[n];
    }
}

/// A direction about +z turned about a normal, and back.
fn out(normal: Vec3, look: Vec3) -> Vec3 {
    let (a, b) = normal.any_orthonormal_pair();
    a * look.x + b * look.y + normal * look.z
}
fn into(normal: Vec3, way: Vec3) -> Vec3 {
    let (a, b) = normal.any_orthonormal_pair();
    Vec3::new(way.dot(a), way.dot(b), way.dot(normal))
}

/// Passes light between the new faces until it no longer changes; `shines` is the light each
/// texel has of its own.
fn settle(lit: &[Lit], shines: &[Option<f32>]) -> Vec<Vec3> {
    let all: Vec<_> = lit.iter().zip(shines).collect();
    let mut light: Vec<Vec3> = all
        .iter()
        .map(|(t, s)| scene::shown(t.settled[0], **s))
        .collect();
    for _ in 0..BOUNCES {
        let pass = |(t, own): &(&Lit, &Option<f32>)| {
            let handed = t.open.iter().map(|(_, from, r)| light[*from as usize] * *r);
            let falls = t.settled[0] + handed.sum::<Vec3>() / LOOKS as f32;
            scene::shown(falls, **own)
        };
        let next = in_parallel(&all, pass);
        let change = next
            .iter()
            .zip(&light)
            .map(|(a, b)| (*a - *b).abs().max_element());
        let change = change.fold(0., f32::max);
        light = next;
        if change < SETTLED {
            break;
        }
    }
    light
}

/// Gives the `hidden` ones of a face's texels the light of the nearest one that is not `buried`
/// in something solid, so that no dark shows at the edge between them.
fn uncover(
    light: &mut [Texel],
    (w, h): (usize, usize),
    buried: impl Fn(usize) -> bool,
    hidden: impl Fn(usize) -> bool,
) {
    if !(0..w * h).any(&hidden) {
        return;
    }
    let open: Vec<_> = (0..w * h)
        .filter(|&n| !buried(n))
        .map(|n| (n % w, n / w))
        .collect();
    for n in (0..w * h).filter(|&n| hidden(n)) {
        let far = |&(x, y): &(usize, usize)| x.abs_diff(n % w).pow(2) + y.abs_diff(n / w).pow(2);
        if let Some(&(x, y)) = open.iter().min_by_key(|at| far(at)) {
            light[n] = light[y * w + x];
        }
    }
}
