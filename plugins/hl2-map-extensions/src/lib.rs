//! Map extensions (optional, non-retail): per-map files that cut recognized facade openings
//! and compose rooms behind them from reusable building-block descriptors.
//!
//! Data is built into the plugin: `entities/*.json` descriptors and `maps/<map>_ext.json` files.

mod compose;
mod fixtures;
pub mod format;
pub mod geometry;
mod links;
mod placed;
mod storeys;
#[cfg(test)]
mod tests;

use format::{
    Descriptor, EntityKit, Fixture, GlassKit, LadderKit, MapExtension, Opening, Panel, RoomKit,
    StairsKit,
};
use modkit_core::World;
use modkit_core::world_extension::WorldExtension;
use std::collections::BTreeMap;

const DESCRIPTORS: &[&str] = &[
    include_str!("../entities/wall.plaster.json"),
    include_str!("../entities/floor.wood.json"),
    include_str!("../entities/ceiling.plaster.json"),
    include_str!("../entities/reveal.concrete.json"),
    include_str!("../entities/room.basic.json"),
    include_str!("../entities/door.plain.json"),
    include_str!("../entities/door.wood.json"),
    include_str!("../entities/window.wood.json"),
    include_str!("../entities/window.frame.wood.json"),
    include_str!("../entities/glass.window.json"),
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

const MAPS: &[&str] = &[include_str!("../maps/d1_trainstation_02_ext.json")];

/// Building-block descriptors by id.
#[derive(Default)]
pub struct Catalog {
    descriptors: BTreeMap<String, Descriptor>,
}

impl Catalog {
    pub fn parse(sources: &[&str]) -> Result<Self, String> {
        let mut descriptors = BTreeMap::new();
        for source in sources {
            let d: Descriptor =
                serde_json::from_str(source).map_err(|e| format!("descriptor: {e}"))?;
            if descriptors.insert(d.id().to_owned(), d.clone()).is_some() {
                return Err(format!("duplicate descriptor {}", d.id()));
            }
        }
        let catalog = Self { descriptors };
        for d in catalog.descriptors.values() {
            if let Descriptor::Opening(o) = d {
                for entity in &o.entities {
                    catalog
                        .entity(entity)
                        .ok_or(format!("opening {} names unknown entity {entity}", o.id))?;
                }
                if let Some(glass) = &o.glass {
                    catalog
                        .glass(glass)
                        .ok_or(format!("opening {} names unknown glass {glass}", o.id))?;
                }
            }
            if let Descriptor::Ladder(l) = d {
                for entity in &l.entities {
                    catalog
                        .entity(entity)
                        .ok_or(format!("ladder {} names unknown entity {entity}", l.id))?;
                }
            }
            if let Descriptor::Stairs(s) = d {
                for part in [&s.treads, &s.risers, &s.sides] {
                    catalog
                        .panel(part)
                        .ok_or(format!("stairs {} names unknown panel {part}", s.id))?;
                }
            }
            if let Descriptor::Fixture(f) = d {
                for entity in &f.entities {
                    catalog
                        .entity(entity)
                        .ok_or(format!("fixture {} names unknown entity {entity}", f.id))?;
                }
            }
            if let Descriptor::Room(kit) = d {
                for part in [&kit.floor, &kit.ceiling, &kit.walls, &kit.reveal] {
                    catalog
                        .panel(part)
                        .ok_or(format!("room {} names unknown panel {part}", kit.id))?;
                }
            }
        }
        Ok(catalog)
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
    pub fn glass(&self, id: &str) -> Option<&GlassKit> {
        match self.descriptors.get(id)? {
            Descriptor::Glass(g) => Some(g),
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

/// The plugin's contributor: the built-in descriptors and map files.
pub struct MapExtensions {
    catalog: Catalog,
    maps: Vec<MapExtension>,
}

impl MapExtensions {
    pub fn builtin() -> Result<Self, String> {
        Self::parse(DESCRIPTORS, MAPS)
    }
    pub fn parse(descriptors: &[&str], maps: &[&str]) -> Result<Self, String> {
        let catalog = Catalog::parse(descriptors)?;
        let maps = maps
            .iter()
            .map(|m| {
                serde_json::from_str::<MapExtension>(m).map_err(|e| format!("map extension: {e}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for map in &maps {
            for room in &map.rooms {
                check_room(room, &catalog)?;
            }
            for facade in &map.facades {
                for door in &facade.placed {
                    catalog
                        .opening(&door.opening)
                        .ok_or(format!("{}: unknown opening {}", facade.id, door.opening))?;
                }
                if let Some(glass) = &facade.glass {
                    catalog
                        .glass(glass)
                        .ok_or(format!("{}: unknown glass {glass}", facade.id))?;
                }
                if !facade.openings_px.is_empty() && facade.texture_px.is_none() {
                    return Err(format!("{}: openings_px needs texture_px", facade.id));
                }
                geometry::Facing::parse(&facade.normal)
                    .ok_or(format!("{}: bad normal {}", facade.id, facade.normal))?;
            }
        }
        Ok(Self { catalog, maps })
    }
}

impl WorldExtension for MapExtensions {
    fn id(&self) -> &str {
        "hl2-map-extensions"
    }
    fn extend(&self, game: &str, map: &str, world: &mut World) -> usize {
        self.maps
            .iter()
            .filter(|m| m.game.eq_ignore_ascii_case(game) && m.map.eq_ignore_ascii_case(map))
            .map(|m| compose::apply(m, &self.catalog, world))
            .sum()
    }
}

/// A room's references and storey layout: kits exist, floors rise inside the room, links are
/// stairs or ladders turned by a multiple of 90 and climb to a storey above their foot.
fn check_room(room: &format::Room, catalog: &Catalog) -> Result<(), String> {
    catalog
        .room(&room.room)
        .ok_or(format!("{}: unknown room kit {}", room.id, room.room))?;
    let fixtures = room
        .fixtures
        .iter()
        .chain(room.storeys.iter().flat_map(|s| &s.fixtures));
    for f in fixtures {
        catalog
            .fixture(&f.fixture)
            .ok_or(format!("{}: unknown fixture {}", room.id, f.fixture))?;
    }
    let panels = room
        .storeys
        .iter()
        .flat_map(|s| [&s.floor_panel, &s.ceiling_panel]);
    for panel in panels.chain([&room.ceiling_panel]).flatten() {
        catalog
            .panel(panel)
            .ok_or(format!("{}: unknown panel {panel}", room.id))?;
    }
    let mut below = room.min[2];
    for storey in &room.storeys {
        if storey.floor <= below || storey.floor >= room.max[2] {
            return Err(format!(
                "{}: storey floor {} out of order",
                room.id, storey.floor
            ));
        }
        below = storey.floor;
    }
    for link in &room.links {
        if catalog.stairs(&link.link).is_none() && catalog.ladder(&link.link).is_none() {
            return Err(format!(
                "{}: unknown stairs or ladder {}",
                room.id, link.link
            ));
        }
        if link.yaw.rem_euclid(90.) != 0. {
            return Err(format!(
                "{}: {} yaw must be a multiple of 90",
                room.id, link.link
            ));
        }
        if !room.storeys.iter().any(|s| s.floor > link.origin[2]) {
            return Err(format!("{}: {} has no storey above it", room.id, link.link));
        }
    }
    Ok(())
}
