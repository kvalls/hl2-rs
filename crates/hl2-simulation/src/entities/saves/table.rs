//! Staging data for the common entity state, independent of the live game.
//! Prepare the authored entities in order, then stage each runtime definition,
//! including deleted objects. The host checks the map revision before staging.
use super::IoSnapshot;
use crate::entities::{MapLoad, Parent, Scene, State};
use crate::globals::Globals;
use anyhow::{ensure, Result};
use glam::{Quat, Vec3};
use modkit_core::{Entity, World};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntitySnapshot {
    io: IoSnapshot,
    globals: Globals,
    authored: u32,
    entities: Vec<Record>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    definition: Entity,
    origin: Vec3,
    rotation: Quat,
    base_origin: Vec3,
    base_rotation: Quat,
    parent: Option<Link>,
    killed: bool,
    visible: bool,
    enabled: bool,
    locked: bool,
    not_solid: bool,
    solid_unseen: bool,
    solid_attached: bool,
    value: f32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    entity: u32,
    attachment: Option<String>,
    origin: Vec3,
    rotation: Quat,
}

impl Link {
    fn capture(parent: &Parent) -> Result<Self> {
        Ok(Self {
            entity: u32::try_from(parent.entity)?,
            attachment: parent.attachment.clone(),
            origin: parent.origin,
            rotation: parent.rotation,
        })
    }

    fn resolve(&self, slots: &[usize]) -> Parent {
        Parent::from_local(
            slots[self.entity as usize],
            self.attachment.clone(),
            self.origin,
            self.rotation,
        )
    }
}

impl Record {
    fn capture(definition: &Entity, state: &State) -> Result<Self> {
        Ok(Self {
            definition: definition.clone(),
            origin: state.origin,
            rotation: state.rotation,
            base_origin: state.base_origin,
            base_rotation: state.base_rotation,
            parent: state.parent.as_ref().map(Link::capture).transpose()?,
            killed: state.killed,
            visible: state.visible,
            enabled: state.enabled,
            locked: state.locked,
            not_solid: state.not_solid,
            solid_unseen: state.solid_unseen,
            solid_attached: state.solid_attached,
            value: state.value,
        })
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            self.origin.is_finite()
                && self.rotation.is_normalized()
                && self.base_origin.is_finite()
                && self.base_rotation.is_normalized(),
            "invalid entity transform"
        );
        ensure!(self.value.is_finite(), "invalid entity value");
        if let Some(link) = &self.parent {
            ensure!(
                link.origin.is_finite() && link.rotation.is_normalized(),
                "invalid parent offset"
            );
        }
        Ok(())
    }

    fn apply(&self, state: &mut State, slots: &[usize]) {
        state.origin = self.origin;
        state.rotation = self.rotation;
        state.base_origin = self.base_origin;
        state.base_rotation = self.base_rotation;
        state.killed = self.killed;
        state.visible = self.visible;
        state.enabled = self.enabled;
        state.locked = self.locked;
        state.not_solid = self.not_solid;
        state.solid_unseen = self.solid_unseen;
        state.solid_attached = self.solid_attached;
        state.value = self.value;
        state.parent = self.parent.as_ref().map(|link| link.resolve(slots));
    }
}

impl EntitySnapshot {
    /// Capture after the tick, using the original entity count before runtime spawns.
    pub fn capture(
        world: &World,
        scene: &Scene,
        game: &str,
        tick: u64,
        authored: usize,
    ) -> Result<Self> {
        ensure!(world.name == scene.map, "wrong world");
        ensure!(
            world.entities.len() == scene.states.len(),
            "incomplete scene"
        );
        let block = Self {
            io: IoSnapshot::capture(scene, game, tick)?,
            globals: scene.globals.clone(),
            authored: u32::try_from(authored)?,
            entities: world
                .entities
                .iter()
                .zip(&scene.states)
                .map(|(e, s)| Record::capture(e, s))
                .collect::<Result<_>>()?,
        };
        block.validate()?;
        Ok(block)
    }

    pub fn clock(&self) -> (u64, f64) {
        self.io.clock()
    }

    /// Check the saved graph without recursive descent. Parent poses can be followed
    /// recursively later, so even a cycle among currently killed entities is invalid.
    fn validate(&self) -> Result<()> {
        let n = self.entities.len();
        ensure!(
            self.authored as usize <= n && n == self.io.outputs.len(),
            "invalid entity count"
        );
        let mut marks = vec![0_u8; n]; // 0 unseen, 1 current path, 2 complete
        let mut path = Vec::new();
        for (start, record) in self.entities.iter().enumerate() {
            record.validate()?;
            let mut slot = start;
            while marks[slot] != 2 {
                ensure!(marks[slot] == 0, "cyclic entity parent");
                marks[slot] = 1;
                path.push(slot);
                let Some(link) = &self.entities[slot].parent else {
                    break;
                };
                slot = link.entity as usize;
                ensure!(slot < n, "missing parent");
            }
            for slot in path.drain(..) {
                marks[slot] = 2;
            }
        }
        Ok(())
    }

    /// Check the freshly loaded map and return the runtime creation records in save order.
    /// Keep surviving entities in creation order. Deleted slots may move, so retain the mapping.
    pub fn runtime_entities(
        &self,
        world: &World,
        game: &str,
    ) -> Result<impl Iterator<Item = &Entity>> {
        self.io.validate()?;
        self.validate()?;
        ensure!(
            self.io.game == game && self.io.map == world.name,
            "wrong game or map"
        );
        ensure!(
            world.entities.len() == self.authored as usize,
            "wrong authored count"
        );
        for (e, saved) in world.entities.iter().zip(&self.entities) {
            ensure!(
                e.properties == saved.definition.properties,
                "different map entity"
            );
        }
        Ok(self.entities[world.entities.len()..]
            .iter()
            .map(|r| &r.definition))
    }

    /// Install into a separate candidate after registering every entity. Other blocks
    /// still have to restore movement, animation, physics, timers and class-specific state.
    pub fn restore_into(
        &self,
        world: &World,
        scene: &mut Scene,
        game: &str,
        slots: &[usize],
    ) -> Result<()> {
        self.validate()?;
        let count = self.entities.len();
        ensure!(
            world.name == scene.map
                && world.entities.len() == count
                && scene.states.len() == count
                && slots.len() == count,
            "incomplete candidate"
        );
        let mut previous_live = None;
        for (i, (&slot, saved)) in slots.iter().zip(&self.entities).enumerate() {
            ensure!(
                i >= self.authored as usize || i == slot,
                "authored slot moved"
            );
            // Named, class and wildcard inputs resolve at delivery in world order.
            // Remapping their direct references alone cannot preserve that order.
            if !saved.killed {
                ensure!(
                    previous_live.is_none_or(|id| id < slot),
                    "entity delivery order changed"
                );
                previous_live = Some(slot);
            }
            ensure!(
                world
                    .entities
                    .get(slot)
                    .is_some_and(|e| e.properties == saved.definition.properties),
                "different staged entity"
            );
        }
        // The I/O block validates the slot permutation and all remaining references
        // before any writes. After that point the common state has no fallible checks.
        self.io.restore_into(scene, game, slots)?;
        for (&slot, saved) in slots.iter().zip(&self.entities) {
            saved.apply(&mut scene.states[slot], slots);
        }
        scene.globals = self.globals.clone();
        scene.arm_logic_autos(MapLoad::SavedGame);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
