//! Scenes and templates: `logic_choreographed_scene`, `scripted_sequence` and `point_template`.

use super::{Delivery, Scene};
use crate::entities::ScenePause;

/// Map scripting is independent of scripted_sequence ownership.
pub(super) fn npc(scene: &mut Scene, d: &Delivery) -> bool {
    use crate::ai::humanoid::Kind;
    let state = &mut scene.states[d.id];
    match d.input {
        "startscripting" => state.in_script = true,
        "stopscripting" => state.in_script = false,
        "turnbonefollowersoff" | "turnbonefollowerson" if d.class == "npc_dog" => {
            state.bones_off = d.input == "turnbonefollowersoff";
        }
        "disableplayercollision" | "enableplayercollision" if d.class == "npc_furniture" => {
            state.player_goes_through = d.input == "disableplayercollision";
        }
        "enablespeakwhilescripting" | "disablespeakwhilescripting"
            if matches!(Kind::for_class(d.class), Some(Kind::Companion { .. })) =>
        {
            state.speak_while_scripting = d.input == "enablespeakwhilescripting";
        }
        _ => return false,
    }
    true
}

/// Start, Pause, Resume, Cancel.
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
        crate::entities::sequences::SCRIPT_THINK => scene.script_think(d.world, d.id),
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
    // The first spawn releases the held originals; later ones create copies.
    if let Some(children) = scene.templates.remove(&d.id) {
        scene.release_template_children(d.world, &children);
        for &(child, ..) in &children {
            scene.start_script_on_spawn(d.world, child);
        }
        scene.fire(d.id, "OnEntitySpawned", d.pending.activator);
    } else {
        let mut makers = std::mem::take(&mut scene.entity_makers);
        makers.copy_template(scene, d.world, d.id);
        scene.entity_makers = makers;
    }
    true
}
