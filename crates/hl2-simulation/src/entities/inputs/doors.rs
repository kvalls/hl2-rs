//! Doors and linear movers: `func_door`, `func_door_rotating`, `prop_door_rotating` and
//! `func_movelinear` (Open, Close, Toggle, OpenAwayFrom, SetPosition).

use super::{Delivery, Scene};
use crate::entities::{door_sounds::DoorSound, number, State};
use glam::Vec3;

/// Where an input sends the door, None when it does nothing in its state (InputOpen: open or
/// opening; InputClose: closed; InputToggle: moving or ajar).
fn target_of(state: &State, input: &str) -> Option<f32> {
    let rests = (state.target - state.fraction).abs() < 0.00001;
    let (closed, open) = (rests && state.target == 0., state.target >= 1.);
    match input {
        "close" => (!closed).then_some(0.),
        "toggle" if closed => Some(1.),
        "toggle" => (rests && open).then_some(0.),
        _ => (!open).then_some(1.),
    }
}

/// Open / Close / Toggle, and OpenAwayFrom on `prop_door_rotating`.
pub(super) fn door(scene: &mut Scene, d: &Delivery) -> bool {
    let (input, class, id, p) = (d.input, d.class, d.id, d.pending);
    if !matches!(input, "open" | "close" | "toggle" | "openawayfrom")
        || input == "openawayfrom" && class != "prop_door_rotating"
    {
        return false;
    }
    let prop = class == "prop_door_rotating";
    let Some(target) = target_of(&scene.states[id], input) else {
        return true;
    };
    // A locked door does not open; Toggle does not close a locked func_door either.
    if scene.states[id].locked && (target > 0. || input == "toggle" && !prop) {
        return true;
    }
    if prop && target > 0. {
        // Resolve the named opener when the deferred input is delivered,
        // using its current origin and the original caller/activator.
        let opener = if input == "openawayfrom" {
            let name = p.parameter.to_lowercase();
            if name == "!player" || name == "!activator" && p.activator == usize::MAX {
                Some(d.player_feet)
            } else {
                let mut lookup = p.clone();
                lookup.target = p.parameter.clone();
                scene
                    .targets(d.world, &lookup)
                    .into_iter()
                    .find_map(|other| {
                        scene
                            .states
                            .get(other)
                            .filter(|s| !s.killed)
                            .map(|s| s.origin)
                    })
            }
        } else {
            p.opener
        };
        let state = &mut scene.states[id];
        let back = match number(d.entity, "opendir", 0.) as i32 {
            1 => false,
            2 => true,
            _ => opener
                .is_some_and(|origin| (state.rotation * Vec3::X).dot(origin - state.origin) > 0.),
        };
        // BeginOpening picks the way it swings anew, also for a door that stands ajar or is
        // closing.
        if back != (state.angle > 0.) {
            state.angle = -state.angle;
            state.fraction = -state.fraction;
        }
    }
    let state = &mut scene.states[id];
    let moving = (state.target - state.fraction).abs() > 0.00001;
    let closed = state.target <= 0. && !moving;
    state.target = target;
    state.return_at = None;
    if target > 0. && closed {
        scene.door_sound(d.world, id, DoorSound::Handle { locked: false });
    }
    if prop || !moving {
        scene.door_sound(d.world, id, DoorSound::Moves { open: target > 0. });
    }
    scene.fire(
        id,
        if target > 0. { "OnOpen" } else { "OnClose" },
        p.activator,
    );
    true
}

/// A door that also takes SetPosition (0..1 along its travel).
pub(super) fn movelinear(scene: &mut Scene, d: &Delivery) -> bool {
    if door(scene, d) {
        return true;
    }
    if d.input != "setposition" {
        return false;
    }
    let target = d.value.clamp(0., 1.);
    let open = target > scene.states[d.id].fraction;
    scene.states[d.id].target = target;
    scene.door_sound(d.world, d.id, DoorSound::Moves { open });
    true
}
