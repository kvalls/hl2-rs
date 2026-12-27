//! Speech: idle chatter, ally lines, sentences and pain/death sounds.

use super::{
    humanoid, sentence_criteria, sentence_priority, speech_group, zombie, AiActor, AiClass,
    AiRuntime, CopRequest, Criteria, IdleThen, NpcState, PlayerState, Speech,
    COP_CHATTER_ASK_QUESTION, COP_CHATTER_RESPONSE, COP_CHATTER_WAIT_FOR_RESPONSE, PLAYER,
    SF_NPC_GAG,
};
use crate::ai::ally_speech::{Line, Speaker, Spoken, HIT_BY_PLAYER};
use crate::ai::conditions::COND_SEE_PLAYER;
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::World;

/// CHeadcrab::PainSound and DeathSound.
fn headcrab_pain(actor: &mut AiActor, scene: &mut Scene, id: usize) {
    let now = scene.time;
    let state = &scene.states[id];
    let AiClass::Headcrab(crab) = &actor.class else {
        return;
    };
    let cue = if state.killed {
        if std::mem::replace(&mut actor.death_spoken, true) {
            return;
        }
        crab.sound("Die")
    } else {
        if now < actor.next_pain_sound || state.value <= 0. {
            return;
        }
        actor.next_pain_sound = now + 1.;
        crab.sound("Pain")
    };
    let origin = state.origin;
    scene.sounds.push(crate::sounds::SoundRequest {
        origin: Some(origin + Vec3::Z * 12.),
        ..cue.into()
    });
}
/// A bird's DeathSound. With 1 health none lives to make a PainSound.
fn bird_death(actor: &mut AiActor, scene: &mut Scene, id: usize) {
    let AiClass::Bird(bird) = &actor.class else {
        return;
    };
    let state = &scene.states[id];
    if !state.killed || std::mem::replace(&mut actor.death_spoken, true) {
        return;
    }
    if let Some(cue) = bird.kind.death_sound() {
        let origin = state.origin;
        scene.sounds.push(crate::sounds::SoundRequest {
            origin: Some(origin + Vec3::Z * 6.),
            ..cue.into()
        });
    }
}
/// A scanner's PainSound. Its DeathSound comes with its end, which a dive puts off.
fn scanner_pain(scene: &mut Scene, id: usize) {
    let state = &scene.states[id];
    if !state.dead() {
        let origin = Some(state.origin);
        scene.sounds.push(crate::sounds::SoundRequest {
            origin,
            ..crate::ai::scanner::PAIN.into()
        });
    }
}
/// CZombie and CNPC_PoisonZombie PainSound and DeathSound.
fn zombie_pain(actor: &mut AiActor, scene: &mut Scene, id: usize) {
    let now = scene.time;
    let state = &scene.states[id];
    let AiClass::Zombie(z) = &mut actor.class else {
        return;
    };
    let kind = z.kind;
    let cue = if state.killed {
        if std::mem::replace(&mut actor.death_spoken, true) {
            return;
        }
        // StopLoopingSounds: the class's patches go with the body.
        z.stop_looping_sounds();
        kind.cue("Zombie.Die")
    } else {
        // CZombie::PainSound: none while burning (the moan covers it).
        if now < actor.next_pain_sound
            || state.value <= 0.
            || (kind == zombie::Kind::Classic && z.burning)
        {
            return;
        }
        actor.next_pain_sound = now + 1.;
        // The poison zombie's breath drops out; the fast zombie's gurgle swells.
        z.pain_patches();
        kind.cue("Zombie.Pain")
    };
    let origin = state.origin;
    for request in z.requests.drain(..) {
        if let CopRequest::Patch { cue, op } = request {
            scene.sounds.push(crate::sounds::SoundRequest {
                origin: Some(origin + Vec3::Z * 64.),
                ..crate::sounds::SoundRequest::patch(cue, crate::sounds::entity_emitter(id), op)
            });
        }
    }
    // The fast zombie's PainSound is only the patches above.
    if !cue.is_empty() {
        scene.sounds.push(crate::sounds::SoundRequest {
            origin: Some(origin + Vec3::Z * 64.),
            ..cue.into()
        });
    }
}
/// The companions' DeathSound (CNPC_Citizen, CNPC_Barney, CNPC_Alyx): EmitSound from the NPC,
/// whose model GenderExpandString reads (the citizens' die waves are
/// vo/npc/$gender01/pain*.wav; owner report: dying citizens moaned in the other gender's voice).
fn companion_die(world: &World, scene: &mut Scene, id: usize) {
    let e = &world.entities[id];
    let die = match e.class() {
        "npc_barney" => "npc_barney.die",
        "npc_alyx" => "npc_alyx.die",
        _ => "NPC_Citizen.Die",
    };
    let origin = scene.states[id].origin;
    let model = world
        .model_instances
        .iter()
        .find(|i| i.entity == Some(id))
        .map_or("", |i| i.model.as_str());
    scene.sounds.push(crate::sounds::SoundRequest {
        origin: Some(origin + Vec3::Z * 64.),
        actor: Some(crate::sounds::SoundActor {
            name: e.get("targetname").unwrap_or("").into(),
            model: model.to_owned(),
            entity: Some(id),
        }),
        ..die.into()
    });
}
fn model_of(world: &World, id: usize) -> &str {
    let mut models = world.model_instances.iter();
    (models.find(|i| i.entity == Some(id))).map_or("", |i| i.model.as_str())
}

/// $gender in the scene paths of a speaker with this model.
pub(super) fn gender(model: &str) -> &'static str {
    if model.to_ascii_lowercase().contains("female") {
        "female"
    } else {
        "male"
    }
}

fn gagged(entity: &modkit_core::Entity) -> bool {
    let flags = entity.get("spawnflags").map(|v| v.trim().parse::<u32>());
    flags.is_some_and(|f| f.is_ok_and(|f| f & SF_NPC_GAG != 0))
}

/// CBasePlayer's FInViewCone: the NPC standing at `feet` is within 40 degrees of the view.
pub(super) fn looks_at(player: PlayerState, feet: Vec3) -> bool {
    let to = (feet - player.eye()).truncate().normalize_or_zero();
    to.dot(player.facing.truncate().normalize_or_zero()) > 0.766
}

impl AiRuntime {
    /// IdleSound's lines, and their effects when Speak succeeds.
    pub(super) fn speak_idle_lines(&mut self, world: &World, scene: &mut Scene) {
        for line in std::mem::take(&mut self.idle_lines) {
            if !self.say(line.id, line.group, world, scene) {
                continue;
            }
            let squadmates: Vec<usize> = self.actors[&line.id]
                .squad
                .as_ref()
                .and_then(|n| self.squads.get(n))
                .map_or(Vec::new(), |s| {
                    s.members
                        .iter()
                        .copied()
                        .filter(|m| *m != line.id)
                        .collect()
                });
            let mut set = |id: usize, f: &mut dyn FnMut(&mut AiActor)| {
                if let Some(actor) = self.actors.get_mut(&id) {
                    f(actor);
                }
            };
            match line.then {
                IdleThen::Nothing => {}
                IdleThen::CombineQuestion(q) => self.combine_question = q,
                IdleThen::CopHarassed => {
                    for m in std::iter::once(line.id).chain(squadmates) {
                        set(m, &mut |a| a.harassed = true);
                    }
                }
                IdleThen::CopAsked(question) => {
                    set(line.id, &mut |a| {
                        a.idle_chatter = COP_CHATTER_WAIT_FOR_RESPONSE
                    });
                    for m in squadmates {
                        set(m, &mut |a| a.idle_chatter = COP_CHATTER_RESPONSE + question);
                    }
                }
                IdleThen::CopAnswered => {
                    for m in std::iter::once(line.id).chain(squadmates) {
                        set(m, &mut |a| a.idle_chatter = COP_CHATTER_ASK_QUESTION);
                    }
                }
            }
        }
    }

    /// CAI_SentenceBase::Speak: FOkToMakeSound (no squads yet) culls a sentence of equal
    /// or lower priority while the last one's timer runs; JustMadeSound(priority, 2 s)
    /// sets it to 2 + U(1.5, 2.0) s. False when culled.
    /// The sound cues ally speech can play (audio preload).
    pub fn speech_cues(&self) -> Vec<String> {
        self.ally.cues()
    }

    /// CAI_PlayerAlly::SpeakIfAllowed(concept): the talker rules pick a response for this
    /// NPC's criteria.
    pub(super) fn ally_say(
        &mut self,
        id: usize,
        concept: &'static str,
        world: &World,
        scene: &mut Scene,
        view: (PlayerState, bool),
    ) -> bool {
        let facts = scene.response_facts(world, id);
        let Some(speaker) = self.speaker(id, world, scene, view, &facts) else {
            return false;
        };
        let mut random = self.rolls();
        let answer = if concept == HIT_BY_PLAYER {
            self.ally.answer(concept, &speaker, &mut random)
        } else {
            self.ally.speak(concept, &speaker, &mut random)
        };
        self.utter(id, concept, answer, world, scene)
    }

    /// Eight draws, over and over.
    pub(super) fn rolls(&mut self) -> impl FnMut() -> f32 {
        let mut rolls = [0f32; 8];
        for r in &mut rolls {
            *r = self.random();
        }
        let mut next = rolls.into_iter().cycle();
        move || next.next().unwrap_or(0.5)
    }

    /// What the NPC brings to the talker rules; `seen` tells whether the player sees him.
    pub(super) fn speaker<'a>(
        &self,
        id: usize,
        world: &'a World,
        scene: &Scene,
        (player, seen): (PlayerState, bool),
        facts: &'a [(String, String)],
    ) -> Option<Speaker<'a>> {
        let e = world.entities.get(id)?;
        // Some only ever play their scenes, without a mind of their own (Kleiner).
        let actor = self.actors.get(&id);
        let npc_state = actor.map_or(NpcState::Idle, |a| a.npc.state);
        let state = &scene.states[id];
        let enemy = actor.and_then(|a| a.npc.enemy).map(|en| {
            if en == PLAYER {
                "player"
            } else {
                world.entities.get(en).map_or("", |x| x.class())
            }
        });
        Some(Speaker {
            id,
            classname: e.class(),
            name: e.get("targetname").unwrap_or(""),
            // An NPC nobody hurt yet keeps 0 here and has its spawn health.
            health: if state.killed {
                0.
            } else if state.value > 0. {
                state.value
            } else {
                crate::gameplay::npc_spawn_health(scene, e)
            },
            max_health: crate::gameplay::npc_spawn_health(scene, e),
            npc_state: format!("{npc_state:?}"),
            enemy,
            weapon: actor
                .and_then(|a| a.weapon.as_ref())
                .map(|w| w.class.clone()),
            // sv_npc_talker_maxdist measures to the player whether or not he flies.
            distance_to_player: (state.origin + Vec3::Z * 36.).distance(player.center()),
            sees_player: actor.is_some_and(|a| a.npc.conditions.has(COND_SEE_PLAYER)),
            seen_by_player: seen,
            map: &world.name,
            gender: gender(model_of(world, id)),
            gagged: gagged(e),
            scripted: !state.speak_while_scripting
                && (state.in_script || npc_state == NpcState::Script || scene.script_holds(id)),
            in_scene: scene.in_running_scene(id),
            words_due: scene.scene_words_due(id),
            scene_speech: scene.speaks_in_scene(id),
            player_alive: !player.dead,
            facts,
            now: scene.time,
        })
    }

    /// Plays an answer at its speaker and leaves its context (SpeakDispatchResponse). True when
    /// he says anything.
    pub(super) fn utter(
        &mut self,
        id: usize,
        concept: &str,
        answer: Result<Spoken, &'static str>,
        world: &World,
        scene: &mut Scene,
    ) -> bool {
        let heard = &mut self.diagnostics.ally_speech;
        let spoken = match answer {
            Ok(spoken) => spoken,
            Err(reason) => {
                *heard.entry(format!("{concept}:{reason}")).or_default() += 1;
                return false;
            }
        };
        *(heard.entry(format!("{}:spoken", spoken.concept))).or_default() += 1;
        match spoken.line {
            Line::Scene { path, data } => scene.play_spoken(world, id, &path, data),
            Line::Sound(sound) => {
                let name = world.entities[id].get("targetname").unwrap_or("");
                scene.sounds.push(crate::sounds::SoundRequest {
                    origin: Some(scene.states[id].origin + Vec3::Z * 64.),
                    // GenderExpandString needs the speaker's model: without it a `$gender`
                    // wave picks from both genders (owner report: female citizens said male
                    // pain lines and the reverse).
                    actor: Some(crate::sounds::SoundActor {
                        name: name.into(),
                        model: model_of(world, id).to_owned(),
                        entity: Some(id),
                    }),
                    ..sound.into()
                });
            }
        }
        match spoken.context {
            Some((context, true)) => scene.add_world_context(world, &context),
            Some((context, false)) => scene.add_context(world, id, &context),
            None => {}
        }
        true
    }

    /// What the scene has for the characters since the last tick: who was hurt, and the remarks it
    /// asks for.
    pub(super) fn take_reports(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &crate::physics::Physics,
        player: PlayerState,
    ) {
        self.take_damage_reports(world, scene, player);
        self.interject(world, scene, physics, player);
    }

    /// CAI_SentenceBase::Speak: MatchesCriteria (the group's SentenceCriteria_t), then a
    /// prioritized line asks FOkToMakeSound (the squad's gate in a squad, else the NPC's)
    /// and JustMadeSound(priority, 2 s) sets the NPC's and the squad's waits to
    /// 2 + U(1.5, 2.0) s. False when refused or culled.
    pub(super) fn say(
        &mut self,
        id: usize,
        group: &'static str,
        world: &World,
        scene: &mut Scene,
    ) -> bool {
        let origin = scene.states[id].origin;
        let Some(actor) = self.actors.get(&id) else {
            return false;
        };
        let squad = actor.squad.as_ref().and_then(|name| self.squads.get(name));
        let gagged = actor.npc.state != NpcState::Combat
            && world.entities.get(id).is_some_and(|e| {
                e.get("spawnflags")
                    .and_then(|v| v.trim().parse::<u32>().ok())
                    .is_some_and(|f| f & SF_NPC_GAG != 0)
            });
        let matches = match sentence_criteria(group) {
            Criteria::Always => true,
            Criteria::Normal => !gagged,
            Criteria::InSquad => !gagged && squad.is_some_and(|s| s.num_members() > 1),
            Criteria::SquadLeader => {
                !gagged && squad.is_some_and(|s| s.num_members() > 1 && s.leader() == Some(id))
            }
        };
        if !matches {
            *self
                .diagnostics
                .criteria_refused
                .entry(group.into())
                .or_default() += 1;
            return false;
        }
        let squad_name = actor.squad.clone();
        let priority = sentence_priority(group);
        if priority >= 0 {
            let now = scene.time;
            let ok = match squad_name.as_ref().and_then(|n| self.squads.get(n)) {
                Some(squad) => squad.ok_to_make_sound(priority, now),
                None => self
                    .sound_wait
                    .get(&id)
                    .is_none_or(|&(until, last)| now > until || priority > last),
            };
            if !ok {
                self.diagnostics.culled_sentences += 1;
                return false;
            }
            let wait = now + 2. + 1.5 + 0.5 * f64::from(self.random());
            self.sound_wait.insert(id, (wait, priority));
            let squad_wait = now + 2. + 1.5 + 0.5 * f64::from(self.random());
            if let Some(squad) = squad_name.as_ref().and_then(|n| self.squads.get_mut(n)) {
                squad.just_made_sound(priority, squad_wait);
            }
        }
        self.diagnostics.sentences += 1;
        *self
            .diagnostics
            .sentence_groups
            .entry(group.into())
            .or_default() += 1;
        scene.sounds.push(crate::sounds::SoundRequest {
            origin: Some(origin + Vec3::Z * 64.),
            actor: Some(crate::sounds::SoundActor {
                name: scene
                    .entity(world, id)
                    .and_then(|e| e.get("targetname"))
                    .unwrap_or("")
                    .into(),
                model: String::new(),
                entity: Some(id),
            }),
            ..format!("#{group}").into()
        });
        true
    }
    /// OnTakeDamage_Alive: hits since the last tick, per victim.
    fn take_damage_reports(&mut self, world: &World, scene: &mut Scene, player: PlayerState) {
        for report in std::mem::take(&mut scene.npc_damage) {
            scene.hurt_in_script(world, report.victim);
            if let Some(actor) = self.actors.get_mut(&report.victim) {
                actor.damage_taken = actor.damage_taken.max(report.damage);
                actor.damaged_by_player |= report.by_player;
                actor.class.hurt(&report, scene);
            }
            self.barnacle_hurt(report.victim);
            scene.parts.helicopters.struck(&report);
            self.pain_or_death_sound(report.victim, world, scene, player);
        }
    }

    /// CAI_BaseNPC::OnTakeDamage_Alive -> PainSound, or Event_Killed -> DeathSound
    /// (CNPC_MetroPolice/CNPC_Combine): pain at most once a second, the first light and
    /// heavy hits with their own groups; the death line once.
    pub(super) fn pain_or_death_sound(
        &mut self,
        id: usize,
        world: &World,
        scene: &mut Scene,
        player: PlayerState,
    ) {
        let now = scene.time;
        let Some(e) = world.entities.get(id) else {
            return;
        };
        let max = crate::gameplay::npc_spawn_health(scene, e).max(1.);
        let Some(actor) = self.actors.get_mut(&id) else {
            return;
        };
        let state = &scene.states[id];
        if matches!(actor.class, AiClass::Headcrab(_)) {
            return headcrab_pain(actor, scene, id);
        }
        if matches!(actor.class, AiClass::Zombie(_)) {
            return zombie_pain(actor, scene, id);
        }
        if matches!(actor.class, AiClass::Bird(_)) {
            return bird_death(actor, scene, id);
        }
        if matches!(actor.class, AiClass::Scanner(_)) {
            return scanner_pain(scene, id);
        }
        // CAI_PlayerAlly::PainSound speaks TLK_WOUND; the companions' DeathSound emits
        // their die sound (CNPC_Citizen/CNPC_Barney/CNPC_Alyx).
        if matches!(&actor.class, AiClass::Humanoid(h) if matches!(h.kind, humanoid::Kind::Companion { .. }))
        {
            if state.killed {
                if std::mem::replace(&mut actor.death_spoken, true) {
                    return;
                }
                companion_die(world, scene, id);
                return;
            }
            if now < actor.next_pain_sound || state.value <= 0. {
                return;
            }
            actor.next_pain_sound = now + 1.;
            let seen = scene.look_targets.in_pvs(id) && looks_at(player, state.origin);
            self.ally_say(id, "TLK_WOUND", world, scene, (player, seen));
            return;
        }
        // CNPC_MetroPolice::PainSound / DeathSound: silent while burning.
        if matches!(&actor.class, AiClass::Metropolice(_)) && scene.fires.burning(id) {
            return;
        }
        let speech = if state.killed {
            if std::mem::replace(&mut actor.death_spoken, true) {
                return;
            }
            Speech::Die
        } else {
            let ratio = state.value / max;
            if now < actor.next_pain_sound || ratio <= 0. {
                return;
            }
            actor.next_pain_sound = now + 1.;
            let combine =
                matches!(&actor.class, AiClass::Humanoid(h) if h.kind == humanoid::Kind::Combine);
            if combine {
                if actor.pain_memory & 1 == 0 && ratio > 0.9 {
                    actor.pain_memory |= 1;
                    Speech::PainLight
                } else if actor.pain_memory & 2 == 0 && ratio < 0.25 {
                    actor.pain_memory |= 2;
                    Speech::PainHeavy
                } else {
                    Speech::Pain
                }
            } else if actor.pain_memory & 2 == 0 && ratio < 0.25 {
                actor.pain_memory |= 3;
                Speech::PainHeavy
            } else if actor.pain_memory & 1 == 0 && ratio > 0.8 {
                actor.pain_memory |= 1;
                Speech::PainLight
            } else {
                Speech::Pain
            }
        };
        if let Some(group) = speech_group(&actor.class, speech) {
            self.say(id, group, world, scene);
        }
    }
}
