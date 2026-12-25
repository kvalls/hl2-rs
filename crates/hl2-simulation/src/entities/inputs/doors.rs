//! Doors and linear movers: `func_door`, `func_door_rotating`, `prop_door_rotating` and
//! `func_movelinear`, also as `func_water_analog` (Open, Close, Toggle, OpenAwayFrom, SetPosition).

use super::{Delivery, Scene};
use crate::entities::door_use::{SWING_OPEN, SWING_SHUT};
use crate::entities::{door_sounds::DoorSound, number, State};
use glam::Vec3;

/// Where an input sends the door, None when it does nothing in its state (InputOpen: open or
/// opening; InputClose: closed; InputToggle: moving or ajar).
fn target_of(state: &State, input: &str) -> Option<f32> {
    let rests = (state.target - state.fraction).abs() < 0.00001;
    let (closed, open) = (rests && state.target == 0., state.target >= 1.);
    match input {
        "close" | SWING_SHUT => (!closed).then_some(0.),
        "toggle" if closed => Some(1.),
        "toggle" => (rests && open).then_some(0.),
        _ => (!open).then_some(1.),
    }
}

/// Open / Close / Toggle, and OpenAwayFrom on `prop_door_rotating`.
pub(super) fn door(scene: &mut Scene, d: &Delivery) -> bool {
    let (input, class, id, p) = (d.input, d.class, d.id, d.pending);
    let prop = class == "prop_door_rotating";
    if !matches!(input, "open" | "close" | "toggle")
        && !(prop && matches!(input, "openawayfrom" | SWING_OPEN | SWING_SHUT))
    {
        return false;
    }
    let Some(target) = target_of(&scene.states[id], input) else {
        return true;
    };
    // A locked door does not open, unless its handle was turned before (DoorActivate does not
    // ask); Toggle does not close a locked func_door either.
    let stays = target > 0. && input != SWING_OPEN || input == "toggle" && !prop;
    if scene.states[id].locked && stays {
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
    // PlayLockSounds: a prop door's Toggle and a turned handle do without it.
    if target > 0. && closed && !(prop && matches!(input, "toggle" | SWING_OPEN)) {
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
