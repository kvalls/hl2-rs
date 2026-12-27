//! Doors and linear movers: `func_door`, `func_door_rotating`, `prop_door_rotating` and
//! `func_movelinear`, also as `func_water_analog` (Open, Close, Toggle, OpenAwayFrom, SetPosition).

use super::{Delivery, Scene};
use crate::entities::pushers::door_use::{SWING_OPEN, SWING_SHUT};
use crate::entities::{door_sounds::DoorSound, number, State};
use glam::Vec3;
use modkit_core::World;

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
    if class == "func_door_rotating" && target > 0. && scene.states[id].fraction.abs() < 0.00001 {
        if let Some(opener) = p.opener {
            opens_away(scene, d.world, id, opener);
        }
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
        scene.open_leaf_away(d.world, id, opener);
    }
    let state = &scene.states[id];
    let moving = (state.target - state.fraction).abs() > 0.00001;
    let closed = state.target <= 0. && !moving;
    // PlayLockSounds: a prop door's Toggle and a turned handle do without it.
    if target > 0. && closed && !(prop && matches!(input, "toggle" | SWING_OPEN)) {
        scene.door_sound(d.world, id, DoorSound::Handle { locked: false });
    }
    if prop || !moving {
        scene.door_sound(d.world, id, DoorSound::Moves { open: target > 0. });
    }
    scene.send_door(id, target, p.activator);
    true
}

/// `CBaseDoor::DoorGoUp`: a door without `SF_DOOR_ONEWAY` turns away from whoever opens it.
fn opens_away(scene: &mut Scene, world: &World, id: usize, opener: Vec3) {
    let entity = &world.entities[id];
    let flags = number(entity, "spawnflags", 0.) as u32;
    if flags & 16 != 0 {
        return;
    }
    let state = &scene.states[id];
    if state.axis != Vec3::Z && entity.get("opens_away") != Some("1") {
        return;
    }
    let base = number(entity, "distance", 90.).to_radians() * if flags & 2 != 0 { -1. } else { 1. };
    let model = entity
        .get("model")
        .and_then(|m| m.strip_prefix('*'))
        .and_then(|m| m.parse::<usize>().ok())
        .and_then(|id| world.brush_models.iter().find(|m| m.id == id));
    let Some(model) = model else {
        return;
    };
    let centre = state.base_rotation * ((model.mins + model.maxs) / 2.);
    let motion = (state.base_rotation * state.axis).cross(centre);
    let mut toward = opener - state.origin;
    if state.axis == Vec3::Z {
        toward.z = 0.;
    }
    let sign = if motion.dot(toward) > 0. { -1. } else { 1. };
    scene.states[id].angle = base * sign;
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
