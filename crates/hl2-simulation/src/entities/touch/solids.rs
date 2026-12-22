//! Solid brush entities and props that are neither NPCs nor VPhysics objects. They touch only
//! triggers that take everything (SF_TRIGGER_ALLOW_ALL, 0x40): where they stand when the trigger
//! becomes active, then each time they move (SDK physics_main.cpp FinishPushers:
//! PhysicsTouchTriggers for a mover and everything parented to it). d1_trainstation_04's
//! elevator takes its lighting origin from such a trigger; trams and vehicles set off others.
use super::{is_vphysics_class, Scene};
use crate::{brush_solidity, npc_makers::is_npc_class};
use glam::{Mat3, Vec3};
use modkit_core::{Entity, World};

fn is_solid(e: &Entity) -> bool {
    let class = e.class();
    let prop = class.starts_with("prop_") && e.get("solid").map(str::trim) != Some("0");
    (prop || brush_solidity::solid(e)) && !is_vphysics_class(class) && !is_npc_class(class)
}

impl Scene {
    /// Fills `list` with the solids, only those that moved since the last trigger pass when
    /// asked. A mover comes before what rides on it (natively d1_trainstation_04's train is the
    /// activator, not the elevator model it carries).
    pub(super) fn list_solids(&self, world: &World, moved: bool, list: &mut Vec<usize>) {
        list.clear();
        list.extend(
            (0..self.states.len())
                .filter(|&n| !(moved && self.resting(n)) && is_solid(self.ent(world, n))),
        );
        list.sort_by_key(|&n| self.carriers(n));
    }

    /// How many entities carry this one, one on the other (a loop of parents ends at eight).
    fn carriers(&self, mut n: usize) -> usize {
        let mut count = 0;
        while let Some(parent) = self.states[n].parent.as_ref().filter(|_| count < 8) {
            n = parent.entity;
            count += 1;
        }
        count
    }

    /// Whether the box around solid `n` meets the trigger's brushes (ClipRayToCollideable).
    pub(super) fn solid_touches(&self, world: &World, trigger: usize, n: usize) -> bool {
        self.solid_box(world, n)
            .is_some_and(|(center, half)| self.touches(world, trigger, center, half))
    }

    /// The box around a solid where it stands: center and half size.
    fn solid_box(&self, world: &World, n: usize) -> Option<(Vec3, Vec3)> {
        let model = self.ent(world, n).get("model").unwrap_or("");
        let (mins, maxs) = if let Some(id) = model.strip_prefix('*') {
            let id = id.parse::<usize>().ok()?;
            let model = world.brush_models.iter().find(|m| m.id == id)?;
            (model.mins, model.maxs)
        } else {
            let instance = world.model_instances.iter().find(|i| i.entity == Some(n))?;
            let pieces = world.model_collision.get(&instance.asset_key())?;
            pieces
                .iter()
                .flat_map(|piece| &piece.vertices)
                .fold((Vec3::MAX, Vec3::MIN), |(a, b), &v| (a.min(v), b.max(v)))
        };
        if mins.cmpgt(maxs).any() {
            return None;
        }
        let state = &self.states[n];
        let axes = Mat3::from_quat(state.rotation);
        let half = (maxs - mins) / 2.;
        let reach = axes.x_axis.abs() * half.x + axes.y_axis.abs() * half.y;
        Some((
            state.origin + axes * ((mins + maxs) / 2.),
            reach + axes.z_axis.abs() * half.z,
        ))
    }
}
