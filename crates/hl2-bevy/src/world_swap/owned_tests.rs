//! A swap on the owned station map against a load of the same version.

use super::build::{self, Input};
use super::triangles::Triangles;
use crate::assets::loading::{LoadInput, LoadMode, load};
use crate::assets::{LoadedMap, envmap_select::Reflection, work::Cancellation};
use crate::gameplay::Gameplay;
use crate::gameplay::world_swap::Extended;
use glam::Vec3;
use hl2_simulation::physics::Physics;
use modkit_core::movement::CollisionWorld;
use modkit_core::{
    Brush, BrushModel, Entity, Lightmap, OpenedRegion, Surface, World,
    world_extension::{ModelShapes, WorldExtension},
};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

const GAME: &str = "hl2";
const MAP: &str = "d1_trainstation_02";

/// The version that takes a door out of the map and sets how a material reflects.
const WITHOUT_DOOR: usize = 3;
/// The version that shows every use of a brush entity's material with another one, and the one
/// that takes that entity out.
const PAINTED: usize = 4;
const WITHOUT_BRUSH: usize = 5;
/// The version with another sky, sun and fog, and shadows that fall elsewhere.
const OUTDOORS: usize = 6;
const PAINT: &str = "brick/brickwall031b";

/// An extension with a little of everything, in one of its versions.
struct Fake(usize);

impl Fake {
    fn entity(world: &mut World, pairs: &[(&str, &str)], size: f32) {
        let own = pairs.iter().map(|&(k, v)| (k.to_owned(), v.to_owned()));
        let mut entity = Entity {
            properties: own.collect(),
        };
        if size > 0. {
            let id = world.brush_models.iter().map(|m| m.id + 1).max().unwrap();
            let (mins, maxs) = (Vec3::ZERO, Vec3::splat(size));
            let face = world.surfaces.iter().find(|s| s.lightmap.is_some());
            let mut face = face.unwrap().clone();
            face.vertices.iter_mut().for_each(|v| v.position *= size);
            world.brush_models.push(BrushModel {
                id,
                surfaces: vec![face],
                brushes: vec![Brush::cuboid(mins, maxs, 1)],
                mins,
                maxs,
            });
            let model = ("model".into(), format!("*{id}"));
            entity.properties.push(model);
        }
        world.entities.push(entity);
    }

    /// Faces of the map that move by `by` and take a page of their own.
    fn move_faces(world: &mut World, every: usize, by: Vec3) {
        let page = world.lightmaps.len();
        world.lightmaps.push(Lightmap {
            width: 4,
            height: 4,
            rgba: vec![every as u16; 64],
            bump: None,
        });
        let count = world.surfaces.len();
        for i in (0..count).step_by(every) {
            let mut moved: Surface = world.surfaces[i].clone();
            world.surfaces[i].indices.clear();
            moved.vertices.iter_mut().for_each(|v| v.position += by);
            moved.lightmap = Some(page);
            world.surfaces.push(moved);
        }
        for i in (0..world.overlays.len()).step_by(every) {
            let mut lit = world.overlays[i].clone();
            if lit.indices.is_empty() {
                continue;
            }
            lit.indices.truncate(3);
            lit.lightmap = Some(page);
            world.overlays[i].indices.drain(..3);
            world.overlays.push(lit);
        }
    }
}

impl WorldExtension for Fake {
    fn id(&self) -> &str {
        "fake"
    }
    fn extend(&self, _: &str, _: &str, world: &mut World, _: &dyn ModelShapes) -> usize {
        let version = self.0;
        if version == 0 {
            return 0;
        }
        if version == WITHOUT_DOOR {
            let door = world.entities.iter_mut();
            let mut door = door.filter(|e| e.class().starts_with("func_door"));
            let door = door.next().unwrap();
            door.properties = vec![("classname".into(), "info_null".into())];
            let wall = world.surfaces[0].material.clone();
            world.reflections.insert(wall, 0.5);
            return 1;
        }
        if version == PAINTED {
            let (_, from) = shown_brush(world);
            let models = world.brush_models.iter_mut().flat_map(|m| &mut m.surfaces);
            let faces = world.surfaces.iter_mut().chain(models);
            for surface in faces.filter(|s| s.material == from) {
                surface.material = PAINT.into();
            }
            return 1;
        }
        if version == WITHOUT_BRUSH {
            let (own, _) = shown_brush(world);
            world.entities[own].properties = vec![("classname".into(), "info_null".into())];
            return 1;
        }
        if version == OUTDOORS {
            for (class, key, value) in [
                ("worldspawn", "skyname", "sky_day03_06"),
                ("env_sun", "pitch", "-60"),
                ("env_sun", "size", "20"),
                ("env_fog_controller", "fogend", "3000"),
                ("sky_camera", "fogcolor", "10 20 30"),
                ("shadow_control", "angles", "80 20 0"),
            ] {
                let own = world.entities.iter_mut().find(|e| e.class() == class);
                let own = &mut own.unwrap().properties;
                own.iter_mut().find(|(k, _)| k == key).unwrap().1 = value.into();
            }
            let sun = [("classname", "env_sun"), ("use_angles", "1")];
            Self::entity(world, &sun, 0.);
            Self::entity(world, &[("classname", "env_fog_controller")], 0.);
            return 1;
        }
        // Both versions make the first change, each its own second one.
        Self::move_faces(world, 101, Vec3::Z * 8.);
        Self::move_faces(world, 37 + version, Vec3::X * 8.);
        let low = Vec3::new(-2900., -1100., version as f32 * 64.);
        world.brushes[version * 5] = Brush::cuboid(low, low + 8., 1);
        let side = world.brush_side_materials[0][0].clone();
        for x in 0..version * 2 {
            let low = Vec3::new(-2900. + x as f32 * 40., -1200., 0.);
            world.brushes.push(Brush::cuboid(low, low + 32., 1));
            world.brush_side_materials.push(vec![side.clone(); 6]);
        }
        world.opened.push(OpenedRegion {
            min: low,
            max: low + 32.,
            anchor: low,
        });
        for prop in [3, 10 + version] {
            world.removed_static_props.insert(prop);
        }
        let at = format!("-2900 -1150 {}", version * 8);
        let door = [("classname", "func_door"), ("targetname", "fake_door")];
        Self::entity(world, &door, 16. * version as f32);
        let glass = [
            ("classname", "func_breakable"),
            ("parentname", "fake_door"),
            ("material", "0"),
        ];
        Self::entity(world, &glass, 12.);
        let crate_model = "models/props_junk/wood_crate001a.mdl";
        let prop = [("classname", "prop_dynamic"), ("model", crate_model)];
        Self::entity(world, &[prop[0], prop[1], ("origin", &at)], 0.);
        Self::entity(world, &[prop[0], prop[1], ("origin", "-2900 -1000 40")], 0.);
        1
    }
}

/// The first brush entity of the map with faces, and what it shows.
fn shown_brush(world: &World) -> (usize, String) {
    let mut own =
        (0..world.entities.len()).filter(|id| world.entities[*id].class() == "func_brush");
    let shown = own.find_map(|id| {
        let model = crate::rendering::brush_model(world, id)?;
        Some((id, model.surfaces.first()?.material.clone()))
    });
    shown.unwrap()
}

fn loaded(root: &Path, version: usize) -> LoadedMap {
    let config = hl2_ui::config::Config::load_or_default();
    let progress = hl2_ui::gameui::loading::ProgressReport::default();
    let input = LoadInput {
        root,
        game: GAME,
        map: MAP,
        canvas: source_ui::canvas::Canvas::default(),
        new_game: true,
        config: &config,
        progress: &progress,
    };
    let mode = LoadMode {
        world_extensions: vec![Arc::new(Fake(version))],
        ..Default::default()
    };
    load(input, mode).unwrap()
}

/// The live map a load left: its game, physics and what the extension made.
struct Live {
    game: Gameplay,
    physics: Physics,
    extended: Extended,
    vfs: Arc<source_assets::vpk::Vfs>,
    version: usize,
    known: BTreeMap<String, Reflection>,
}

impl Live {
    fn new(mut map: LoadedMap, version: usize) -> Self {
        let extended = Extended::at_load(&map);
        map.world = Default::default();
        let known = map.materials.iter();
        Self {
            known: known.map(|(n, m)| (n.clone(), Reflection::of(m))).collect(),
            game: map.gameplay,
            physics: map.physics.take().unwrap(),
            extended,
            vfs: map.vfs,
            version,
        }
    }

    fn swap(&mut self, version: usize) -> crate::gameplay::Swapped {
        let versions = [self.version, version];
        let video = hl2_ui::config::Config::load_or_default().video;
        let input = Input {
            vfs: self.vfs.clone(),
            name: (GAME.into(), MAP.into()),
            versions: versions.map(|v| vec![Arc::new(Fake(v)) as Arc<dyn WorldExtension>]),
            pages: self.extended.pages.clone(),
            live_pages: self.game.world.lightmaps.len(),
            overlays: self.game.world.overlays.clone(),
            entities: self.extended.entities.clone(),
            lost: self.game.scene.killed().collect(),
            npcs: Default::default(),
            root_lod: video.root_lod(),
            quality: (video.picmip(), video.hdr.is_hdr(), true),
            sun: true,
            known: self.known.keys().cloned().collect(),
            waves: Default::default(),
            audio: Default::default(),
            ladder_cues: Default::default(),
        };
        let started = std::time::Instant::now();
        let mut new = build::prepare(&input, &Cancellation::default()).unwrap();
        let prepared = started.elapsed();
        let started = std::time::Instant::now();
        let swap = (self.game).install_swap(&mut new, &mut self.extended, &mut self.physics);
        let (swapped, _) = swap.unwrap();
        new.outdoors.tell(&mut self.game);
        let retuned = new.retuned.keys().map(|name| (name.clone(), true));
        self.game.follow_reflections(retuned.collect());
        self.known.append(&mut new.retuned);
        eprintln!(
            "version {} to {version}: {swapped:?}, worker {prepared:.0?}, install {:.1?}",
            self.version,
            started.elapsed()
        );
        self.version = version;
        swapped
    }

    /// Its extension pages are numbered as they came in; a load numbers them from the map's.
    fn renumbered(&self, base: usize, surface: &Surface) -> Surface {
        let mut surface = surface.clone();
        let own = self.extended.pages.as_deref().unwrap_or_default();
        let place = |page| own.iter().position(|p| *p == page).map(|i| base + i);
        surface.lightmap = surface.lightmap.map(|page| place(page).unwrap_or(page));
        surface
    }

    fn check_faces(
        &self,
        live: &[Surface],
        fresh: &[Surface],
        base: usize,
        layers: Option<&Extended>,
    ) {
        let draws = fresh
            .iter()
            .enumerate()
            .map(|(i, surface)| (surface, layers.and_then(|e| e.layer(i))));
        let mut left = Triangles::of_layers(draws);
        for (i, surface) in live.iter().enumerate() {
            let surface = self.renumbered(base, surface);
            let layer = layers.and_then(|_| self.extended.layer(i));
            let rest = left
                .take_layer(&surface, layer)
                .map_or(surface.indices.len(), |r| r.indices.len());
            assert_eq!(
                rest, 0,
                "faces of {} a load does not give",
                surface.material
            );
        }
        assert_eq!(left.count(), 0, "faces only the load gives");
    }

    fn check(&self, fresh: &Live, base: usize) {
        let (world, other) = (&self.game.world, &fresh.game.world);
        self.check_faces(
            &world.surfaces,
            &other.surfaces,
            base,
            Some(&fresh.extended),
        );
        self.check_faces(&world.overlays, &other.overlays, base, None);
        assert_eq!(
            world.brushes.len().max(other.brushes.len()),
            other.brushes.len()
        );
        assert!((0..other.brushes.len()).all(|i| super::unchanged(world, other, i)));
        assert_eq!(world.opened, other.opened);
        let props = |w: &World| {
            let props = w.model_instances.iter();
            let props = props.filter(|i| i.entity.is_none() && !i.model.is_empty());
            let mut props: Vec<String> = props.map(|i| format!("{i:?}")).collect();
            props.sort();
            props
        };
        assert_eq!(props(world), props(other));
        assert_eq!(entities(&self.game), entities(&fresh.game));
        let from = Vec3::new(-2850., -1120., 60.);
        let mut hits = 0;
        for i in 0..4000 {
            let turn = i as f32 * 2.399_963;
            let z = 1. - (i as f32 + 0.5) / 2000.;
            let flat = (1. - z * z).sqrt();
            let to = from + Vec3::new(turn.cos() * flat, turn.sin() * flat, z) * 1500.;
            let hit = |p: &Physics| p.projectile_ray(from, to, &[]).map(|h| h.position);
            let [a, b] = [hit(&self.physics), hit(&fresh.physics)];
            let near = a.zip(b).is_some_and(|(a, b)| a.distance(b) < 0.05);
            assert!(near || a == b, "ray to {to}: {a:?}, a load gives {b:?}");
            let [a, b] = [&self.physics, &fresh.physics].map(|p| {
                p.trace_hull(from, to, Vec3::splat(-8.), Vec3::splat(8.))
                    .fraction
            });
            assert!((a - b).abs() < 1e-4, "hull to {to}: {a}, a load gives {b}");
            hits += usize::from(a < 1.);
        }
        assert!(hits > 1000, "{hits} of 4000 rays hit");
    }
}

/// Live entities by what they are, where they stand and whom they follow.
fn entities(game: &Gameplay) -> Vec<String> {
    let states = game.scene.states.iter().enumerate();
    let live = states.filter(|(_, state)| !state.killed);
    // Taken out by a swap; a load leaves it, with nothing to it.
    let live = live.filter(|(id, _)| game.world.entities[*id].class() != "info_null");
    let mut live: Vec<String> = live
        .map(|(id, state)| {
            let entity = &game.world.entities[id];
            let parent = state.parent.as_ref();
            let parent = parent.map(|p| game.world.entities[p.entity].get("targetname"));
            let own = entity.properties.iter().filter(|(k, _)| k != "model");
            let own: Vec<_> = own.collect();
            format!("{own:?} at {} on {parent:?}", state.origin)
        })
        .collect();
    live.sort();
    live
}

/// Swapped in, over another version, or out, an extension leaves the faces, collision,
/// entities and static props a load gives; the same version again touches nothing.
#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn a_swap_leaves_what_a_load_gives() {
    let root = source_assets::install::discover().unwrap();
    let fresh: Vec<Live> = std::thread::scope(|scope| {
        let loads = [0, 1, 2].map(|v| {
            let root = &root;
            scope.spawn(move || Live::new(loaded(root, v), v))
        });
        loads.map(|l| l.join().unwrap()).into()
    });
    let base = fresh[0].game.world.lightmaps.len();
    let mut live = Live::new(loaded(&root, 0), 0);
    let first = live.swap(1);
    assert_eq!((first.entities, first.props), ([4, 0, 0], [0, 2]));
    live.check(&fresh[1], base);
    let count = live.game.world.entities.len();
    let again = live.swap(1);
    assert_eq!((again.surfaces, again.brushes), (0, 0));
    assert_eq!((again.entities, again.props), ([0, 0, 4], [0, 0]));
    assert_eq!(live.game.world.entities.len(), count);
    // Glass broken in play comes back, on the door that stayed.
    let glass = live.extended.entities.as_ref().unwrap()[1];
    live.game.scene.remove_now(glass);
    assert_eq!(live.swap(1).entities, [1, 1, 3]);
    live.check(&fresh[1], base);
    // The second crate stays; the door's glass goes with it though it is the same.
    assert_eq!(live.swap(2).entities, [3, 3, 1]);
    live.check(&fresh[2], base);
    live.swap(0);
    live.check(&fresh[0], base);
    // Over a map loaded with the extension.
    let mut live = Live::new(loaded(&root, 2), 2);
    live.swap(1);
    live.check(&fresh[1], base);
}

/// The first swap of a map loaded as it is takes a door out, as a load does; others bring it
/// back and take it out again, over a map loaded without it too.
#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn a_door_of_the_map_goes_and_comes_back_without_a_load() {
    let root = source_assets::install::discover().unwrap();
    let [mut live, mut fresh, whole] = std::thread::scope(|scope| {
        let loads = [0, WITHOUT_DOOR, 0].map(|v| {
            let root = &root;
            scope.spawn(move || Live::new(loaded(root, v), v))
        });
        loads.map(|l| l.join().unwrap())
    });
    let base = live.game.world.lightmaps.len();
    assert_eq!(live.swap(WITHOUT_DOOR).entities, [0, 1, 0]);
    live.check(&fresh, base);
    let world = [&live, &fresh].map(|l| &l.game.world);
    assert_eq!(world[0].reflections, world[1].reflections);
    let (wall, _) = world[0].reflections.first_key_value().unwrap();
    assert_eq!(live.known[wall], fresh.known[wall]);
    let probes = world.map(|w| {
        let probes = w.surface_cubemap_probes.iter();
        let probes = probes.filter(|(i, _)| w.surfaces[**i].material == *wall);
        probes.map(|(i, at)| (*i, *at)).collect::<Vec<_>>()
    });
    assert!(!probes[0].is_empty());
    assert_eq!(probes[0], probes[1]);
    assert_eq!(live.swap(WITHOUT_DOOR).entities, [0, 0, 0], "gone once");
    let mut own = whole.game.world.entities.iter();
    let own = own.position(|e| e.class().starts_with("func_door"));
    let own = own.unwrap();
    let from = whole.game.scene.states[own].origin + Vec3::Y * 50.;
    // Where the door's own collider, on the entity that stands for it, is nearest to a point.
    let solid = |l: &Live| {
        let id = l.extended.returned.get(&own).unwrap_or(&own);
        l.physics.entity_closest_point(*id, from)
    };
    assert!(solid(&whole).is_some() && solid(&fresh).is_none());
    for _ in 0..2 {
        assert_eq!(live.swap(0).entities, [1, 0, 0]);
        assert_eq!(solid(&live), solid(&whole));
        live.check(&whole, base);
        assert_eq!(live.swap(WITHOUT_DOOR).entities, [0, 1, 0]);
        assert_eq!(solid(&live), None);
        live.check(&fresh, base);
    }
    assert_eq!(fresh.swap(0).entities, [1, 0, 0]);
    fresh.check(&whole, base);
    assert_eq!(solid(&fresh), solid(&whole));
    let door = *fresh.extended.returned.values().next().unwrap();
    let door = &fresh.game.scene.states[door];
    let own = &whole.game.scene.states[own];
    assert_eq!((door.killed, door.collides()), (false, own.collides()));
}

/// Another material on faces and brush entities of the map is what a load gives, and goes again.
#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn brush_entities_of_the_map_are_painted_without_a_load() {
    let root = source_assets::install::discover().unwrap();
    let [mut live, painted, whole, mut without] = std::thread::scope(|scope| {
        let loads = [0, PAINTED, 0, WITHOUT_BRUSH].map(|v| {
            let root = &root;
            scope.spawn(move || Live::new(loaded(root, v), v))
        });
        loads.map(|l| l.join().unwrap())
    });
    let base = live.game.world.lightmaps.len();
    let models = |l: &Live| {
        let models = l.game.world.brush_models.iter();
        let models = models.map(|m| format!("{} {:?}", m.id, m.surfaces));
        models.collect::<Vec<_>>()
    };
    assert_ne!(models(&painted), models(&whole));
    let swapped = live.swap(PAINTED);
    assert!(swapped.repainted > 0 && swapped.entities == [0, 0, 0]);
    assert_eq!(live.game.brush_reshapes.len(), swapped.repainted);
    live.check(&painted, base);
    assert!(models(&live) == models(&painted));
    live.swap(0);
    live.check(&whole, base);
    assert!(models(&live) == models(&whole));
    // One that came back shows it too, also one the load left out.
    live.swap(WITHOUT_BRUSH);
    for live in [&mut live, &mut without] {
        live.swap(0);
        live.swap(PAINTED);
        let own = *live.extended.returned.values().next().unwrap();
        let own = crate::rendering::brush_model(&live.game.world, own).unwrap();
        assert!(own.surfaces.iter().any(|s| s.material == PAINT));
    }
}

/// A material read for a swap says what the load would have to build for it, so the swap is
/// refused (`built_at_load`).
#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn water_is_told_when_its_material_is_read_late() {
    let root = source_assets::install::discover().unwrap();
    let vfs = loaded(&root, 0).vfs;
    let late = |name| crate::runtime_materials::load(&vfs, name, (0, false, false)).material;
    assert!(late("nature/water_canals03").water.is_some());
    assert!(late("brick/brickwall031b").water.is_none());
}

/// The sky, sun, fog and shadows of a changed map are what a load gives, and go again.
#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn the_outdoors_change_without_a_load() {
    let root = source_assets::install::discover().unwrap();
    let [mut live, other, whole] = std::thread::scope(|scope| {
        let loads = [0, OUTDOORS, 0].map(|v| {
            let root = &root;
            scope.spawn(move || Live::new(loaded(root, v), v))
        });
        loads.map(|l| l.join().unwrap())
    });
    let base = live.game.world.lightmaps.len();
    // Entities that came with the map have other places than those that come late.
    let suns = |l: &Live| {
        let suns = format!("{:?}", l.game.scene.suns);
        let own = suns
            .split("Sun { ")
            .map(|s| s.split_once(',').map(|(_, own)| own.to_owned()));
        own.collect::<Vec<_>>()
    };
    let fog = |l: &Live| {
        let fog = &l.game.scene.fog;
        let samples = (
            fog.world_sample(Vec3::X, 0., true),
            fog.sky_sample(Vec3::X, true),
        );
        (fog.controllers.len(), samples)
    };
    let shadows = |l: &Live| hl2_simulation::shadows::ShadowControl::from_world(&l.game.world);
    let same = |a: &Live, b: &Live| {
        a.check(b, base);
        assert_eq!((suns(a), fog(a), shadows(a)), (suns(b), fog(b), shadows(b)));
    };
    assert_ne!(
        (suns(&whole), shadows(&whole)),
        (suns(&other), shadows(&other))
    );
    assert_ne!(fog(&whole), fog(&other));
    for _ in 0..2 {
        assert_eq!(live.swap(OUTDOORS).entities, [2, 0, 0]);
        same(&live, &other);
        assert_eq!(live.swap(OUTDOORS).entities, [0, 0, 2]);
        assert_eq!(live.swap(0).entities, [0, 2, 0]);
        same(&live, &whole);
    }
}
