//! `player_speedmod` and `point_clientcommand`: both act on the local player, which is the
//! activator in single player (Source SDK `game/server/player.cpp`, `game/server/client.cpp`).
use super::{Delivery, Scene};
use crate::entities::number;

pub(super) fn speedmod(scene: &mut Scene, delivery: &Delivery) -> bool {
    if delivery.input != "modifyspeed" {
        return false;
    }
    let flags = number(delivery.entity, "spawnflags", 0.) as u32;
    let enabled = scene.player_mods.modify_speed(delivery.value, flags);
    scene.flashlight.request_enabled(enabled);
    true
}

pub(super) fn client_command(scene: &mut Scene, delivery: &Delivery) -> bool {
    if delivery.input != "command" {
        return false;
    }
    scene
        .player_mods
        .client_command(&delivery.pending.parameter);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use modkit_core::{Entity, World};

    fn world() -> World {
        let entity = |class: &str, name: &str, extra: &[(&str, &str)]| Entity {
            properties: [("classname", class), ("targetname", name)]
                .into_iter()
                .chain(extra.iter().copied())
                .map(|(k, v)| (k.into(), v.into()))
                .collect(),
        };
        World {
            entities: vec![
                entity("player_speedmod", "slow", &[("spawnflags", "4")]),
                entity("point_clientcommand", "cmd", &[]),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn speedmod_scales_time_and_toggles_the_flashlight() {
        let world = world();
        let mut scene = Scene::new(&world);
        assert!(scene.send_named("slow", "ModifySpeed", "0.2", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert_eq!(scene.player_mods.time_scale(), 0.2);
        assert!(scene.send_named("slow", "ModifySpeed", "1", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert_eq!(scene.player_mods.time_scale(), 1.);
    }

    #[test]
    fn clientcommand_queues_its_line_for_the_console() {
        let world = world();
        let mut scene = Scene::new(&world);
        assert!(scene.send_named("cmd", "Command", "give item_suit", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert_eq!(scene.player_mods.client_commands, vec!["give item_suit"]);
    }
}
