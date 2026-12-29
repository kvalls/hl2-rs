//! The worker's part of a swap: the map as an extension left it and as it would leave it now,
//! both built by the load's own steps, and the difference between them.
use super::entities::{
    Added, Lineup, NpcKind, line_up, live_brush_class, live_class, live_goal_class, load_decal,
    refused,
};
use super::outdoors::{self, Outdoors};
use super::ropes;
use super::triangles::Triangles;
use crate::assets::{
    DecalLayer,
    envmap_select::{Reflection, set_strength, strength_of},
    late_models::{Gibs, finish_models, model_materials},
    loading::extend_world,
    work::Cancellation,
};
use crate::audio::{late::PreparedLateAudio, preparation, reuse::AudioReuse};
use crate::gameplay::world_swap::brush_model_id;
use crate::rendering::portal_windows::PortalWindows;
use crate::runtime_materials::{self, Loaded};
use anyhow::{Context, Result, bail};
use modkit_core::{
    Brush, BrushModel, BrushSet, Entity, Lightmap, ModelInstance, Surface, World,
    world_extension::WorldExtension,
};
use source_assets::{bsp::Bsp, vpk::Vfs};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(super) type Extensions = Vec<Arc<dyn WorldExtension>>;

/// What the worker needs of the running map.
pub(super) struct Input {
    pub(super) vfs: Arc<Vfs>,
    /// Game folder and map.
    pub(super) name: (String, String),
    /// The extensions as the running map has them, and as it should.
    pub(super) versions: [Extensions; 2],
    /// The live number of each lightmap page the extensions added; `None` after a load, which
    /// keeps the order they came in.
    pub(super) pages: Option<Vec<usize>>,
    pub(super) live_pages: usize,
    /// The live ids of the extensions' entities, as `pages`.
    pub(super) entities: Option<Vec<usize>>,
    /// The live overlays: a swap leaves those of the new version, whatever is there.
    pub(super) overlays: Vec<Surface>,
    /// Live entities destroyed in play that should come back.
    pub(super) lost: BTreeSet<usize>,
    pub(super) root_lod: usize,
    pub(super) quality: (i32, bool, bool),
    /// Whether the map was loaded with a sun: what hides one is only read then.
    pub(super) sun: bool,
    /// Materials already in.
    pub(super) known: BTreeSet<String>,
    /// The NPCs on the running map that others can be copied from.
    pub(super) npcs: BTreeSet<NpcKind>,
    pub(super) waves: BTreeSet<String>,
    pub(super) audio: Arc<AudioReuse>,
    pub(super) ladder_cues: BTreeSet<String>,
}

/// Triangles to add, under one surface key.
pub(crate) struct NewFaces {
    pub(crate) surface: Surface,
    /// Where the cubemap a static prop's faces reflect was built.
    pub(crate) probe: Option<glam::Vec3>,
    pub(crate) layer: Option<DecalLayer>,
}

/// The difference, in the live map's numbering, and the new version's own data.
pub(crate) struct Prepared {
    /// The new version's brushes, openings and provenance, and the tables of models it needs;
    /// its surfaces, entities and lightmaps are in the fields below.
    pub(crate) world: World,
    pub(crate) brushes: BrushSet,
    pub(crate) removed: Triangles,
    pub(crate) added: Vec<NewFaces>,
    /// The live overlays that change, by their places; those past the last are new.
    pub(crate) overlays: Vec<(usize, Surface)>,
    /// The map's own lightmap pages and entities.
    pub(crate) base_pages: usize,
    pub(crate) base_entities: usize,
    /// The live number of each page the extensions add now; the new ones follow the last.
    pub(crate) pages: Vec<usize>,
    pub(crate) new_pages: Vec<Lightmap>,
    /// Classes of the entities before, to check the live ones by.
    pub(crate) before: Vec<String>,
    pub(crate) entities: Vec<Added>,
    pub(crate) lineup: Lineup,
    /// The map's own entities that go.
    pub(crate) emptied: Vec<usize>,
    /// Those that were gone and come back, by their places in the map.
    pub(crate) returning: Vec<(usize, Added)>,
    /// The map's own brush models that show other materials, with those of their surfaces.
    pub(crate) repainted: Repainted,
    /// The map's own sky, sun, fog and shadows.
    pub(crate) outdoors: Outdoors,
    pub(super) ropes: Option<crate::rendering::ropes::PreparedRopes>,
    /// How the materials reflect whose strength changed.
    pub(crate) retuned: BTreeMap<String, Reflection>,
    /// Static props: those that go, and those that come.
    pub(crate) props: [Vec<ModelInstance>; 2],
    pub(crate) materials: BTreeMap<String, Loaded>,
    pub(crate) gibs: Gibs,
    pub(crate) audio: PreparedLateAudio,
}

/// The map's own counts, before any extension.
struct Base {
    entities: usize,
    models: usize,
    pages: usize,
}

/// One version of the map, with what the extensions added taken apart.
struct Version {
    world: World,
    layered: Vec<(Surface, DecalLayer)>,
    entities: Vec<Added>,
    removed_props: BTreeSet<usize>,
}

impl Version {
    fn new(mut world: World, input: &Input, extensions: &Extensions, base: &Base) -> Result<Self> {
        let (game, map) = (&input.name.0, &input.name.1);
        let mut errors = Vec::new();
        let extensions = (&extensions[..], game.as_str(), map.as_str());
        let layered = extend_world(&mut world, &input.vfs, extensions, &mut errors);
        let short = world.entities.len() < base.entities
            || world.brush_models.len() < base.models
            || world.lightmaps.len() < base.pages;
        if short {
            bail!("an extension took out entities, brush models or lightmaps of the map");
        }
        let mut models: BTreeMap<usize, BrushModel> = world
            .brush_models
            .split_off(base.models)
            .into_iter()
            .map(|model| (model.id, model))
            .collect();
        // Wound back: `Gameplay::insert_brush_entity` takes a model as decoded.
        crate::assets::render_winding(models.values_mut().flat_map(|m| &mut m.surfaces));
        let entities = world.entities.split_off(base.entities);
        let mut sky = std::mem::take(&mut world.background_entities);
        let added: BTreeSet<usize> = sky
            .iter()
            .copied()
            .filter(|&i| i >= base.entities)
            .collect();
        sky.retain(|i| !added.contains(i));
        world.background_entities = sky;
        let entities = entities.into_iter().enumerate().map(|(i, entity)| {
            let model = entity.get("model").and_then(|m| m.strip_prefix('*'));
            let model = model.and_then(|id| id.parse::<usize>().ok());
            Added {
                ambient: world.model_ambient.remove(&(base.entities + i)),
                brush: model.and_then(|id| models.remove(&id)),
                instance: None,
                background: added.contains(&(base.entities + i)),
                entity,
            }
        });
        Ok(Self {
            entities: entities.collect(),
            removed_props: std::mem::take(&mut world.removed_static_props),
            world,
            layered,
        })
    }

    /// Gives every face its live lightmap page.
    fn renumber(&mut self, pages: &dyn Fn(usize) -> usize) {
        let models = self.entities.iter_mut().filter_map(|e| e.brush.as_mut());
        let faces = self.world.surfaces.iter_mut();
        let faces = faces.chain(&mut self.world.overlays);
        let faces = faces.chain(self.layered.iter_mut().map(|(surface, _)| surface));
        for surface in faces.chain(models.flat_map(|m| &mut m.surfaces)) {
            surface.lightmap = surface.lightmap.map(pages);
        }
        for face in &mut self.world.lightmap_styles {
            face.page = pages(face.page);
        }
    }

    /// Reads the models of the entities `fresh` and of the static props only this version has
    /// (`other` lacks them, or shows them `relooked`), and merges those props into the faces, as
    /// the load does for all.
    fn read_models(
        &mut self,
        input: &Input,
        bsp: &Bsp,
        (other, relooked, fresh): (&BTreeSet<usize>, &BTreeSet<usize>, &[usize]),
    ) {
        let world = &mut self.world;
        let props = 0..world.model_instances.len();
        let shown = |i: &usize| {
            (other.contains(i) || relooked.contains(i)) && !self.removed_props.contains(i)
        };
        world.removed_static_props = props.filter(|i| !shown(i)).collect();
        let sky = fresh.iter().enumerate();
        let sky = sky.filter(|(_, i)| self.entities[**i].background);
        world.background_entities = sky.map(|(n, _)| n).collect();
        world.entities = fresh
            .iter()
            .map(|&i| self.entities[i].entity.clone())
            .collect();
        source_assets::models::append_map_models(world, &input.vfs, input.root_lod, Some(bsp));
        crate::assets::envmap_select::place_probes(world);
        // What extensions add to rigs, for models that only the swap brings.
        if !fresh.is_empty() {
            let extensions = &input.versions[1];
            modkit_core::world_extension::rig_world_extensions(extensions, world, &*input.vfs);
        }
        for instance in &world.model_instances {
            if let Some(entity) = instance.entity {
                self.entities[fresh[entity]].instance = Some(instance.clone());
            }
        }
        world.model_instances.retain(|i| i.entity.is_none());
    }
}

/// The static props whose look differs, by their places.
fn relooked(old: &World, new: &World) -> BTreeSet<usize> {
    let props = std::iter::zip(&old.model_instances, &new.model_instances).enumerate();
    let differ = props.filter(|(_, (a, b))| a.look != b.look);
    differ.map(|(i, _)| i).collect()
}

fn same_brush(a: &Brush, b: &Brush) -> bool {
    let plane = |p: &modkit_core::Plane| (p.normal, p.distance);
    a.contents == b.contents && a.planes.iter().map(plane).eq(b.planes.iter().map(plane))
}

/// Whether brush `index` is in both worlds and collides and sounds the same.
pub(super) fn unchanged(a: &World, b: &World, index: usize) -> bool {
    let brushes = a.brushes.get(index).zip(b.brushes.get(index));
    brushes.is_some_and(|(a, b)| same_brush(a, b))
        && a.brush_side_materials.get(index) == b.brush_side_materials.get(index)
}

/// The materials of brush models' surfaces, in order, by the model's id.
pub(crate) type Repainted = BTreeMap<usize, Vec<String>>;

/// The map's own entities that go and that come back, by their places, and its own brush models
/// that are painted otherwise.
#[derive(Debug, Default, PartialEq)]
struct OwnChanges {
    emptied: Vec<usize>,
    returning: Vec<usize>,
    /// Those that say otherwise and stay (`outdoors`).
    changed: Vec<usize>,
    repainted: Repainted,
}

/// Refuses what the live map derives once per load and no swap follows; returns the map's own
/// entities that go or come back.
fn check_base(old: &World, new: &World) -> Result<OwnChanges> {
    let (a, b) = (&old.water_brushes, &new.water_brushes);
    if a.len() != b.len() || !a.iter().zip(b).all(|(a, b)| same_brush(a, b)) {
        bail!("water brushes change");
    }
    let entities = old.entities.iter().zip(&new.entities);
    // A load decal that changes, goes or comes back is all in the faces.
    let gone = |e: &Entity| load_decal(e) || e.class() == "info_null";
    let faces_only =
        |a: &Entity, b: &Entity| (load_decal(a) || load_decal(b)) && gone(a) && gone(b);
    let changed = entities
        .enumerate()
        .filter(|(_, (a, b))| a.properties != b.properties && !faces_only(a, b));
    let mut own = OwnChanges::default();
    for (id, (before, after)) in changed {
        if outdoors::follows(before, after) {
            own.changed.push(id);
            continue;
        }
        if follow_goal(&mut own, id, (before, after)) {
            continue;
        }
        // It removes itself as it spawns (Source SDK `game/server/subs.cpp`, `CNullEntity`).
        let whole = match (before.class(), after.class()) {
            (_, "info_null") => {
                own.emptied.push(id);
                before
            }
            ("info_null", _) => {
                own.returning.push(id);
                after
            }
            _ => bail!("the map's own entities change"),
        };
        // Only a brush entity is taken off the running map, or put on it, whole.
        let npc_goes = after.class() == "info_null" && before.class().starts_with("npc_");
        if !npc_goes && !live_brush_class(whole.class()) {
            bail!("a {} of the map goes or comes back", whole.class());
        }
        let name = whole.get("targetname").filter(|name| !name.is_empty());
        let follows = |e: &Entity| {
            let parent = e.get("parentname");
            name.zip(parent)
                .is_some_and(|(name, parent)| name.eq_ignore_ascii_case(parent))
        };
        if old.entities.iter().chain(&new.entities).any(follows) {
            bail!("an entity of the map with others on it goes or comes back");
        }
    }
    own.repainted = repainted(old, new)?;
    Ok(own)
}

/// A goal of the map that changes, goes or comes back is taken off and made anew; `false` for
/// anything else.
fn follow_goal(own: &mut OwnChanges, id: usize, (before, after): (&Entity, &Entity)) -> bool {
    let (was, is) = (before.class(), after.class());
    let goal = |class: &str| live_goal_class(class) || class == "info_null";
    if !goal(was) || !goal(is) || was == is && is == "info_null" {
        return false;
    }
    if was != "info_null" {
        own.emptied.push(id);
    }
    if is != "info_null" {
        own.returning.push(id);
    }
    true
}

/// The map's own brush models that `new` shows with other materials; refuses another shape.
fn repainted(old: &World, new: &World) -> Result<Repainted> {
    let materials = |m: &BrushModel| -> Vec<String> {
        let materials = m.surfaces.iter().map(|s| s.material.clone());
        materials.collect()
    };
    let shape = |m: &BrushModel| {
        let mut surfaces = m.surfaces.clone();
        surfaces.iter_mut().for_each(|s| s.material.clear());
        format!("{surfaces:?}{:?}", m.brushes)
    };
    let mut repainted = Repainted::new();
    for (a, b) in old.brush_models.iter().zip(&new.brush_models) {
        if shape(a) != shape(b) {
            bail!("the map's own brush entities change shape");
        }
        let now = materials(b);
        if materials(a) != now {
            repainted.insert(b.id, now);
        }
    }
    if !repainted.is_empty() {
        let windows = PortalWindows::from_world(new);
        let shows = |id: &usize| {
            let model = brush_model_id(new, *id);
            model.is_some_and(|model| repainted.contains_key(&model))
        };
        // Their draws have parts that only a load gives them.
        let alone = |id: usize| {
            let effect = new.entities[id].get("renderfx");
            new.background_entities.contains(&id)
                || windows.contains(id)
                || effect.is_some_and(|fx| !matches!(fx.trim(), "" | "0"))
        };
        let mut shown = (0..new.entities.len()).filter(shows);
        if let Some(id) = shown.find(|id| alone(*id)) {
            bail!(
                "a {} of the map with an effect or in its 3D skybox is painted",
                new.entities[id].class()
            );
        }
    }
    Ok(repainted)
}

/// Entity `id` of the map with its brush model, to spawn on the running map.
fn own_brush_entity(world: &World, id: usize) -> Result<Added> {
    let entity = world.entities[id].clone();
    let model = entity.get("model").and_then(|m| m.strip_prefix('*'));
    let model = model.and_then(|id| id.parse::<usize>().ok());
    let model = model.and_then(|id| world.brush_models.iter().find(|m| m.id == id));
    let mut brush = model.cloned();
    // Wound back, as those of the extensions.
    crate::assets::render_winding(brush.iter_mut().flat_map(|m| &mut m.surfaces));
    let added = Added {
        ambient: world.model_ambient.get(&id).cloned(),
        brush,
        instance: None,
        background: world.background_entities.contains(&id),
        entity,
    };
    if added.brush.is_none() || !live_class(&added) {
        bail!("a {} of the map comes back", added.entity.class());
    }
    Ok(added)
}

/// How the materials reflect whose strength is another now, by the names the map gives them. The
/// install finds those in play, so one that came in meanwhile follows too.
fn retuned(input: &Input, old: &World, new: &World) -> BTreeMap<String, Reflection> {
    let names = old.reflections.keys().chain(new.reflections.keys());
    let changed = names.filter(|name| old.reflections.get(*name) != new.reflections.get(*name));
    let changed = changed.map(|name| {
        let mut material = runtime_materials::load(&input.vfs, name, input.quality).material;
        if let Some(strength) = strength_of(&new.reflections, name) {
            set_strength(&mut material, strength);
        }
        (name.to_ascii_lowercase(), Reflection::of(&material))
    });
    changed.collect()
}

/// The switched light of a page: where each face lies on it and its styles' samples.
fn switched(world: &World, page: usize) -> impl Iterator<Item = impl PartialEq + '_> {
    let faces = world.lightmap_styles.iter().filter(move |f| f.page == page);
    faces.map(|f| ((f.x, f.y, f.width, f.height), &f.styles, &f.bump_styles))
}

/// Whether page `a` of one world and `b` of another have the same light, switched light included.
fn same_page((one, a): (&World, usize), (other, b): (&World, usize)) -> bool {
    let (p, q) = (&one.lightmaps[a], &other.lightmaps[b]);
    (p.width, p.height) == (q.width, q.height)
        && p.rgba == q.rgba
        && p.bump == q.bump
        && switched(one, a).eq(switched(other, b))
}

/// The live numbers of the old pages and of the new ones past the map's own, and the pages the
/// live map lacks.
fn number_pages(
    (old, new): (&World, &World),
    live: (Option<Vec<usize>>, usize, usize),
) -> Result<(Vec<usize>, Vec<usize>, Vec<Lightmap>)> {
    let (known, base, live_pages) = live;
    let old_pages = known.unwrap_or_else(|| (base..live_pages).collect());
    if old_pages.len() != old.lightmaps.len() - base {
        bail!("the running map has other lightmap pages than its extensions make");
    }
    let mut added = Vec::new();
    let mut pages = Vec::with_capacity(new.lightmaps.len() - base);
    for page in base..new.lightmaps.len() {
        let mut known = std::iter::zip(base.., &old_pages);
        match known.find(|(i, _)| same_page((old, *i), (new, page))) {
            Some((_, live)) => pages.push(*live),
            None => {
                pages.push(live_pages + added.len());
                added.push(new.lightmaps[page].clone());
            }
        }
    }
    Ok((old_pages, pages, added))
}

/// Builds both versions and their difference; runs on a worker.
pub(super) fn prepare(input: &Input, cancel: &Cancellation) -> Result<Prepared> {
    let map = &input.name.1;
    let bytes = input.vfs.read(&format!("maps/{map}.bsp"))?;
    let bytes = bytes.with_context(|| format!("maps/{map}.bsp not found"))?;
    let bsp = Bsp::parse_with(&bytes, input.quality.1)?;
    drop(bytes);
    let decoded = bsp.world(map)?;
    cancel.check()?;
    let base = Base {
        entities: decoded.entities.len(),
        models: decoded.brush_models.len(),
        pages: decoded.lightmaps.len(),
    };
    let mut old = Version::new(decoded.clone(), input, &input.versions[0], &base)?;
    let mut new = Version::new(decoded, input, &input.versions[1], &base)?;
    cancel.check()?;
    let own = check_base(&old.world, &new.world)?;
    let returning = own.returning.iter();
    let returning = returning.map(|&id| Ok((id, own_brush_entity(&new.world, id)?)));
    let returning = returning.collect::<Result<Vec<_>>>()?;
    let retuned = retuned(input, &old.world, &new.world);
    let live = (input.pages.clone(), base.pages, input.live_pages);
    let (old_pages, pages, new_pages) = number_pages((&old.world, &new.world), live)?;
    let live_page = |own: &[usize], page: usize| match page.checked_sub(base.pages) {
        Some(i) => own[i],
        None => page,
    };
    old.renumber(&|page| live_page(&old_pages, page));
    new.renumber(&|page| live_page(&pages, page));
    let live_id = |i: usize| match &input.entities {
        Some(ids) => ids.get(i).copied(),
        None => Some(base.entities + i),
    };
    let is_lost = |i: &usize| live_id(*i).is_some_and(|id| input.lost.contains(&id));
    let lost: Vec<usize> = (0..old.entities.len()).filter(is_lost).collect();
    let lineup = line_up(&old.entities, &new.entities, &lost);
    if let Some(why) = refused(&new.entities, &lineup, &input.npcs) {
        bail!("{why}");
    }
    let come = std::iter::zip(&new.entities, &lineup.kept);
    let come = come.filter(|(_, kept)| kept.is_none()).map(|(e, _)| e);
    let outdoors = Outdoors::read(input, &new.world, &own.changed, come)?;
    let ropes = ropes::changed(
        &input.vfs,
        (&old.world, &old.entities),
        (&mut new.world, &new.entities),
        input.quality.0,
    );
    let before = old.entities.iter().map(|e| e.entity.class().to_owned());
    let before = before.collect();
    // Only its faces are compared from here on.
    old.world.brush_side_materials.clear();
    let removed = [&new.removed_props, &old.removed_props].map(Clone::clone);
    let fresh = lineup.kept.iter().enumerate();
    let fresh: Vec<usize> = fresh.filter(|(_, k)| k.is_none()).map(|(i, _)| i).collect();
    let relooked = relooked(&old.world, &new.world);
    old.read_models(input, &bsp, (&removed[0], &relooked, &[]));
    new.read_models(input, &bsp, (&removed[1], &relooked, &fresh));
    drop(bsp);
    let back = returning.iter().map(|(_, added)| added.entity.clone());
    new.world.entities.extend(back);
    cancel.check()?;
    let (left, added) = new_faces(&old, &mut new);
    let overlays = new_overlays(&input.overlays, &std::mem::take(&mut new.world.overlays));
    let gibs = finish_models(&mut new.world, &input.vfs, input.root_lod);
    let painted = own.repainted.values().flatten();
    let materials = load_materials(input, &new, (&added, &returning, painted), &gibs);
    cancel.check()?;
    let audio = load_audio(input, &new.world);
    let props = [&mut old.world, &mut new.world].map(|w| std::mem::take(&mut w.model_instances));
    Ok(Prepared {
        brushes: BrushSet::new(new.world.brushes.clone()),
        world: new.world,
        removed: left,
        added,
        overlays,
        base_pages: base.pages,
        base_entities: base.entities,
        pages,
        new_pages,
        before,
        entities: new.entities,
        lineup,
        emptied: own.emptied,
        returning,
        repainted: own.repainted,
        outdoors,
        ropes,
        retuned,
        props,
        materials,
        gibs,
        audio,
    })
}

/// Faces to remove and add, including triangles that merely change layer.
fn new_faces(old: &Version, new: &mut Version) -> (Triangles, Vec<NewFaces>) {
    let plain = old.world.surfaces.iter().map(|s| (s, None));
    let layered = old.layered.iter().map(|(s, layer)| (s, Some(*layer)));
    let mut left = Triangles::of_layers(plain.chain(layered));
    let probes = std::mem::take(&mut new.world.surface_cubemap_probes);
    let surfaces = std::mem::take(&mut new.world.surfaces).into_iter();
    let surfaces = surfaces.enumerate().map(|(i, surface)| NewFaces {
        surface,
        probe: probes.get(&i).copied(),
        layer: None,
    });
    let layered = std::mem::take(&mut new.layered).into_iter();
    let layered = layered.map(|(surface, layer)| NewFaces {
        surface,
        probe: None,
        layer: Some(layer),
    });
    let mut added = Vec::new();
    for mut faces in surfaces.chain(layered) {
        if let Some(rest) = left.take_layer(&faces.surface, faces.layer) {
            faces.surface = rest;
        }
        if !faces.surface.indices.is_empty() {
            added.push(faces);
        }
    }
    (left, added)
}

/// What makes the `live` overlays those of the `new` version, which may list them otherwise.
fn new_overlays(live: &[Surface], new: &[Surface]) -> Vec<(usize, Surface)> {
    let mut missing = Triangles::of(new);
    let mut changed = Vec::new();
    for (i, surface) in live.iter().enumerate() {
        let stays = missing.take_shared(surface);
        let stays = stays.unwrap_or_else(|| Surface {
            indices: Vec::new(),
            ..surface.clone()
        });
        if stays.indices.len() != surface.indices.len() {
            changed.push((i, stays));
        }
    }
    let added = new
        .iter()
        .filter_map(|surface| missing.take_shared(surface));
    changed.extend((live.len()..).zip(added));
    changed
}

/// Reads the materials the new faces and models show that the map does not have yet.
fn load_materials<'a>(
    input: &Input,
    new: &Version,
    (added, returning, painted): (
        &[NewFaces],
        &[(usize, Added)],
        impl Iterator<Item = &'a String>,
    ),
    gibs: &Gibs,
) -> BTreeMap<String, Loaded> {
    let entities = new.entities.iter();
    let entities = entities.chain(returning.iter().map(|(_, added)| added));
    let models = entities.filter_map(|e| e.brush.as_ref());
    let faces = added.iter().map(|faces| &faces.surface);
    let faces = faces.chain(models.flat_map(|m| &m.surfaces));
    let mut names = model_materials(&new.world, gibs);
    names.extend(faces.map(|s| s.material.clone()));
    names.extend(painted.cloned());
    // As the load does: whatever shows one of these later finds it with its strength.
    names.extend(new.world.reflections.keys().cloned());
    let missing = names.into_iter();
    let missing = missing.filter(|name| !input.known.contains(name));
    missing
        .map(|name| {
            let loaded = runtime_materials::load(&input.vfs, &name, input.quality);
            (name, loaded)
        })
        .collect()
}

/// Decodes the sounds of the new entities that the map does not have yet.
fn load_audio(input: &Input, world: &World) -> PreparedLateAudio {
    let mut cues = preparation::world_cues(world);
    let breaks = world.entities.iter();
    let breaks = breaks.filter_map(source_assets::models::brush_break_sound);
    cues.extend(breaks.map(str::to_owned));
    let ladder = |e: &modkit_core::Entity| e.class() == "func_useableladder";
    if world.entities.iter().any(ladder) {
        cues.extend(input.ladder_cues.iter().cloned());
    }
    crate::audio::late::prepare_npc_audio(&input.vfs, &input.audio, &input.waves, &cues)
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::StyledLightmap;

    #[test]
    fn unchanged_triangles_move_when_their_layer_changes() {
        use crate::world_swap::triangles::tests::faces;
        use bevy::{math::Vec3, shape::Aabb3d};

        let layer = |order, size| DecalLayer {
            bounds: Aabb3d::from_min_max(Vec3::ZERO, Vec3::splat(size)),
            order,
        };
        let mark = || faces("paper", Some(0), &[0.]);
        let version = |placement| {
            let mut world = World::default();
            let mut layered = Vec::new();
            if let Some(draw) = placement {
                layered.push((mark(), draw));
            } else {
                world.surfaces.push(mark());
            }
            Version {
                world,
                layered,
                entities: Vec::new(),
                removed_props: BTreeSet::new(),
            }
        };
        let original = Some(layer(1, 16.));
        for (before, after) in [
            (None, original),
            (original, None),
            (original, Some(layer(2, 16.))),
            (original, Some(layer(1, 32.))),
        ] {
            let (mut removed, added) = new_faces(&version(before), &mut version(after));
            assert_eq!(added.len(), 1);
            assert_eq!(added[0].layer, after);
            assert!(removed.take_layer(&mark(), after).is_none());
            assert!(
                removed
                    .take_layer(&mark(), before)
                    .unwrap()
                    .indices
                    .is_empty()
            );
        }
        let (removed, added) = new_faces(&version(original), &mut version(original));
        assert_eq!(removed.count(), 0);
        assert!(added.is_empty());
    }

    #[test]
    fn a_page_whose_switched_light_alone_changes_is_a_new_one() {
        let page = |texel: u16| Lightmap {
            width: 1,
            height: 1,
            rgba: vec![texel; 4],
            bump: None,
        };
        let lit = |page: usize, light: f32| StyledLightmap {
            page,
            styles: vec![(0, vec![[1.; 3]]), (64, vec![[light; 3]])],
            ..StyledLightmap::default()
        };
        let world = |pages: &[u16], switched: Vec<StyledLightmap>| World {
            lightmaps: pages.iter().map(|t| page(*t)).collect(),
            lightmap_styles: switched,
            ..World::default()
        };
        // Page 0 is the map's own; the live map has the extensions' two as 5 and 7.
        let old = world(&[0, 1, 2], vec![lit(1, 1.), lit(2, 1.)]);
        let live = || (Some(vec![5, 7]), 1, 9);
        // The same light in another order, one of them switched otherwise.
        let new = world(&[0, 2, 1], vec![lit(1, 1.), lit(2, 0.5)]);
        let (before, now, added) = number_pages((&old, &new), live()).unwrap();
        assert_eq!((before, now), (vec![5, 7], vec![7, 9]));
        assert_eq!(added.len(), 1);
        let plain = world(&[0, 2, 1], vec![lit(1, 1.)]);
        assert_eq!(number_pages((&old, &plain), live()).unwrap().1, [7, 9]);
        assert!(number_pages((&old, &new), (None, 1, 9)).is_err());
    }

    #[test]
    fn an_entity_of_the_map_goes_as_an_info_null_and_comes_back() {
        let world = |classes: &[&str]| {
            let entity = |class: &&str| Entity {
                properties: vec![("classname".into(), (*class).into())],
            };
            World {
                entities: classes.iter().map(entity).collect(),
                ..World::default()
            }
        };
        let (whole, without) = (world(&["a", "func_door"]), world(&["a", "info_null"]));
        let own = |emptied: &[usize], returning: &[usize]| OwnChanges {
            emptied: emptied.into(),
            returning: returning.into(),
            ..OwnChanges::default()
        };
        assert_eq!(check_base(&whole, &without).unwrap(), own(&[1], &[]));
        assert_eq!(check_base(&without, &without).unwrap(), own(&[], &[]));
        assert_eq!(check_base(&without, &whole).unwrap(), own(&[], &[1]));
        assert!(check_base(&whole, &world(&["a", "func_brush"])).is_err());
        assert!(own_brush_entity(&whole, 1).is_err(), "without a model");
    }

    #[test]
    fn a_brush_entity_of_the_map_may_change_its_materials_but_not_its_shape() {
        let world = |material: &str, page: Option<usize>| World {
            brush_models: vec![BrushModel {
                id: 7,
                surfaces: vec![Surface {
                    background: false,
                    material: material.into(),
                    vertices: Vec::new(),
                    indices: Vec::new(),
                    lightmap: page,
                    flex_source: None,
                }],
                brushes: Vec::new(),
                mins: glam::Vec3::ZERO,
                maxs: glam::Vec3::ONE,
            }],
            ..World::default()
        };
        let old = world("a/wood", None);
        let same = check_base(&old, &world("a/wood", None)).unwrap();
        assert_eq!(same, OwnChanges::default());
        let other = check_base(&old, &world("a/metal", None)).unwrap();
        assert_eq!(other.repainted, [(7, vec!["a/metal".to_owned()])].into());
        assert!(check_base(&old, &world("a/metal", Some(1))).is_err());
        let shown = |material: &str, properties: &[(&str, &str)]| World {
            entities: vec![Entity {
                properties: (properties.iter())
                    .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                    .collect(),
            }],
            ..world(material, None)
        };
        let brush = [("classname", "func_brush"), ("model", "*7")];
        let paint = |own: &[(&str, &str)], sky: &[usize]| {
            let mut new = shown("a/metal", own);
            new.background_entities = sky.into();
            check_base(&shown("a/wood", own), &new).is_ok()
        };
        assert!(
            paint(&brush, &[]) && !paint(&brush, &[0]),
            "in the 3D skybox"
        );
        assert!(!paint(&[brush[0], brush[1], ("renderfx", "3")], &[]));
    }

    /// A load leaves the children of a door it lacks; the running map would take them along.
    #[test]
    fn a_door_of_the_map_with_something_on_it_needs_a_load() {
        let world = |class: &str, parent: &str| {
            let entity = |pairs: [(&str, &str); 2]| Entity {
                properties: pairs.map(|(k, v)| (k.into(), v.into())).into(),
            };
            let door = [("classname", class), ("targetname", "Gate")];
            let lamp = [("classname", "light"), ("parentname", parent)];
            World {
                entities: vec![entity(door), entity(lamp)],
                ..World::default()
            }
        };
        for (parent, live) in [("gate", false), ("other", true)] {
            let worlds = ["func_door", "info_null"].map(|class| world(class, parent));
            assert_eq!(check_base(&worlds[0], &worlds[1]).is_ok(), live);
            assert_eq!(check_base(&worlds[1], &worlds[0]).is_ok(), live);
        }
    }

    #[test]
    fn only_a_decal_applied_at_map_load_may_move_among_the_maps_own_entities() {
        let world = |pairs: &[(&str, &str)], at: &str| {
            let pairs = pairs.iter().copied().chain([("origin", at)]);
            let entity = Entity {
                properties: pairs.map(|(k, v)| (k.to_owned(), v.to_owned())).collect(),
            };
            World {
                entities: vec![entity],
                ..World::default()
            }
        };
        let moves = |pairs: &[(&str, &str)]| {
            check_base(&world(pairs, "0 0 0"), &world(pairs, "6 0 0")).is_ok()
        };
        assert!(moves(&[("classname", "infodecal")]));
        assert!(!moves(&[("classname", "infodecal"), ("targetname", "a")]));
        assert!(!moves(&[("classname", "info_target")]));
    }

    #[test]
    fn only_the_static_props_whose_look_differs_are_drawn_anew() {
        let world = |looks: [&str; 3]| World {
            model_instances: looks
                .map(|look| ModelInstance {
                    look: look.into(),
                    ..Default::default()
                })
                .into(),
            ..Default::default()
        };
        let old = world(["", "?glow=1", "?gloss=1"]);
        let new = world(["", "?glow=1", ""]);
        assert_eq!(relooked(&old, &new), [2].into());
    }
}
