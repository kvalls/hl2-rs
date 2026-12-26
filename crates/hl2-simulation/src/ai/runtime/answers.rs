//! What citizens, Barney and Alyx do when the player uses them (SDK npc_citizen17.cpp
//! CommanderUse and SimpleUse, npc_barney.cpp UseFunc), and what the actors of a scene say to
//! what he does around them (InterjectResponse, which d1_trainstation_05 sends).
//!
//! Not reconstructed: the squad that follows the player and what its members say when used
//! (d3_c17), and the answer of a citizen beside the one who puts a question.
use super::{speech, AiRuntime, PlayerState};
use crate::{entities::Scene, physics::Physics, player_use::ALLIES};
use modkit_core::World;
use source_assets::vpk::Vfs;
use std::collections::{BTreeMap, BTreeSet};

/// SF_CITIZEN_NOT_COMMANDABLE.
const NOT_COMMANDABLE: u32 = 0x10_0000;

impl AiRuntime {
    /// The runtime of a map that is being loaded, and the clips its answers move people with.
    pub fn load(world: &mut World, vfs: &Vfs) -> Self {
        let ai = Self::new(world, Some(vfs));
        let clips = ai.answer_clips(world);
        crate::actors::prepare_actor_animations(world, vfs, clips);
        ai
    }

    /// Per model of the map's own allies.
    fn answer_clips(&self, world: &World) -> BTreeMap<String, BTreeSet<String>> {
        let ally = |id: usize| {
            let entity = world.entities.get(id);
            entity.is_some_and(|e| ALLIES.contains(&e.class()))
        };
        let mut wanted = BTreeMap::new();
        for instance in &world.model_instances {
            if instance.entity.is_some_and(ally) {
                wanted
                    .entry(instance.asset_key())
                    .or_insert_with(|| self.ally.clips(speech::gender(&instance.model)));
            }
        }
        wanted
    }

    pub(super) fn companion_used(
        &mut self,
        id: usize,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        scene.fire(id, "OnPlayerUse", usize::MAX);
        let seen = super::requests::seen_by(player, id, world, scene, physics);
        let facts = scene.response_facts(world, id);
        let Some(speaker) = self.speaker(id, world, scene, (player, seen), &facts) else {
            return;
        };
        let mut random = self.rolls();
        let citizen = world.entities[id].class() == "npc_citizen";
        let answer = if citizen {
            self.ally.answer_use(&speaker, &mut random)
        } else {
            self.ally.speak_when_used(&speaker, &mut random)
        };
        // SelectPlayerUseSpeech answers true for a greeting and small talk alone.
        let chats = answer.as_ref().is_ok_and(|a| a.concept != "TLK_USE");
        self.utter(id, "TLK_USE", answer, world, scene);
        let flags = world.entities[id].get("spawnflags");
        let flags = flags.and_then(|f| f.trim().parse::<u32>().ok());
        let on_his_own = flags.is_some_and(|f| f & NOT_COMMANDABLE != 0)
            || scene.globals.is_on("gordon_precriminal");
        if citizen && !chats && on_his_own {
            scene.fire(id, "OnDenyCommanderUse", id);
        }
    }

    /// InterjectResponse: the first of the scene's actors, in random order, for whom the rules
    /// have an answer that his part leaves time for.
    pub(super) fn interject(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        let Some(asked) = scene.take_interjection() else {
            return;
        };
        let mut actors = asked.actors;
        while !actors.is_empty() {
            let slot = (self.random() * actors.len() as f32) as usize;
            let id = actors.swap_remove(slot.min(actors.len() - 1));
            let seen = super::requests::seen_by(player, id, world, scene, physics);
            let mut facts = scene.response_facts(world, id);
            let name = world.entities[asked.scene].get("targetname");
            facts.push(("scene".into(), name.unwrap_or("").into()));
            let Some(speaker) = self.speaker(id, world, scene, (player, seen), &facts) else {
                continue;
            };
            let mut random = self.rolls();
            let found = self.ally.find(&asked.concept, &speaker, &mut random);
            // SpeakDispatchResponse refuses, at the end of the search, who is speaking.
            let (answer, over) = match found {
                Err(reason) => (Err(reason), false),
                Ok(found) if !scene.permits_answer(id, found.seconds) => (Err("no_time"), false),
                Ok(_) if speaker.scene_speech => (Err("speaking"), true),
                Ok(found) => {
                    let concept = &asked.concept;
                    let answer = self.ally.dispatch(concept, &speaker, found, &mut random);
                    (Ok(answer), true)
                }
            };
            self.utter(id, &asked.concept, answer, world, scene);
            if over {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
