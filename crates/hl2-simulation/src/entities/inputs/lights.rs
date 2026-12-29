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
    let lamps = world.lighting.iter().flat_map(|l| &l.lights);
    let lamps = lamps.filter_map(|light| u16::try_from(light.style).ok());
    let dynamic: Vec<u16> = scene.dynamic_lights.styles().collect();
    scene
        .lightstyles
        .use_styles(styles.chain(lamps).chain(dynamic));
    light_lamps(scene, world);
}

/// What the styles are worth now is what the map's lamps give models.
pub(in crate::entities) fn light_lamps(scene: &Scene, world: &World) {
    if let Some(lighting) = &world.lighting {
        lighting.styles.set(scene.lightstyles.values());
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use modkit_core::lighting::{EmitType, LightingData, WorldLight};

    #[test]
    fn a_lamp_that_an_input_switches_lights_models_from_that_tick_on() {
        let entity = |of: &[(&str, &str)]| Entity {
            properties: of.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
        };
        let lighting = LightingData {
            lights: vec![WorldLight {
                origin: Vec3::Z * 60.,
                intensity: Vec3::splat(4000.),
                normal: Vec3::ZERO,
                kind: EmitType::Point,
                style: 36,
                stopdot: 0.,
                stopdot2: 0.,
                exponent: 0.,
                radius: 500.,
                attenuation: [0., 0., 1.],
                flags: 0,
            }],
            ..Default::default()
        };
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "light"),
                    ("targetname", "lamp"),
                    ("style", "36"),
                    ("spawnflags", "1"),
                ]),
                entity(&[
                    ("classname", "logic_relay"),
                    ("targetname", "relay"),
                    ("OnTrigger", "lamp,TurnOn,,0,-1"),
                ]),
            ],
            lighting: Some(lighting.into()),
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let lights = || {
            let state = world.lighting.as_ref().unwrap().state_at(Vec3::ZERO);
            state.lights.first().map_or(0., |l| l.color().x)
        };
        assert_eq!(lights(), 0., "it starts off");
        scene.send(1, "Trigger", "");
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        assert_eq!(lights(), 4000.);
    }
}
