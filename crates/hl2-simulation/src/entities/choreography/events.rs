//! What a scene's events do when their time comes. Gestures, face tracks, looks and turns then run
//! on until their end, a step in every tick.
use super::super::{Choreography, Playback, Scene, SceneAnimation, SceneMoveCommand, ScenePause};
use crate::attention::Target;
use crate::npc::{GoalKey, MoveRequest, MoveStyle};
use modkit_core::World;
use source_assets::scenes::{Event, EventType};

const SCENE: &str = "logic_choreographed_scene";
/// "Play over script": the event takes an actor that a scripted_sequence has.
const PLAY_OVER_SCRIPT: u8 = 32;

/// An event whose time has come, its scene and its place there.
#[derive(Clone, Copy)]
struct Due<'a> {
    world: &'a World,
    scene: usize,
    event: &'a Event,
    index: usize,
}

impl Scene {
    pub(super) fn start_event(
        &mut self,
        (world, id): (&World, usize),
        scene: &Choreography,
        play: &mut Playback,
        index: usize,
    ) {
        let event = &scene.data.events[index];
        self.find_event_actor(world, id, scene, event, &mut play.actors);
        let actor = event.actor.and_then(|actor| play.actors[actor]);
        if let (Some(index), None) = (event.actor, actor) {
            let name = &scene.data.actors[index].name;
            self.scene_lacks(world, id, "missing-actor", name);
            return;
        }
        self.diagnostics.scene_events_started += 1;
        let due = Due {
            world,
            scene: id,
            event,
            index,
        };
        let parameter = event.parameters[0].as_str();
        match (event.kind, actor) {
            (EventType::FireTrigger, _) => {
                if let Ok(trigger @ 1..=16) = parameter.parse::<u8>() {
                    self.fire(id, &format!("OnTrigger{trigger}"), actor.unwrap_or(id));
                }
            }
            (EventType::StopPoint, _) => {
                if !play.completed_early {
                    play.completed_early = true;
                    self.diagnostics.scene_completions += 1;
                    self.fire(id, "OnCompletion", id);
                }
            }
            (EventType::Section, _) => self.start_section(id, scene, play, event),
            (EventType::Loop | EventType::SubScene, _) => self.control_event(play, scene, index),
            (EventType::PermitResponses, _) => self.permit_answers(actor, event),
            (EventType::Interrupt | EventType::Unspecified, _) => {
                self.unsupported_input(SCENE, &format!("event:{:?}", event.kind));
            }
            (EventType::Speak, Some(actor)) => {
                if !parameter.is_empty() {
                    self.speak_event(world, &scene.data, index, actor);
                }
            }
            (EventType::Face | EventType::LookAt, Some(actor)) => self.start_look(due, actor, play),
            (EventType::MoveTo, Some(actor)) => self.start_walk(due, actor),
            (EventType::Sequence, Some(actor)) => self.start_sequence(due, actor),
            (EventType::Generic, Some(actor)) => self.start_order(due, actor, play),
            (EventType::Expression, _) => {
                let kind = format!("actor-event:{:?}", event.kind);
                self.scene_lacks(world, id, &kind, parameter);
            }
            // Each tick has the gestures and face tracks that run (process_gestures,
            // process_flex_animation); the rest is for an actor and names none.
            _ => {}
        }
    }

    /// FACE and LOOKAT: whom the actor turns to is settled now. A prop looks at nothing.
    fn start_look(&mut self, due: Due, actor: usize, play: &mut Playback) {
        if !crate::attention::is_flex_actor(self.ent(due.world, actor).class()) {
            return;
        }
        let (targets, missing) = match due.event.kind {
            EventType::Face => (&mut play.face_targets, "FACE:missing-target"),
            _ => (&mut play.look_targets, "LOOKAT:missing-target"),
        };
        let name = &due.event.parameters[0];
        match self.scene_look_target(due.world, due.scene, actor, name) {
            Some(target) => {
                targets.insert(due.index, target);
            }
            None => self.scene_lacks(due.world, due.scene, missing, name),
        }
    }

    fn start_walk(&mut self, due: Due, actor: usize) {
        let [name, style, _] = &due.event.parameters;
        let target = match self.scene_look_target(due.world, due.scene, actor, name) {
            Some(Target::Entity(target)) => Some(target),
            _ => None,
        };
        let (Some(target), Ok(parsed)) = (target, MoveStyle::parse(style)) else {
            let asked = format!("{name} {style}");
            self.scene_lacks(due.world, due.scene, "MOVETO:target-or-style", &asked);
            return;
        };
        let key = GoalKey {
            scene: due.scene,
            event: due.index,
            actor,
        };
        self.await_walk(key);
        let to = (target, self.states[target].origin);
        let how = (due.event.distance, due.event.flags);
        self.movement_commands.push(SceneMoveCommand::Start {
            key,
            request: MoveRequest::event(to, parsed, how),
        });
    }

    fn start_sequence(&mut self, due: Due, actor: usize) {
        if self.states[actor].scripted_by.is_some() && due.event.flags & PLAY_OVER_SCRIPT == 0 {
            self.unsupported_input(SCENE, "SEQUENCE:scripted-actor-busy");
            return;
        }
        self.restore_movement_animation(actor);
        self.restore_scene_animation(actor);
        let state = &self.states[actor];
        let previous = SceneAnimation {
            owner: due.scene,
            event: due.index,
            previous: state.animation.clone(),
            previous_started: state.animation_started,
            previous_done: state.animation_done,
        };
        if self.animate(due.world, actor, &due.event.parameters[0], false) {
            self.states[actor].scene_animation = Some(previous);
        }
    }

    /// A Section stops the scene's clock: until its actors are done, or for the seconds that its
    /// `automate` gives.
    fn start_section(
        &mut self,
        id: usize,
        scene: &Choreography,
        play: &mut Playback,
        event: &Event,
    ) {
        let blocked = self.section_blocked(id, &scene.data, play, f64::from(event.start));
        let words: Vec<_> = event.parameters[0].split_whitespace().collect();
        let automated = match words[..] {
            [automate, then, seconds] if automate.eq_ignore_ascii_case("automate") => {
                let resumes = then.eq_ignore_ascii_case("resume");
                (seconds.parse::<f64>().ok())
                    .filter(|s| s.is_finite() && *s > 0.)
                    .filter(|_| resumes || then.eq_ignore_ascii_case("cancel"))
                    .map(|s| (resumes, self.time + s))
            }
            _ => None,
        };
        let walks = |event: usize, actor: usize| {
            self.movement_ready.contains_key(&GoalKey {
                scene: id,
                event,
                actor,
            })
        };
        let unknown = scene.data.events.iter().enumerate().any(|(index, e)| {
            let actor = e.actor.and_then(|actor| play.actors[actor]);
            e.resume_condition()
                && e.start <= event.start
                && actor.is_some_and(|a| e.kind != EventType::MoveTo || !walks(index, a))
        });
        if blocked && automated.is_none() && unknown {
            self.unsupported_input(SCENE, "SECTION:actor-resume-condition");
        }
        play.pause = Some(ScenePause::Section { blocked, automated });
    }

    /// GENERIC: an order to the actor itself (CAI_BaseActor::StartSceneEvent).
    fn start_order(&mut self, due: Due, actor: usize, play: &mut Playback) {
        let order = due.event.parameters[0].to_ascii_uppercase();
        match order.as_str() {
            "AI_BLINK" => {
                let seconds = due.event.end.unwrap_or(due.event.start) - due.event.start;
                (self.look_targets.blinks).blink(actor, self.time, f64::from(seconds));
            }
            "AI_AIM" => {
                let name = &due.event.parameters[1];
                match self.scene_look_target(due.world, due.scene, actor, name) {
                    Some(target) => {
                        play.look_targets.insert(due.index, target);
                    }
                    None => self.scene_lacks(due.world, due.scene, "AI_AIM:missing-target", name),
                }
            }
            // The AI knows who holds what.
            "AI_HOLSTER" | "AI_UNHOLSTER" => {
                let message = (actor, order.to_ascii_lowercase(), String::new(), due.scene);
                self.ai_inputs.push(message);
            }
            _ => self.scene_lacks(due.world, due.scene, "actor-event:Generic", &order),
        }
    }

    /// An order while its event runs (CAI_BaseActor::ProcessSceneEvent).
    pub(super) fn process_order(&mut self, event: &Event, index: usize, play: &Playback) {
        let Some(actor) = event.actor.and_then(|actor| play.actors[actor]) else {
            return;
        };
        if let Some(target) = play.look_targets.get(&index) {
            (self.scene_actors.aims).insert(actor, (self.time, *target));
        } else if event.parameters[0].eq_ignore_ascii_case("AI_BLINK") {
            let left = f64::from(event.end.unwrap_or(event.start)) - play.elapsed;
            self.look_targets.blinks.hold(actor, self.time, left);
        }
    }
}
