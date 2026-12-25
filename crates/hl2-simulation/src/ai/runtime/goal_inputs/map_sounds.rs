//! ai_sound (SDK soundent.cpp CAISound): a sound only NPCs hear, such as the danger of a barrel
//! that is about to roll down on them.
use super::{AiRuntime, Scene};
use crate::entities::number;
use modkit_core::World;

impl AiRuntime {
    /// InsertSound (the parameter is the volume, no context) and EmitAISound (its own volume and
    /// context), at the entity or at its `locationproxy`.
    pub(super) fn map_sound(
        &mut self,
        world: &World,
        scene: &Scene,
        id: usize,
        (input, parameter): (&str, &str),
    ) {
        let e = &world.entities[id];
        let bits = |key: &str| number(e, key, 0.) as u32;
        let (kind, volume) = if input == "insertsound" {
            let volume = parameter.trim().parse::<f32>().unwrap_or(0.);
            (bits("soundtype"), volume.trunc())
        } else {
            let context = bits("soundcontext");
            (bits("soundtype") | context, number(e, "volume", 0.))
        };
        let proxy = e.get("locationproxy").map_or("", str::trim);
        let proxy = (0..scene.states.len()).find(|&n| {
            !proxy.is_empty() && !scene.states[n].killed && world.entities[n].is_named(proxy)
        });
        let origin = scene.states[proxy.unwrap_or(id)].origin;
        let duration = f64::from(number(e, "duration", 0.3));
        self.sounds
            .insert(kind, origin, volume, duration, Some(id), scene.time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::senses::sound;
    use glam::Vec3;
    use modkit_core::Entity;

    #[test]
    fn a_map_sound_is_heard_where_its_proxy_stands_as_long_as_it_lasts() {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        };
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "ai_sound"),
                    ("origin", "10 0 0"),
                    ("soundtype", "8"),
                    ("soundcontext", "65536"),
                    ("volume", "300"),
                    ("duration", "0.5"),
                ]),
                entity(&[
                    ("classname", "ai_sound"),
                    ("soundtype", "1"),
                    ("locationproxy", "barrel"),
                ]),
                entity(&[
                    ("classname", "prop_physics"),
                    ("targetname", "barrel"),
                    ("origin", "0 50 0"),
                ]),
            ],
            ..Default::default()
        };
        let scene = Scene::new(&world);
        let mut ai = AiRuntime::new(&world, None);
        ai.map_sound(&world, &scene, 0, ("insertsound", "120"));
        ai.map_sound(&world, &scene, 0, ("emitaisound", ""));
        ai.map_sound(&world, &scene, 1, ("insertsound", "80"));
        let heard = &ai.sounds.sounds;
        assert_eq!((heard[0].kind, heard[0].volume), (sound::DANGER, 120.));
        assert_eq!(heard[0].expires, 0.5);
        assert_eq!(heard[0].origin, Vec3::X * 10.);
        assert_eq!((heard[1].kind, heard[1].volume), (8 | 65536, 300.));
        assert_eq!((heard[2].origin, heard[2].volume), (Vec3::Y * 50., 80.));
        assert!((heard[2].expires - 0.3).abs() < 1e-6);
    }
}
