//! Placed brushes in the game: brush entities spawned from the console, each with the record it
//! is built from. A command changes the record, the live entity and the map's `edits` file;
//! a map load spawns the file's records the same way, and `undo` puts records back live.

use super::Live;
use super::brush::Done;
use crate::styles::Materials;
use hl2_bevy::extensions::Context;
use hl2_bevy::gameplay::Gameplay;
use hl2_bevy::simulation::Simulation;
use hl2_map_edit::baked::Lit;
use hl2_map_edit::edit::Bounds;
use hl2_map_edit::entity::{BrushEntity, Painting, Placed, Pose, Size};
use modkit_core::BrushModel;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A live placed brush and its record.
struct Held {
    entity: usize,
    record: Placed,
    skin: Skin,
}

/// The baked light a lifted brush keeps; empty for others.
type Light = Arc<[Lit]>;

/// What a placed brush has beside its record: its light, and what the style in use shows in place
/// of its materials.
#[derive(Clone, Default, PartialEq)]
struct Skin {
    light: Light,
    materials: Arc<Materials>,
}

impl Skin {
    fn model(&self, record: &Placed) -> BrushModel {
        let mut model = record.model(&self.light);
        self.materials.paint(&mut model.surfaces);
        model
    }
}

/// The placed brushes of the map on screen.
#[derive(Default)]
pub(super) struct PlacedBrushes {
    held: Vec<Held>,
    /// The light of every lifted brush, by record id: one `kill` removed can come back.
    light: BTreeMap<u32, Light>,
    materials: Arc<Materials>,
    /// A map was installed and its records are still to be spawned.
    restore: bool,
}

impl PlacedBrushes {
    /// The old map's entities are gone with it.
    pub(super) fn map_installed(&mut self) {
        self.held.clear();
        self.light.clear();
        self.restore = true;
    }

    /// What the brush of a record has beside it: the light it had in the map, if it was lifted.
    fn skin(&self, id: u32) -> Skin {
        Skin {
            light: self.light.get(&id).cloned().unwrap_or_default(),
            materials: self.materials.clone(),
        }
    }

    fn of(&mut self, entity: usize) -> Result<&mut Held, String> {
        let held = self.held.iter_mut().find(|held| held.entity == entity);
        held.ok_or_else(|| {
            format!("brush: entity {entity} is not a placed brush; brush_list shows them")
        })
    }
}

/// The map to change and the simulation with its physics.
fn live<'a>(
    context: &'a mut Context<'_>,
) -> Result<(&'a mut Gameplay, &'a mut Simulation), String> {
    let game = context.gameplay.as_deref_mut();
    let game = game.ok_or("brush: no gameplay map")?;
    Ok((game, context.simulation))
}

fn point(p: [f32; 3]) -> String {
    p.map(|v| v.to_string()).join(" ")
}

fn spawned(
    (record, skin): (Placed, Skin),
    (game, sim): (&mut Gameplay, &mut Simulation),
) -> Result<Held, String> {
    let entity = game
        .insert_brush_entity(skin.model(&record), record.entity(), &mut sim.physics)
        .map_err(|e| format!("brush_spawn: {e}"))?;
    Ok(Held {
        entity,
        record,
        skin,
    })
}

impl Held {
    /// Gives the live entity the pose and shape of `record`, which becomes its own.
    fn change_to(
        &mut self,
        record: Placed,
        (game, sim): (&mut Gameplay, &mut Simulation),
    ) -> Result<(), String> {
        if !self.record.same_shape(&record) {
            game.reshape_brush_entity(self.entity, &mut sim.physics, |_| {
                Ok(self.skin.model(&record))
            })?;
            self.record = Placed {
                origin: self.record.origin,
                angles: self.record.angles,
                ..record.clone()
            };
        }
        if (self.record.origin, self.record.angles) != (record.origin, record.angles) {
            let (origin, angles) = (record.origin.into(), record.angles.into());
            game.place_brush_entity(self.entity, Some(origin), Some(angles), &mut sim.physics)?;
        }
        self.record = record;
        Ok(())
    }

    fn line(&self) -> String {
        let record = &self.record;
        let mut materials: Vec<&str> = (record.sides.values())
            .map(|side| side.material.as_str())
            .collect();
        materials.sort_unstable();
        materials.dedup();
        let saved = match record.id {
            0 => "not saved".to_owned(),
            id => format!("placed {id}"),
        };
        format!(
            "entity {} ({saved}) at {}, angles {}, box {} to {}, {}",
            self.entity,
            point(record.origin),
            point(record.angles),
            point(record.min),
            point(record.max),
            materials.join(" ")
        )
    }
}

impl Live {
    /// Spawns the map's saved placed brushes once the map is in. Called every frame.
    pub(super) fn restore_placed(&mut self, context: &mut Context<'_>) {
        if !self.placed.restore || context.simulation.loading {
            return;
        }
        let Some(map) = context.gameplay.as_deref().map(|g| g.world.name.clone()) else {
            return;
        };
        self.placed.restore = false;
        let mut lines = self.follow_records(context, &map, |page| page);
        let count = self.placed.held.len();
        if count > 0 {
            lines.push(format!(
                "map_ext: {count} placed brushes; brush_list shows their entity ids"
            ));
        }
        if let Some(ui) = context.console.as_deref_mut() {
            lines.into_iter().for_each(|line| ui.source.log(line));
        }
    }

    /// Makes the placed brushes on `map` those of the set it was just built from: new records
    /// are spawned, changed ones follow in place, the rest stay. `page` gives the live number of
    /// a lightmap page of that build. Returns what could not be placed.
    pub(super) fn follow_records(
        &mut self,
        context: &mut Context<'_>,
        map: &str,
        page: impl Fn(usize) -> usize,
    ) -> Vec<String> {
        let light = self.extensions.lifted_light().into_iter();
        let light = light.map(|(id, mut light)| {
            light.iter_mut().for_each(|lit| lit.page = page(lit.page));
            (id, light.into())
        });
        self.placed.light = light.collect();
        let materials = self.extensions.shown_materials();
        if *self.placed.materials != materials {
            self.placed.materials = Arc::new(materials);
        }
        let mut records: BTreeMap<u32, Option<Placed>> = BTreeMap::new();
        for held in &self.placed.held {
            if held.record.id != 0 {
                records.insert(held.record.id, None);
            }
        }
        let now = self.extensions.placed(map);
        records.extend(now.into_iter().map(|record| (record.id, Some(record))));
        let mut lines = Vec::new();
        for (id, record) in records {
            if let Err(e) = self.follow_record(context, id, record) {
                lines.push(format!("{e}; placed brush {id} is left out"));
            }
        }
        lines
    }

    fn follow_record(
        &mut self,
        context: &mut Context<'_>,
        id: u32,
        record: Option<Placed>,
    ) -> Result<(), String> {
        for side in record.iter().flat_map(|record| record.sides.values()) {
            self.check_entity_material(Some(&side.material))?;
        }
        let skin = self.placed.skin(id);
        let held = self.placed.held.iter().find(|held| held.record.id == id);
        if held.is_some_and(|held| held.skin != skin) {
            self.put_back(context, id, None)?;
        }
        self.put_back(context, id, record).map(drop)
    }

    pub(super) fn list_placed(&self) -> Vec<String> {
        if self.placed.held.is_empty() {
            return vec!["brush: no placed brushes".into()];
        }
        self.placed.held.iter().map(Held::line).collect()
    }

    /// Creates a brush entity now: no reload, every other entity keeps its state.
    pub(super) fn spawn_placed(
        &mut self,
        context: &mut Context<'_>,
        (map, spec): (&str, &BrushEntity),
    ) -> Result<Vec<String>, String> {
        let record = Placed::from(spec);
        let checked = record.check();
        checked.map_err(|e| format!("brush_spawn: {e}"))?;
        let held = spawned((record, self.placed.skin(0)), live(context)?)?;
        let entity = held.entity;
        self.placed.held.push(held);
        let done = format!(
            "brush: spawned entity {entity}, {} to {}, {}",
            point(spec.min),
            point(spec.max),
            spec.material
        );
        Ok(vec![done + &self.store(map, entity)])
    }

    /// Turns a map brush into a placed one, standing where it stood and looking the same: its
    /// removal and its record are one stored change, which the running map follows.
    pub(super) fn lift(
        &mut self,
        context: &mut Context<'_>,
        (map, brush): (&str, Bounds),
    ) -> Result<String, String> {
        let (game, _) = live(context)?;
        let record = hl2_map_edit::lift::lift(&game.world, brush);
        let (record, _) = record.map_err(|e| format!("brush_lift: {e}"))?;
        for side in record.sides.values() {
            // Its record would keep what the style shows, whatever was under it.
            if self.placed.materials.shows(&side.material) {
                return Err(format!(
                    "brush_lift: the style in use shows {} in place of another material; map_ext reload shows the map without it",
                    side.material
                ));
            }
            self.check_entity_material(Some(&side.material))?;
        }
        let (id, file) = self.extensions.store_lifted(map, &record)?;
        Ok(format!(
            "brush: lifted at {}; saved in {file} as placed {id}",
            point(record.origin)
        ))
    }

    /// Removes a brush entity now, a placed one or the map's.
    pub(super) fn kill_brush(
        &mut self,
        context: &mut Context<'_>,
        (map, entity): (&str, usize),
    ) -> Result<Vec<String>, String> {
        let (game, sim) = live(context)?;
        game.remove_brush_entity(entity, &mut sim.physics)
            .map_err(|e| format!("brush_kill: {e}"))?;
        let held = self.placed.held.iter().position(|h| h.entity == entity);
        let saved = match held.map(|i| self.placed.held.remove(i).record.id) {
            None => MAPS_OWN.to_owned(),
            Some(0) => String::new(),
            Some(id) => saved(self.extensions.drop_placed(map, id)),
        };
        Ok(vec![format!("brush: killed entity {entity}{saved}")])
    }

    /// Moves or turns a brush entity now, a placed one or the map's.
    pub(super) fn pose_brush(
        &mut self,
        context: &mut Context<'_>,
        (map, pose): (&str, Pose),
    ) -> Result<Vec<String>, String> {
        let bad = |e| format!("brush: {e}");
        let (game, sim) = live(context)?;
        let saved = match self.placed.of(pose.entity) {
            Ok(held) => {
                let record = held.record.posed(pose);
                record.check().map_err(bad)?;
                held.change_to(record, (game, sim)).map_err(bad)?;
                self.store(map, pose.entity)
            }
            Err(_) => {
                let (origin, angles) = (pose.origin.map(Into::into), pose.angles.map(Into::into));
                game.place_brush_entity(pose.entity, origin, angles, &mut sim.physics)
                    .map_err(bad)?;
                MAPS_OWN.to_owned()
            }
        };
        let moved = pose.origin.map(|p| format!(" to {}", point(p)));
        let turned = pose.angles.map(|a| format!(" turned to {}", point(a)));
        Ok(vec![format!(
            "brush: entity {}{}{}{saved}",
            pose.entity,
            moved.unwrap_or_default(),
            turned.unwrap_or_default()
        )])
    }

    /// Resizes a placed brush now, to bounds about its own origin.
    pub(super) fn size_placed(
        &mut self,
        context: &mut Context<'_>,
        (map, size): (&str, Size),
    ) -> Result<Vec<String>, String> {
        let held = self.placed.of(size.entity)?;
        (held.record.sized(size))
            .and_then(|record| held.change_to(record, live(context)?))
            .map_err(|e| format!("brush_size: {e}"))?;
        Ok(vec![format!(
            "brush: entity {} sized {} to {} about its origin{}",
            size.entity,
            point(size.min),
            point(size.max),
            self.store(map, size.entity)
        )])
    }

    /// Paints a placed brush now; a material the map had not loaded shows once it is in.
    pub(super) fn paint_placed(
        &mut self,
        context: &mut Context<'_>,
        (map, painting): (&str, &Painting),
    ) -> Result<Vec<String>, String> {
        let held = self.placed.of(painting.entity)?;
        (held.record.painted(painting))
            .and_then(|record| held.change_to(record, live(context)?))
            .map_err(|e| format!("brush_paint: {e}"))?;
        let material = painting.material.as_ref().map(|m| format!(" with {m}"));
        Ok(vec![format!(
            "brush: entity {} painted on {}{}{}",
            painting.entity,
            painting.side,
            material.unwrap_or_default(),
            self.store(map, painting.entity)
        )])
    }

    /// Takes back the last stored change: at once for placed brushes, for others by building the
    /// map again.
    pub(super) fn undo(&mut self, context: &mut Context<'_>) -> Result<Done, String> {
        let map = context.gameplay.as_deref().map(|g| g.world.name.clone());
        let undone = self.extensions.undo(map.as_deref())?;
        let Some(changes) = undone.placed else {
            return Ok(Done::Edited(undone.line));
        };
        let mut lines = vec![undone.line];
        for (id, record) in changes {
            lines.push(match self.put_back(context, id, record) {
                Ok(line) => format!("brush_undo: {line}"),
                Err(e) => format!("brush_undo: placed brush {id}: {e}"),
            });
        }
        Ok(Done::Report(lines))
    }

    fn put_back(
        &mut self,
        context: &mut Context<'_>,
        id: u32,
        record: Option<Placed>,
    ) -> Result<String, String> {
        let (game, sim) = live(context)?;
        let held = self.placed.held.iter().position(|h| h.record.id == id);
        match (held, record) {
            (Some(i), Some(record)) => {
                let held = &mut self.placed.held[i];
                held.change_to(record, (game, sim))?;
                Ok(held.line())
            }
            (Some(i), None) => {
                let entity = self.placed.held[i].entity;
                game.remove_brush_entity(entity, &mut sim.physics)?;
                self.placed.held.remove(i);
                Ok(format!("entity {entity} is gone"))
            }
            (None, Some(record)) => {
                let held = spawned((record, self.placed.skin(id)), (game, sim))?;
                let line = held.line();
                self.placed.held.push(held);
                Ok(format!("back as {line}"))
            }
            (None, None) => Ok(format!("placed brush {id} was not on the map")),
        }
    }

    /// Saves the record of a live placed brush; says so, or why not.
    fn store(&mut self, map: &str, entity: usize) -> String {
        let extensions = self.extensions.clone();
        let Ok(held) = self.placed.of(entity) else {
            return String::new();
        };
        let stored = extensions.store_placed(map, &held.record);
        saved(stored.map(|(id, file)| {
            held.record.id = id;
            format!("{file} as placed {id}")
        }))
    }
}

/// Said of a change to a brush entity the map came with.
const MAPS_OWN: &str = " (the map's own: not saved)";

fn saved(stored: Result<String, String>) -> String {
    match stored {
        Ok(place) => format!("; saved in {place}"),
        Err(e) => format!("; NOT saved: {e}"),
    }
}
