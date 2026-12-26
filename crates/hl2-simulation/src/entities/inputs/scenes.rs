//! Scenes and templates: `logic_choreographed_scene`, `scripted_sequence` and `point_template`.

use super::{Delivery, Scene};
use crate::entities::ScenePause;

/// Start, Pause, Resume, Cancel, InterjectResponse.
pub(super) fn choreographed_scene(scene: &mut Scene, d: &Delivery) -> bool {
    let id = d.id;
    match d.input {
        "start" => scene.start_choreography(d.world, id, d.pending.activator),
        "pause" => {
            if let Some(play) = scene
                .choreography
                .get_mut(&id)
                .and_then(|s| s.playback.as_mut())
            {
                play.pause = Some(ScenePause::Input);
            }
        }
        "resume" => {
            if let Some(play) = scene
                .choreography
                .get_mut(&id)
                .and_then(|s| s.playback.as_mut())
            {
                if !matches!(play.pause, Some(ScenePause::UnsupportedControl)) {
                    play.pause = None;
                }
            }
        }
        "cancel" => scene.cancel_choreography(id),
        "interjectresponse" => scene.ask_for_interjection(id, &d.pending.parameter),
        _ => return false,
    }
    true
}

/// BeginSequence, MoveToPosition, CancelSequence.
pub(super) fn scripted_sequence(scene: &mut Scene, d: &Delivery) -> bool {
    match d.input {
        "beginsequence" => scene.begin_sequence(d.world, d.id),
        "movetoposition" => scene.move_to_position(d.world, d.id),
        "scriptthink" => scene.script_think(d.world, d.id),
        "cancelsequence" => scene.end_sequence(d.world, d.id, true),
        _ => return false,
    }
    true
}

/// ChargeTarget of a vortigaunt, and whether he may charge at all.
pub(super) fn vortigaunt(scene: &mut Scene, d: &Delivery) -> bool {
    match d.input {
        "chargetarget" => scene.charge_target(d.world, d.id, &d.pending.parameter),
        "enablearmorrecharge" => scene.allow_recharge(d.id, true),
        "disablearmorrecharge" => scene.allow_recharge(d.id, false),
        _ => return false,
    }
    true
}

/// BeginRappel of the police and the soldiers.
pub(super) fn rappeller(scene: &mut Scene, d: &Delivery) -> bool {
    let begins = d.input == "beginrappel";
    if begins {
        scene.makers.begin_rappel(d.id);
    }
    begins
}

/// ForceSpawn of an env_entity_maker, as often as it is asked.
pub(super) fn entity_maker(scene: &mut Scene, d: &Delivery) -> bool {
    if d.input != "forcespawn" {
        return false;
    }
    let copies = crate::npc_makers::entity_makers::copy_template(d.world, scene, d.id);
    if !copies.is_empty() {
        scene.makers.copies.extend(copies);
        scene.fire(d.id, "OnEntitySpawned", d.id);
    }
    true
}

impl Scene {
    /// Brings one entity of a template into the world by itself: the one that comes with the
    /// player from the last map. The template does not make it again.
    pub(crate) fn bring_template_child(&mut self, id: usize) {
        for children in self.templates.values_mut() {
            if let Some(at) = children.iter().position(|(child, ..)| *child == id) {
                let (_, visible, enabled) = children.remove(at);
                let state = &mut self.states[id];
                (state.killed, state.visible, state.enabled) = (false, visible, enabled);
            }
        }
    }
}

/// ForceSpawn.
pub(super) fn template(scene: &mut Scene, d: &Delivery) -> bool {
    if d.input != "forcespawn" {
        return false;
    }
    // Templates spawn copies; each authored child is created once here. Repeat
    // spawns would need new entity instances, which are not implemented.
    if let Some(children) = scene.templates.remove(&d.id) {
        for (child, visible, enabled) in children {
            let state = &mut scene.states[child];
            state.killed = false;
            state.visible = visible;
            state.enabled = enabled;
            scene.start_script_on_spawn(d.world, child);
        }
        scene.fire(d.id, "OnEntitySpawned", d.pending.activator);
    } else {
        scene.unsupported_input("point_template", "ForceSpawn:repeat");
    }
    true
}
