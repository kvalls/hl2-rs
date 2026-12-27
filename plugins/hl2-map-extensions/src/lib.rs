//! Map extensions (optional, non-retail): per-map files that cut recognized facade openings
//! and compose rooms behind them from reusable building-block descriptors.
//!
//! Data is built into the plugin: `entities/` descriptors and `maps/<map>_ext` files, `.json` or
//! `.jsonc`.
//! Map files are opt-in via `map_ext enabled 1` or an explicit load.

mod angled;
mod arch;
mod bake;
mod bars;
mod beam;
#[cfg(feature = "bevy")]
pub mod bevy;
mod breaks;
pub mod brush_commands;
mod building;
#[cfg(test)]
mod circuit_tests;
mod circuits;
pub mod command;
mod compose;
mod contents;
mod edits;
mod effects;
mod fixtures;
pub mod format;
mod handles;
mod json;
mod ladder_climb;
pub mod layout;
mod leaf;
pub use hl2_map_edit::geometry;
#[cfg(test)]
mod curve_tests;
#[cfg(any(test, feature = "bevy"))]
mod door_light;
#[cfg(test)]
mod door_tests;
mod entities;
#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod leaf_tests;
mod links;
mod live;
#[cfg(test)]
mod live_tests;
#[cfg(test)]
mod look_tests;
mod looks;
mod lower;
#[cfg(test)]
mod lower_tests;
#[cfg(any(test, feature = "bevy"))]
mod measure;
mod miniature;
mod nav;
#[cfg(feature = "bevy")]
mod nav_status;
mod offered;
#[cfg(test)]
mod opening_tests;
mod outdoors;
#[cfg(test)]
mod outdoors_tests;
mod overlays;
mod partitions;
mod people;
mod placed;
mod placing;
mod plan;
mod press;
mod profile;
mod props;
#[cfg(test)]
mod reference_tests;
#[cfg(test)]
mod round_tests;
mod seats;
mod slide;
#[cfg(test)]
mod station_tests;
mod steps;
#[cfg(test)]
mod style_tests;
mod styles;
#[cfg(test)]
mod switch_tests;
mod switches;
mod templates;
#[cfg(test)]
mod tests;
mod variants;
mod wall;
mod window;
#[cfg(test)]
mod window_tests;

use format::{
    Descriptor, EntityKit, Fixture, GlassKit, LadderKit, LeafKit, MapExtension, Opening, Panel,
    RoomKit, StairsKit, WindowKit,
};
use hl2_map_edit::baked::Lit;
use hl2_map_edit::edit::Edit;
use modkit_core::World;
use modkit_core::world_extension::{ModelClips, ModelShapes, WorldExtension};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// For worlds whose models do not matter.
#[cfg(test)]
pub(crate) const NO_MODELS: BTreeMap<String, Vec<modkit_core::ConvexPiece>> = BTreeMap::new();

const DESCRIPTORS: &[&str] = &[
    include_str!("../entities/handles.json"),
    include_str!("../entities/switches.json"),
    include_str!("../entities/wall.plaster.json"),
    include_str!("../entities/wall.indoor.plaster.json"),
    include_str!("../entities/wall.indoor.tile.json"),
    include_str!("../entities/wall.indoor.wood.json"),
    include_str!("../entities/wall.outdoor.brick.json"),
    include_str!("../entities/wall.outdoor.metal.json"),
    include_str!("../entities/wall.outdoor.siding.json"),
    include_str!("../entities/wall.outdoor.stone.json"),
    include_str!("../entities/floor.wood.json"),
    include_str!("../entities/ceiling.plaster.json"),
    include_str!("../entities/interiors.json"),
    include_str!("../entities/reveal.concrete.json"),
    include_str!("../entities/room.basic.json"),
    include_str!("../entities/passage.json"),
    include_str!("../entities/door.plain.json"),
    include_str!("../entities/door.wood.json"),
    include_str!("../entities/door.frosted.json"),
    include_str!("../entities/door.frosted.left.json"),
    include_str!("../entities/door.frosted.right.json"),
    include_str!("../entities/door.sliding.json"),
    include_str!("../entities/door.sliding.leaf.json"),
    include_str!("../entities/door.hinged.json"),
    include_str!("../entities/door.hinged.leaf.json"),
    include_str!("../entities/windows.json"),
    include_str!("../entities/trim.metal.json"),
    include_str!("../entities/trim.wood.json"),
    include_str!("../entities/trim.painted.json"),
    include_str!("../entities/trim.station.json"),
    include_str!("../entities/window.wood.json"),
    include_str!("../entities/window.frame.wood.json"),
    include_str!("../entities/glass.window.json"),
    include_str!("../entities/glass.frosted.json"),
    include_str!("../entities/lamp.ceiling.dome.json"),
    include_str!("../entities/lamp.ceiling.dome.model.json"),
    include_str!("../entities/lamp.wall.cage.json"),
    include_str!("../entities/lamp.wall.cage.model.json"),
    include_str!("../entities/ceiling.wood.json"),
    include_str!("../entities/floor.wood.planks.json"),
    include_str!("../entities/ceiling.metal.json"),
    include_str!("../entities/floor.metal.json"),
    include_str!("../entities/stairs.wood.json"),
    include_str!("../entities/ladder.metal.json"),
    include_str!("../entities/ladder.metal.model.json"),
];

const MAPS: &[&str] = &[include_str!("../maps/d1_trainstation_02_ext.jsonc")];

/// Building-block descriptors by id.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    templates: templates::Templates,
    descriptors: BTreeMap<String, Descriptor>,
}

impl Catalog {
    /// Every descriptor `d` names is there, and its parts go together; else what is wrong.
    fn check_parts(&self, d: &Descriptor) -> Result<(), String> {
        let known = |found: bool, what: &str, id: &str| match found {
            true => Ok(()),
            false => Err(format!("names unknown {what} {id}")),
        };
        let entity = |id: &String| known(self.entity(id).is_some(), "entity", id);
        let panel = |id: &String| known(self.panel(id).is_some(), "panel", id);
        match d {
            Descriptor::Opening(o) => {
                let glass = |id: &String| known(self.glass(id).is_some(), "glass", id);
                let leaf = |id: &String| known(self.leaf(id).is_some(), "leaf", id);
                o.entities.iter().try_for_each(entity)?;
                o.glass.iter().try_for_each(glass)?;
                o.leaf.iter().try_for_each(leaf)?;
                if let Some(h) = &o.handle {
                    if o.leaf.is_some() {
                        h.check(self)?;
                    } else {
                        h.check_model(&o.entities, self)?;
                    }
                }
                Ok(())
            }
            Descriptor::Ladder(l) => l.entities.iter().try_for_each(entity),
            Descriptor::Fixture(f) => {
                f.entities.iter().try_for_each(entity)?;
                for (n, part) in f.parts.iter().enumerate() {
                    part.check().map_err(|e| format!("part {n}: {e}"))?;
                }
                f.check_look(f.look, self)?;
                let own = (f.circuit.as_ref(), f.off.as_ref(), f.health);
                f.check_lamp(own, !f.off_look.is_none(), self)
            }
            Descriptor::Stairs(s) => [&s.treads, &s.risers, &s.sides]
                .into_iter()
                .try_for_each(panel),
            Descriptor::Room(r) => [&r.floor, &r.ceiling, &r.walls, &r.reveal]
                .into_iter()
                .try_for_each(|id| panel(id).and_then(|()| self.finishes(id))),
            Descriptor::Leaf(l) => {
                panel(&l.edge)?;
                l.handle.iter().try_for_each(|h| h.check(self))?;
                l.picture.iter().try_for_each(|p| p.check())?;
                let mut glass = l.windows.iter().filter_map(|w| w.glass.as_ref());
                glass.try_for_each(|id| known(self.glass(id).is_some(), "glass", id))
            }
            Descriptor::Window(w) => w.check(self),
            Descriptor::Entity(e) => e.check_closed_bounds().and_then(|()| e.check_look()),
            Descriptor::Panel(_) | Descriptor::Glass(_) => Ok(()),
        }
    }
    /// Refuses a panel whose look is see-through where it covers a wall of the map or a room,
    /// which has nothing behind it.
    pub(crate) fn finishes(&self, id: &str) -> Result<(), String> {
        let shown = self.panel(id).map_or("", |p| &p.material);
        hl2_map_edit::edit::covers(shown).map_err(|e| format!("panel {id}: {e}"))
    }
    pub fn panel(&self, id: &str) -> Option<&Panel> {
        match self.descriptors.get(id)? {
            Descriptor::Panel(p) => Some(p),
            _ => None,
        }
    }
    pub fn fixture(&self, id: &str) -> Option<&Fixture> {
        match self.descriptors.get(id)? {
            Descriptor::Fixture(f) => Some(f),
            _ => None,
        }
    }
    pub fn window(&self, id: &str) -> Option<&WindowKit> {
        match self.descriptors.get(id)? {
            Descriptor::Window(w) => Some(w),
            _ => None,
        }
    }
    pub fn glass(&self, id: &str) -> Option<&GlassKit> {
        match self.descriptors.get(id)? {
            Descriptor::Glass(g) => Some(g),
            _ => None,
        }
    }
    pub fn leaf(&self, id: &str) -> Option<&LeafKit> {
        match self.descriptors.get(id)? {
            Descriptor::Leaf(l) => Some(l),
            _ => None,
        }
    }
    pub fn opening(&self, id: &str) -> Option<&Opening> {
        match self.descriptors.get(id)? {
            Descriptor::Opening(o) => Some(o),
            _ => None,
        }
    }
    pub fn entity(&self, id: &str) -> Option<&EntityKit> {
        match self.descriptors.get(id)? {
            Descriptor::Entity(e) => Some(e),
            _ => None,
        }
    }
    pub fn stairs(&self, id: &str) -> Option<&StairsKit> {
        match self.descriptors.get(id)? {
            Descriptor::Stairs(s) => Some(s),
            _ => None,
        }
    }
    pub fn ladder(&self, id: &str) -> Option<&LadderKit> {
        match self.descriptors.get(id)? {
            Descriptor::Ladder(l) => Some(l),
            _ => None,
        }
    }
    pub fn room(&self, id: &str) -> Option<&RoomKit> {
        match self.descriptors.get(id)? {
            Descriptor::Room(r) => Some(r),
            _ => None,
        }
    }
}

/// A parsed, validated set of descriptors and map files, with the texts it came from (so one
/// can be replaced and the whole set checked again).
#[derive(Clone)]
pub struct Library {
    catalog: Catalog,
    maps: Vec<MapExtension>,
    /// The style in use, in lower case.
    style: String,
    sources: Sources,
}

#[derive(Clone, Default)]
struct Sources {
    descriptors: Vec<String>,
    maps: Vec<String>,
}

/// Refuses reflection keys and circuits that two files of the same game and map both set.
fn check_overlaps(maps: &[&MapExtension]) -> Result<(), String> {
    for (i, a) in maps.iter().enumerate() {
        for b in &maps[i + 1..] {
            if !a.is_for(&b.game, &b.map) {
                continue;
            }
            if let Some(key) = a
                .reflections
                .keys()
                .find(|k| b.reflections.contains_key(*k))
            {
                return Err(format!(
                    "reflection {key} is set by both {} and {}",
                    a.stem(),
                    b.stem()
                ));
            }
            if let Some(key) = a.shared(b) {
                return Err(format!(
                    "{key} is set by both {} and {}",
                    a.stem(),
                    b.stem()
                ));
            }
            if let Some(name) = a.circuits.keys().find(|k| b.circuits.contains_key(*k)) {
                let (a, b) = (a.stem(), b.stem());
                return Err(format!("circuit {name} is in both {a} and {b}"));
            }
        }
    }
    Ok(())
}

impl Library {
    pub fn parse(descriptors: &[&str], maps: &[&str]) -> Result<Self, String> {
        let catalog = Catalog::parse(descriptors)?;
        let mut parsed = maps
            .iter()
            .map(|m| json::parse::<MapExtension>(m).map_err(|e| format!("map extension: {e}")))
            .collect::<Result<Vec<_>, _>>()?;
        for map in &mut parsed {
            map.prepare(&catalog)
                .map_err(|e| format!("{}: {e}", map.stem()))?;
        }
        check_overlaps(&parsed.iter().collect::<Vec<_>>())?;
        let own = |texts: &[&str]| texts.iter().map(|t| (*t).to_owned()).collect();
        Ok(Self {
            catalog,
            maps: parsed,
            style: styles::DEFAULT.to_owned(),
            sources: Sources {
                descriptors: own(descriptors),
                maps: own(maps),
            },
        })
    }
    /// The text of the map file that is the same file as `file`, if the set has it.
    fn source_of(&self, file: &MapExtension) -> Option<String> {
        self.maps
            .iter()
            .position(|m| m.same_file(file))
            .and_then(|i| self.sources.maps.get(i).cloned())
    }
    /// Takes a map file's new text (`None`: the file is gone) without checking the rest again.
    fn set_source(&mut self, file: &MapExtension, text: Option<&str>) -> Result<(), String> {
        let new = text.map(json::parse::<MapExtension>).transpose();
        let new = new.map_err(|e| format!("{}: {e}", file.stem()))?;
        let mut new = new;
        if let Some(map) = &mut new {
            map.prepare(&self.catalog)?;
        }
        let known = self.maps.iter().position(|m| m.same_file(file));
        if let Some(i) = known {
            self.maps.remove(i);
            self.sources.maps.remove(i);
        }
        if let (Some(new), Some(text)) = (new, text) {
            let at = known.unwrap_or(self.maps.len());
            self.maps.insert(at, new);
            self.sources.maps.insert(at, text.to_owned());
        }
        Ok(())
    }
    /// The placed brushes of a map.
    fn placed(&self, game: &str, map: &str) -> Vec<hl2_map_edit::entity::Placed> {
        let files = self.maps.iter().filter(|m| m.is_for(game, map));
        files.flat_map(|m| m.placed.iter().cloned()).collect()
    }
    /// The names of the map files.
    fn files(&self) -> impl Iterator<Item = String> {
        self.maps.iter().map(MapExtension::stem)
    }
    /// How many descriptors and map files the set holds.
    pub fn counts(&self) -> (usize, usize) {
        (self.catalog.descriptors.len(), self.maps.len())
    }
}

/// The plugin's contributor. The game starts with [`MapExtensions::unloaded`], which changes no
/// map; the `map_ext` command loads map files while the game runs (see `live`), and the running
/// map follows.
pub struct MapExtensions {
    bakes: Arc<bake::Cache>,
    state: std::sync::Mutex<live::State>,
}

impl MapExtensions {
    /// The built-in descriptors and no map file.
    pub fn unloaded() -> Result<Self, String> {
        Self::parse(DESCRIPTORS, &[])
    }
    /// The built-in descriptors and map files.
    pub fn builtin() -> Result<Self, String> {
        Self::parse(DESCRIPTORS, MAPS)
    }
    pub fn parse(descriptors: &[&str], maps: &[&str]) -> Result<Self, String> {
        Library::parse(descriptors, maps).map(Self::of)
    }
    /// For tests of shapes: builds everything and bakes no light, which takes most of the time.
    #[cfg(test)]
    pub(crate) fn dark(self) -> Self {
        Self {
            bakes: Arc::new(bake::Cache::dark()),
            ..self
        }
    }
    pub(crate) fn of(library: Library) -> Self {
        Self {
            bakes: Arc::default(),
            state: std::sync::Mutex::new(live::State::new(library)),
        }
    }
}

/// The contributor's id.
const ID: &str = "hl2-map-extensions";

impl WorldExtension for MapExtensions {
    fn id(&self) -> &str {
        ID
    }
    fn extend(&self, game: &str, map: &str, world: &mut World, models: &dyn ModelShapes) -> usize {
        let library = self.current();
        let applied = library.apply((game, map), world, (&self.bakes, models));
        let edits = applied.edits;
        self.note_edits((game, map), library, applied);
        edits
    }
    fn rigged(&self, world: &mut World, models: &dyn ModelClips) {
        ladder_climb::grant(world, models);
        press::grant(world, models);
    }
}

/// What applying a map's files came to.
#[derive(Default)]
pub(crate) struct Applied {
    edits: usize,
    /// Console lines about edits that failed.
    problems: Vec<String>,
    /// The baked light of the map brushes that were lifted, by placed brush id.
    light: BTreeMap<u32, Vec<Lit>>,
    /// How many pairs of doors let through only what is too little to see.
    faint: usize,
    /// The brushes that the style in use added or changed.
    styled: BTreeSet<usize>,
}

impl Library {
    /// Applies the map's files: each one's buildings, then its brush edits, with the `edits`
    /// file last (the `brush` commands name brushes as the world stands after the others). What
    /// the style in use adds follows, and then its materials go over everything: no light is
    /// made anew for these.
    /// Each is lit before the next, so that a change to the `edits` file leaves the light of the
    /// others as it was kept.
    fn apply(
        &self,
        (game, map): (&str, &str),
        world: &mut World,
        (bakes, models): (&bake::Cache, &dyn ModelShapes),
    ) -> Applied {
        let own = self.maps.iter().zip(&self.sources.maps);
        let mut files: Vec<(&MapExtension, &str)> = own.map(|(m, t)| (m, t.as_str())).collect();
        files.sort_by_key(|(m, _)| m.name.eq_ignore_ascii_case(format::EDITS));
        let own = files.len();
        files.extend(self.added());
        let installed = world.reflections.clone();
        let mut applied = Applied::default();
        // All that the light of a file's changes comes from.
        let mut made = DefaultHasher::new();
        (game, map).hash(&mut made);
        for text in &self.sources.descriptors {
            bake::source(text).hash(&mut made);
        }
        bake::hash_lights(world, &mut made);
        let mut plain = None;
        for (i, (file, text)) in files.into_iter().enumerate() {
            if !file.is_for(game, map) {
                continue;
            }
            if i >= own && plain.is_none() {
                plain = Some((world.brushes.clone(), world.brush_side_materials.clone()));
            }
            Some(bake::source(text)).hash(&mut made);
            for (key, value) in &file.reflections {
                world.reflections.insert(key.clone(), *value);
                applied.edits += 1;
            }
            let relights = !file.buildings.is_empty()
                || !file.models.is_empty()
                || !file.brushes.sky.is_empty()
                || file.brushes.iter().any(|edit| edit.relights(world));
            let before = bake::Before::new(world, relights);
            let (edits, uncut, leaves) =
                compose::apply(file, file.local.as_deref().unwrap_or(&self.catalog), world);
            applied.edits += edits;
            applied.problems.extend(uncut);
            applied.edit_sky(file, world);
            let clashes = circuits::wire(&file.circuits, world, before.entities());
            applied.problems.extend(clashes);
            let unguarded = breaks::guard(world, before.entities(), models);
            applied.problems.extend(unguarded);
            let shapeless = switches::fit(world, before.entities(), &file.circuits, models);
            applied.problems.extend(shapeless);
            let sides = applied.edit_brushes(file, world);
            let lent = leaf::lend(world, &leaves);
            let (moved, faint) = bake::light(world, models, (&before, bakes, made.finish()));
            applied.faint += faint;
            leaf::take_back(world, &lent);
            world.surfaces.extend(moved);
            if !before.is_same(world) {
                overlays::follow(world, &before.surfaces, &sides);
            }
        }
        if let Some((brushes, materials)) = plain {
            let shape = |b: &modkit_core::Brush| {
                let planes = b.planes.iter().map(|p| (p.normal, p.distance));
                (b.contents, planes.collect::<Vec<_>>())
            };
            let other = |i: &usize| {
                brushes.get(*i).map(shape) != world.brushes.get(*i).map(shape)
                    || materials.get(*i) != world.brush_side_materials.get(*i)
            };
            applied.styled = (0..world.brushes.len()).filter(other).collect();
            // A side may show the same material otherwise.
            let added = self.added().filter(|(file, _)| file.is_for(game, map));
            let named = added.flat_map(|(file, _)| file.brushes.iter());
            let named =
                named.filter_map(|edit| hl2_map_edit::edit::named(world, edit.brush()?).ok());
            applied.styled.extend(named);
        }
        let on = (game, map);
        applied.edits += self.reflect(on, world, &installed);
        applied.edits += self.materials(game, map).dress(world);
        let (outdoors, notes) = self.outdoors(game, map).apply(world);
        applied.edits += outdoors;
        applied.problems.extend(notes);
        applied
    }
}

impl Applied {
    /// Makes a file's brush edits of the 3D skybox, on its copy as seen from the map.
    fn edit_sky(&mut self, file: &MapExtension, world: &mut World) {
        if file.brushes.sky.is_empty() {
            return;
        }
        let failed = |i: usize, e: &str| {
            let file = file.stem();
            format!("map_ext: {file} skybox brush edit {}: {e}", i + 1)
        };
        let found = miniature::within(world, |sky| {
            let mut sides = overlays::Sides::default();
            for (i, edit) in file.brushes.sky.iter().enumerate() {
                match sides.edit(sky, edit) {
                    Ok(n) => self.edits += n,
                    Err(e) => self.problems.push(failed(i, &e)),
                }
            }
            sides
        });
        if !found {
            self.problems.push(failed(0, miniature::NO_SKY));
        }
    }

    /// Makes a file's brush edits. One that fails is reported and skipped.
    fn edit_brushes(&mut self, file: &MapExtension, world: &mut World) -> overlays::Sides {
        let mut sides = overlays::Sides::default();
        for (i, edit) in file.brushes.iter().enumerate() {
            if let Edit::Remove { brush } = edit {
                // Lifted out: its light goes with it, so it is read before the brush goes.
                let lifted = file.placed.iter().filter(|p| p.lifted == Some(*brush));
                if let Some(p) = lifted.min_by_key(|p| (self.light.contains_key(&p.id), p.id)) {
                    let light = hl2_map_edit::lift::light(world, *brush);
                    self.light.entry(p.id).or_insert(light);
                }
            }
            match sides.edit(world, edit) {
                Ok(n) => self.edits += n,
                Err(e) => self.problems.push(format!(
                    "map_ext: {} brush edit {}: {e}",
                    file.stem(),
                    i + 1
                )),
            }
        }
        sides
    }
}

/// Registers the `map_ext` and `brush_*` console commands.
pub fn register(extensions: &mut hl2_ui::extensions::Extensions) -> Result<(), String> {
    extensions.commands(&[command::spec()])?;
    extensions.commands(brush_commands::SPECS)
}
