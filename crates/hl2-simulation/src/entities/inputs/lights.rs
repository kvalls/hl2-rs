//! `light`, `light_spot` and `light_glspot` (SDK lights.cpp CLight): their switchable style in
//! [`crate::lightstyles::LightStyles`].

use super::{Delivery, Scene};
use crate::entities::number;
use modkit_core::{Entity, World};

/// TurnOn, TurnOff, Toggle, SetPattern, FadeToPattern.
pub(super) fn light(scene: &mut Scene, d: &Delivery) -> bool {
    let time = scene.time;
    let pattern = &d.pending.parameter;
    match d.input {
        "turnon" => scene.lightstyles.switch(d.id, Some(true)),
        "turnoff" => scene.lightstyles.switch(d.id, Some(false)),
        "toggle" => scene.lightstyles.switch(d.id, None),
        "setpattern" => scene.lightstyles.set_pattern(d.id, pattern),
        "fadetopattern" => scene.lightstyles.fade_to_pattern(d.id, pattern, time),
        _ => return false,
    }
    true
}

/// `light_dynamic` (SDK dynamiclight.cpp CDynamicLight): TurnOn, TurnOff, Toggle.
pub(super) fn dynamic(scene: &mut Scene, d: &Delivery) -> bool {
    scene.dynamic_lights.input(d.id, d.input)
}

/// CLight::Spawn: an unnamed light is inert; a named one sets its style. The styles the map's
/// lightmap faces use are the ones that animate.
pub(in crate::entities) fn spawn_lights(scene: &mut Scene, world: &World) {
    use_styles(scene, world);
    for id in 0..world.entities.len() {
        spawn_light(scene, world, id);
    }
}

/// The same after `removed` entities went and `added` ones came with the map's new content: a
/// light on a style that others have or had is on or off as they are.
pub(in crate::entities) fn follow_lights(
    scene: &mut Scene,
    world: &World,
    (removed, added): (&[usize], &[usize]),
) {
    for &id in added {
        let e = &world.entities[id];
        let style = number(e, "style", 0.) as i32;
        if !(is_named_light(e) && scene.lightstyles.join(id, style)) {
            spawn_light(scene, world, id);
        }
    }
    // Only now: a light that takes the place of another is as that one was.
    for &id in removed {
        scene.lightstyles.remove(id);
    }
    use_styles(scene, world);
}

pub(in crate::entities) fn use_styles(scene: &mut Scene, world: &World) {
    let faces = world.lightmap_styles.iter();
    let styles = faces.flat_map(|f| f.styles.iter().map(|(s, _)| *s));
    let dynamic: Vec<u16> = scene.dynamic_lights.styles().collect();
    scene.lightstyles.use_styles(styles.chain(dynamic));
}

fn is_named_light(e: &Entity) -> bool {
    matches!(e.class(), "light" | "light_spot" | "light_glspot")
        && e.get("targetname").is_some_and(|n| !n.is_empty())
}

fn spawn_light(scene: &mut Scene, world: &World, id: usize) {
    let e = &world.entities[id];
    if is_named_light(e) {
        scene.lightstyles.spawn(
            id,
            number(e, "style", 0.) as i32,
            e.get("pattern").unwrap_or(""),
            number(e, "defaultstyle", 0.) as i32,
            number(e, "spawnflags", 0.) as u32,
        );
    }
}
