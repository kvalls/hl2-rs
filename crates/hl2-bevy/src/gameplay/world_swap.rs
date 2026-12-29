//! The running map taking on a new version of what an extension made of it: only what differs
//! changes, so the player, NPCs, props and everything else keep their state.

use super::{Gameplay, WorldChange};
use crate::assets::DecalLayer;
use crate::world_swap::{Added, NewFaces, Prepared, append, npc_kind, unchanged};
use hl2_simulation::physics::Physics;
use modkit_core::{Lightmap, ModelInstance, Surface, World, world_extension::WorldExtension};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A swap asked for and what came of the last one.
#[derive(Default)]
pub(crate) struct Exchange {
    pub(crate) request: Option<Request>,
    pub(crate) outcome: Option<Result<Swapped, String>>,
    /// The map's overlays that changed, whose draws the host refreshes next frame.
    pub(crate) overlays: Vec<usize>,
    /// Materials whose reflection changed, for the draws that show them, and whether they
    /// began or stopped reflecting the nearest cubemap sample.
    pub(crate) retuned: BTreeMap<String, bool>,
}

pub(crate) struct Request {
    /// The extension as it was when the running map got its present content.
    pub(crate) before: Arc<dyn WorldExtension>,
    /// Bring back its entities destroyed in play.
    pub(crate) restore: bool,
}

/// What a swap changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swapped {
    /// The live number of each lightmap page the extensions add, after the map's own.
    pub pages: Vec<usize>,
    /// How many pages the map has of its own: their numbers stay.
    pub base_pages: usize,
    pub surfaces: usize,
    pub brushes: usize,
    /// The map's own brush entities that show other materials.
    pub repainted: usize,
    /// The map's own entities for its sky, sun, fog and shadows that say otherwise.
    pub outdoors: usize,
    /// Entities that came, went and stayed as they were.
    pub entities: [usize; 3],
    /// Static props that came and went.
    pub props: [usize; 2],
    /// Materials in play that reflect more or less than before.
    pub reflections: usize,
    /// Milliseconds on the worker and on the main thread.
    pub worker_ms: f64,
    pub install_ms: f64,
}

/// What the extensions' part of the running map is, by its places in the live world.
#[derive(Default)]
pub(crate) struct Extended {
    /// `None` after a load: the entities and lightmap pages follow the map's own, in order.
    pub(crate) entities: Option<Vec<usize>>,
    pub(crate) pages: Option<Vec<usize>>,
    /// The live ids of the map's own entities that came back, by their places in the map.
    pub(crate) returned: BTreeMap<usize, usize>,
    /// The live brush models of those, by the ones they have in the map.
    pub(crate) copies: BTreeMap<usize, usize>,
    /// Surfaces drawn in an order of their own (static decals over one another).
    layered: BTreeMap<usize, DecalLayer>,
}

impl Extended {
    pub(crate) fn at_load(map: &crate::assets::LoadedMap) -> Self {
        let start = map.world.surfaces.len() - map.decal_layers.len();
        Self {
            layered: (start..).zip(map.decal_layers.iter().copied()).collect(),
            ..Self::default()
        }
    }

    pub(crate) fn layer(&self, surface: usize) -> Option<DecalLayer> {
        self.layered.get(&surface).copied()
    }
}

/// What the host's draws need to follow.
#[derive(Default)]
pub(crate) struct Followup {
    /// New layered surfaces.
    pub(crate) layers: Vec<(usize, DecalLayer)>,
    /// Lightmap pages nothing shows any more.
    pub(crate) unused_pages: Vec<usize>,
}

impl Gameplay {
    /// Asks the host to make the running map what its extensions would make of it now.
    /// `before` stands in for the extension of the same id to tell what that one made of the
    /// map as it is: its `extend` must do what the extension did then, live edits included.
    /// With `restore`, the extensions' entities that were destroyed in play (broken, killed)
    /// come back as they spawn; without, they stay gone as long as their content is the same.
    /// The outcome comes a moment later (`take_world_swap`); after an error the map is as it
    /// was, and only a load shows the change.
    pub fn swap_world(&mut self, before: Arc<dyn WorldExtension>, restore: bool) {
        self.exchange.request = Some(Request { before, restore });
    }

    /// What came of the last `swap_world`, once.
    pub fn take_world_swap(&mut self) -> Option<Result<Swapped, String>> {
        self.exchange.outcome.take()
    }

    /// Installs a prepared swap, or refuses it and changes nothing.
    pub(crate) fn install_swap(
        &mut self,
        new: &mut Prepared,
        extended: &mut Extended,
        physics: &mut Physics,
    ) -> Result<(Swapped, Followup), String> {
        let before = self.entities_before(new, extended)?;
        let props = props_that_go(&self.world, &new.props[0])?;
        let coming = new.lineup.kept.iter().filter(|k| k.is_none()).count();
        self.check_capacity(coming + new.returning.len(), spawn_limit())?;
        let cut = self.cut_faces(new, extended)?;
        let mut follow = Followup::default();
        let mut brushes = Vec::new();
        let mut returned = Vec::new();
        let mut overlays = Vec::new();
        let change = self.edit_world(physics, |world| {
            let count = world.brushes.len().max(new.world.brushes.len());
            let changed = |i: &usize| !unchanged(world, &new.world, *i);
            brushes = (0..count).filter(changed).collect();
            let mut surfaces: BTreeSet<usize> = cut.iter().map(|(i, _)| *i).collect();
            for (i, surface) in cut {
                world.surfaces[i] = surface;
            }
            for faces in new.added.drain(..) {
                let layer = faces.layer;
                let index = add_faces(world, faces, &extended.layered);
                if let Some(layer) = layer {
                    extended.layered.insert(index, layer);
                    follow.layers.push((index, layer));
                }
                surfaces.insert(index);
            }
            overlays = put_overlays(world, std::mem::take(&mut new.overlays));
            take_world_data(world, &mut new.world);
            for &i in &props {
                world.model_instances[i] = gone(&world.model_instances[i]);
            }
            let first = world.model_instances.len();
            world.model_instances.append(&mut new.props[1]);
            returned.extend(first..world.model_instances.len());
            Ok::<_, String>(WorldChange {
                surfaces: surfaces.into_iter().collect(),
                ..Default::default()
            })
        })?;
        self.exchange.overlays.extend(overlays);
        follow.unused_pages = self.swap_pages(new, extended);
        if !brushes.is_empty() {
            let set = std::mem::take(&mut new.brushes);
            physics.replace_world_brushes(&self.world, &brushes, set);
        }
        for &i in props.iter().chain(&returned) {
            physics.set_static_prop(&self.world, i, returned.contains(&i));
        }
        let counts = self.swap_entities(new, (before, extended), physics)?;
        let repainted = self.repaint_own(new, extended);
        physics.refresh_entity_queries();
        self.npcs.set_doors(&self.world);
        self.npcs.set_nav_space(&self.world.nav);
        let swapped = Swapped {
            pages: new.pages.clone(),
            base_pages: new.base_pages,
            surfaces: change.surfaces.len(),
            brushes: brushes.len(),
            repainted,
            entities: counts,
            props: [returned.len(), props.len()],
            ..Default::default()
        };
        Ok((swapped, follow))
    }

    /// Has the draws of these materials follow their new reflection; world faces that began or
    /// stopped reflecting a sample are drawn anew.
    pub(crate) fn follow_reflections(&mut self, retuned: BTreeMap<String, bool>) {
        if retuned.values().any(|toggled| *toggled) {
            let world = Arc::make_mut(&mut self.world);
            crate::assets::envmap_select::place_probes(world);
            let toggled = |s: &Surface| retuned.get(&s.material) == Some(&true);
            let faces = world.surfaces.iter().enumerate();
            let faces = faces.filter(|(_, s)| toggled(s) && !s.indices.is_empty());
            self.surface_edits.extend(faces.map(|(i, _)| i));
        }
        self.exchange.retuned.extend(retuned);
    }

    /// The live ids of the entities the extensions added so far.
    fn entities_before(&self, new: &Prepared, extended: &Extended) -> Result<Vec<usize>, String> {
        let first = new.base_entities;
        let ids = extended.entities.clone();
        let ids = ids.unwrap_or_else(|| (first..first + new.before.len()).collect());
        let class = |id: &usize| self.world.entities.get(*id).map(|e| e.class());
        let expected = new.before.iter().map(|class| Some(class.as_str()));
        if !ids.iter().map(class).eq(expected) {
            return Err("the running map has other entities than its extensions make".into());
        }
        Ok(ids)
    }

    /// The surfaces that lose triangles, as they will be.
    fn cut_faces(
        &self,
        new: &mut Prepared,
        extended: &Extended,
    ) -> Result<Vec<(usize, Surface)>, String> {
        let surfaces = self.world.surfaces.iter().enumerate();
        let cut = surfaces.filter_map(|(i, surface)| {
            let layer = extended.layer(i);
            Some((i, new.removed.take_layer(surface, layer)?))
        });
        let cut = cut.collect();
        match new.removed.count() {
            0 => Ok(cut),
            n => Err(format!(
                "{n} faces to take out are not on the running map as its extensions make them"
            )),
        }
    }

    /// Adds the new lightmap pages and empties those nothing uses now, whose numbers stay.
    fn swap_pages(&mut self, new: &mut Prepared, extended: &mut Extended) -> Vec<usize> {
        let world = Arc::make_mut(&mut self.world);
        let old = extended.pages.take();
        let mut unused = old.unwrap_or_else(|| (new.base_pages..world.lightmaps.len()).collect());
        unused.retain(|page| !new.pages.contains(page));
        for &page in &unused {
            world.lightmaps[page] = Lightmap {
                width: 1,
                height: 1,
                rgba: vec![0; 4],
                bump: None,
            };
        }
        world.lightmaps.extend(new.new_pages.iter().cloned());
        extended.pages = Some(new.pages.clone());
        unused
    }

    /// Removes the entities that go and spawns those that come; counts those that came, went
    /// and stayed.
    fn swap_entities(
        &mut self,
        new: &mut Prepared,
        (before, extended): (Vec<usize>, &mut Extended),
        physics: &mut Physics,
    ) -> Result<[usize; 3], String> {
        let gone = new.lineup.gone.iter().map(|&i| before[i]);
        let own = new.emptied.drain(..);
        let own = own.map(|id| extended.returned.remove(&id).unwrap_or(id));
        let gone: Vec<usize> = gone.chain(own).collect();
        for &id in &gone {
            let world = Arc::make_mut(&mut self.world);
            world.model_ambient.remove(&id);
            world.background_entities.retain(|&sky| sky != id);
            self.scene.remove_now(id);
            physics.remove_brush_entity(id);
            let state = &self.scene.states[id];
            physics.set_entity(id, state.origin, state.rotation, false);
        }
        let mut live = Vec::with_capacity(new.entities.len());
        let mut spawned = Vec::new();
        for (added, kept) in new.entities.drain(..).zip(&new.lineup.kept) {
            if let Some(i) = *kept {
                live.push(before[i]);
                continue;
            }
            let id = match npc_kind(&added.entity) {
                Some(_) => self.spawn_copied_npc(added.entity, physics)?,
                None => self.spawn_added(added, physics)?,
            };
            live.push(id);
            spawned.push(id);
        }
        let stayed = live.len() - spawned.len();
        for (own, added) in new.returning.drain(..) {
            let model = added.brush.as_ref().map(|model| model.id);
            let id = self.spawn_added(added, physics)?;
            let live = brush_model_id(&self.world, id);
            extended.copies.extend(model.zip(live));
            extended.returned.insert(own, id);
            spawned.push(id);
        }
        self.scene.follow_map_entities(&self.world, &gone, &spawned);
        extended.entities = Some(live);
        Ok([spawned.len(), gone.len(), stayed])
    }

    /// Shows the map's own brush entities with the materials they have now, the stand-ins of
    /// those that came back too; counts them.
    fn repaint_own(&mut self, new: &mut Prepared, extended: &Extended) -> usize {
        let painted = std::mem::take(&mut new.repainted);
        if painted.is_empty() {
            return 0;
        }
        let world = Arc::make_mut(&mut self.world);
        let mut materials = painted.clone();
        for (own, &live) in &extended.copies {
            materials.extend(painted.get(own).map(|now| (live, now.clone())));
        }
        // Copies made in play share the model of what they are copies of.
        let shows = |id: &usize| {
            let model = brush_model_id(world, *id);
            model.is_some_and(|m| materials.contains_key(&m))
        };
        let shown: Vec<usize> = (0..world.entities.len()).filter(shows).collect();
        for model in &mut world.brush_models {
            let now = materials.get(&model.id).into_iter().flatten();
            for (surface, now) in model.surfaces.iter_mut().zip(now) {
                surface.material.clone_from(now);
            }
        }
        for &id in &shown {
            if !self.brush_reshapes.contains(&id) {
                self.brush_reshapes.push(id);
            }
        }
        shown.len()
    }

    /// Spawns an entity with the model and light it brings; returns its id.
    fn spawn_added(&mut self, added: Added, physics: &mut Physics) -> Result<usize, String> {
        let id = match added.brush {
            Some(model) => self.insert_brush_entity(model, added.entity, physics)?,
            None => {
                let instance = added.instance.map(|instance| ModelInstance {
                    entity: Some(self.world.entities.len()),
                    ..instance
                });
                let drawn = instance.is_some();
                let id = self.insert_entity(added.entity, instance, physics)?;
                self.model_draws.extend(drawn.then_some(id));
                id
            }
        };
        if added.background {
            Arc::make_mut(&mut self.world).background_entities.push(id);
        }
        if let Some(cube) = added.ambient {
            let world = Arc::make_mut(&mut self.world);
            world.model_ambient.insert(id, cube);
        }
        Ok(id)
    }
}

/// The brush model an entity shows.
pub(crate) fn brush_model_id(world: &World, id: usize) -> Option<usize> {
    let name = world.entities[id].get("model")?.strip_prefix('*')?;
    name.parse().ok()
}

fn spawn_limit() -> usize {
    hl2_simulation::ai::spawn::MAX_EDICTS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The places of the static props that go.
fn props_that_go(world: &World, props: &[ModelInstance]) -> Result<Vec<usize>, String> {
    let place = |gone: &ModelInstance| {
        world.model_instances.iter().position(|i| {
            i.entity.is_none()
                && i.model == gone.model
                && (i.origin, i.angles) == (gone.origin, gone.angles)
        })
    };
    let missing = |p: &ModelInstance| format!("static prop {} is not on the running map", p.model);
    let props = props.iter().map(|p| place(p).ok_or_else(|| missing(p)));
    props.collect()
}

/// What stays in the place of a static prop that went: others are known by their places.
fn gone(prop: &ModelInstance) -> ModelInstance {
    ModelInstance {
        model: String::new(),
        kind: String::new(),
        solid: false,
        ..prop.clone()
    }
}

/// Puts new faces on the map, on a surface that draws the same way if there is one; returns
/// its index.
fn add_faces(world: &mut World, faces: NewFaces, layered: &BTreeMap<usize, DecalLayer>) -> usize {
    let key = faces.surface.key();
    let probe = |i: &usize| world.surface_cubemap_probes.get(i).copied();
    // A layer needs its own draw. An empty slot from an earlier edit can be reused
    // when it has exactly the same order and shared bounds.
    let same = (0..world.surfaces.len()).find(|i| {
        let surface = &world.surfaces[*i];
        (faces.layer.is_none() || surface.indices.is_empty())
            && surface.key() == key
            && layered.get(i).copied() == faces.layer
            && probe(i) == faces.probe
    });
    if let Some(index) = same {
        append(&mut world.surfaces[index], &faces.surface);
        return index;
    }
    let index = world.surfaces.len();
    world.surfaces.push(faces.surface);
    if let Some(probe) = faces.probe {
        world.surface_cubemap_probes.insert(index, probe);
    }
    index
}

/// Puts the overlays that change in their places; returns these.
fn put_overlays(world: &mut World, overlays: Vec<(usize, Surface)>) -> Vec<usize> {
    let places = overlays.iter().map(|(i, _)| *i).collect();
    for (i, overlay) in overlays {
        match world.overlays.get_mut(i) {
            Some(own) => *own = overlay,
            None => world.overlays.push(overlay),
        }
    }
    places
}

/// Takes the new version's brushes with what goes by them, and the tables of its models.
fn take_world_data(world: &mut World, new: &mut World) {
    world.brushes = std::mem::take(&mut new.brushes);
    world.brush_side_materials = std::mem::take(&mut new.brush_side_materials);
    world.provenance = std::mem::take(&mut new.provenance);
    world.opened = std::mem::take(&mut new.opened);
    world.bare = std::mem::take(&mut new.bare);
    world.lightmap_styles = std::mem::take(&mut new.lightmap_styles);
    world.ambient_volumes = std::mem::take(&mut new.ambient_volumes);
    world.nav = std::mem::take(&mut new.nav);
    world.reflections = std::mem::take(&mut new.reflections);
    let props = std::mem::take(&mut new.material_surfaceprops);
    world.material_surfaceprops.extend(props);
    world.merge_model_tables(std::mem::take(new));
}
