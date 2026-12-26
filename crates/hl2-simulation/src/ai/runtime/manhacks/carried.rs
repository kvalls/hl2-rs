//! The manhack in a cop's hand (SDK npc_metropolice.cpp OnAnimEventStartDeployManhack,
//! OnAnimEventDeployManhack, ReleaseManhack).

use super::super::super::host::yaw_of;
use super::super::super::manhack::{BumpMarks, Manhack};
use super::super::super::state::NpcState;
use super::super::{AiClass, AiRuntime, GRAVITY};
use super::{contact, Air};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::World;

const HAND: &str = "LHand";
/// The throw: straight up at this speed, and up to this far to either side.
const UP: f32 = 250.;
const ASIDE: f32 = 16.;

/// A packed manhack: in the hand it goes where that goes, let go it falls. Returns the cop with it
/// when he died with it in his hand.
pub(super) fn hangs(
    m: &mut Manhack,
    air: &Air,
    scene: &mut Scene,
    marks: &mut BumpMarks,
) -> Option<(usize, usize)> {
    if m.falls {
        let dt = (scene.time - m.last_step).clamp(0., 0.1) as f32;
        m.body.z -= GRAVITY * dt;
        m.hover.velocity = m.body;
        contact::carry(m, air, scene, marks);
    }
    let holder = scene.states[air.id].parent.as_ref().map(|p| p.entity);
    let cop = holder.filter(|&cop| m.carried && scene.states[cop].killed)?;
    Some((cop, air.id))
}

impl AiRuntime {
    /// The host made the manhack a cop took off his belt: it hangs in his hand.
    pub fn hand_manhack(&mut self, world: &World, scene: &mut Scene, cop: usize, manhack: usize) {
        let actor = self.actors.get_mut(&cop);
        let Some(cop_mind) = actor.and_then(|actor| actor.class.cop_mut()) else {
            return;
        };
        cop_mind.manhacks.in_hand = Some(manhack);
        scene.set_parent(world, manhack, cop, Some(HAND.into()), false);
        self.npc_ids = None;
    }

    pub(in crate::ai::runtime) fn throw_manhack(&mut self, scene: &mut Scene, cop: usize) {
        let actor = self.actors.get_mut(&cop);
        let cop_mind = actor.and_then(|actor| actor.class.cop_mut());
        let Some(manhack) = cop_mind.and_then(|mind| mind.manhacks.in_hand.take()) else {
            return;
        };
        let (sin, cos) = yaw_of(scene, cop).to_radians().sin_cos();
        let aside = ASIDE * (2. * self.random() - 1.);
        let velocity = Vec3::new(cos + sin * aside, sin - cos * aside, UP);
        self.release_manhack(scene, (cop, manhack), velocity);
    }

    /// ReleaseManhack: it is on its own, with the cop's enemy and in his squad.
    pub(super) fn release_manhack(
        &mut self,
        scene: &mut Scene,
        (cop, manhack): (usize, usize),
        velocity: Vec3,
    ) {
        let now = scene.time;
        let Some(owner) = self.actors.get(&cop) else {
            return;
        };
        let (enemy, enemies) = (owner.npc.enemy, owner.npc.enemies.clone());
        let squad = owner.squad.clone().or_else(|| owner.squad_name.clone());
        let Some(actor) = self.actors.get_mut(&manhack) else {
            return;
        };
        let AiClass::Manhack(m) = &mut actor.class else {
            return;
        };
        scene.states[manhack].parent = None;
        (m.carried, m.waits, m.falls) = (false, false, true);
        (m.body, m.last_step) = (velocity, now);
        if enemy.is_some() {
            actor.npc.enemies = enemies;
            actor.npc.set_enemy(enemy, now);
            actor.npc.set_state(NpcState::Combat);
        }
        actor.npc.schedule = None;
        actor.squad_name = squad;
        actor.next_think = now;
    }
}
