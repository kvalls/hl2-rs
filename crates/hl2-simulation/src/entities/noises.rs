//! What only the NPCs hear: `ai_sound` (SDK server/soundent.cpp, `CAISound`).

use super::{inputs::Delivery, named, number, Scene};
use glam::Vec3;

/// A sound for the NPCs' ears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    /// Its bits of `ai::senses::sound`.
    pub kind: u32,
    pub at: Vec3,
    /// How far it carries.
    pub volume: f32,
    /// How long it lasts (s).
    pub duration: f64,
}

/// EmitAISound, and the InsertSound of older maps, whose parameter is the volume. It comes from
/// the entity named by `locationproxy`, if there is one.
pub(super) fn ai_sound(scene: &mut Scene, d: &Delivery) -> bool {
    let bits = |key| (d.entity.get(key)).map_or(0, |v| v.trim().parse::<i64>().unwrap_or(0) as u32);
    let (context, volume) = match d.input {
        "insertsound" => (0, d.value),
        "emitaisound" => (bits("soundcontext"), number(d.entity, "volume", 0.)),
        _ => return false,
    };
    let proxy = d.entity.get("locationproxy");
    let from = proxy.and_then(|name| named(d.world, name)).unwrap_or(d.id);
    scene.noises.push(Noise {
        kind: bits("soundtype") | context,
        at: scene.states[from].origin,
        volume,
        duration: f64::from(number(d.entity, "duration", 0.3)),
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::{Entity, World};

    #[test]
    fn it_sounds_from_its_proxy_as_loud_as_it_is_told() {
        let entity = |properties: &[(&str, &str)]| Entity {
            properties: (properties.iter())
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
        };
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "ai_sound"),
                    ("targetname", "danger"),
                    ("origin", "1 2 3"),
                    ("volume", "120"),
                    ("soundtype", "8"),
                    ("soundcontext", "16777216"),
                    ("duration", "0.5"),
                ]),
                entity(&[
                    ("classname", "ai_sound"),
                    ("targetname", "far"),
                    ("locationproxy", "there"),
                    ("soundtype", "1"),
                ]),
                entity(&[
                    ("classname", "info_target"),
                    ("targetname", "there"),
                    ("origin", "7 8 9"),
                ]),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        scene.send(0, "EmitAISound", "");
        scene.send(1, "InsertSound", "300");
        scene.tick(&world, Vec3::ZERO, 0.015);
        let noise = |kind, at, volume, duration| Noise {
            kind,
            at,
            volume,
            duration,
        };
        assert_eq!(
            scene.noises,
            [
                noise(8 | 1 << 24, Vec3::new(1., 2., 3.), 120., 0.5),
                noise(1, Vec3::new(7., 8., 9.), 300., f64::from(0.3_f32)),
            ]
        );
    }
}
