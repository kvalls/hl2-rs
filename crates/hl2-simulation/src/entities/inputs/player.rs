//! Registered inputs for the local player, which has no map entity index, and of
//! point_playermoveconstraint, which holds him.
use super::{Delivery, Scene};
use crate::player_damage::DamageInfo;

pub(super) fn input(scene: &mut Scene, delivery: &Delivery) -> bool {
    match delivery.input {
        "enableflashlight" => scene.flashlight.request_enabled(true),
        "disableflashlight" => scene.flashlight.request_enabled(false),
        "setdamagefilter" => {
            let filter = delivery.pending.parameter.trim().to_owned();
            let key = (usize::MAX, "damagefilter".to_owned());
            scene.keyvalue_overrides.insert(key, filter);
        }
        "sethealth" => {
            let health = delivery.pending.parameter.trim().parse::<f32>();
            let info = DamageInfo::to_health(health.unwrap_or(0.).trunc(), delivery.player_feet);
            scene.player_damage.push(info);
        }
        // Where his own model takes its light from: nobody sees that model.
        "setlightingorigin" | "setlightingoriginhack" => {}
        "setfogcontroller" => return scene.fog.select_by_name(delivery.pending.parameter.trim()),
        _ => return false,
    }
    true
}

/// CStripWeapons (triggers.cpp): `Strip` removes weapons and ammo; `StripWeaponsAndSuit`
/// also removes the suit and armor.
pub(super) fn weaponstrip(scene: &mut Scene, delivery: &Delivery) -> bool {
    match delivery.input {
        "strip" => scene.strip_player = Some(scene.strip_player.unwrap_or(false)),
        "stripweaponsandsuit" => scene.strip_player = Some(true),
        _ => return false,
    }
    true
}

pub(super) fn move_constraint(scene: &mut Scene, d: &Delivery) -> bool {
    let on = match d.input {
        "turnon" => true,
        "turnoff" => false,
        _ => return false,
    };
    scene.turn_constraint(d.id, d.entity, on);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flashlight::Context;
    use glam::Vec3;
    use modkit_core::{Entity, World};

    #[test]
    fn invalid_entity_id_does_not_deliver_to_the_player() {
        let world = World::default();
        let mut scene = Scene::new(&world);
        scene.send(42, "DisableFlashlight", "");
        scene.tick(&world, Vec3::ZERO, 0.015);
        let state = scene.flashlight.step(
            1,
            true,
            None,
            Context {
                suit: true,
                ..Default::default()
            },
        );
        assert!(state.on && !state.disabled);
    }

    #[test]
    fn player_target_is_independent_of_the_output_activator() {
        let world = World {
            entities: vec![Entity {
                properties: vec![
                    ("classname".into(), "logic_relay".into()),
                    ("OnTrigger".into(), "!player,DisableFlashlight,,0,-1".into()),
                ],
            }],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let context = Context {
            suit: true,
            ..Default::default()
        };
        scene.flashlight.step(1, true, None, context);
        scene.fire(0, "OnTrigger", 0); // The relay, rather than the player, is activator.
        scene.tick(&world, Vec3::ZERO, 0.015);
        let state = scene.flashlight.step(0, true, None, context);
        assert!(state.disabled && !state.on);
        assert!(scene.send_named("!player", "EnableFlashlight", "", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert!(scene.flashlight.step(1, true, None, context).on);
        assert_eq!(scene.diagnostics.inputs_delivered, 2);
    }

    #[test]
    fn a_map_sets_the_players_health() {
        let world = World::default();
        let mut scene = Scene::new(&world);
        assert!(scene.send_named("!player", "SetHealth", "100", 0.));
        assert!(scene.send_named("!player", "SetLightingOriginHack", "spot", 0.));
        let feet = Vec3::new(1., 2., 3.);
        scene.tick(&world, feet, 0.015);
        assert_eq!(scene.player_damage, [DamageInfo::to_health(100., feet)]);
        assert!(scene.diagnostics.unsupported.is_empty());
    }

    #[test]
    fn a_filter_that_nothing_passes_keeps_the_player_unhurt() {
        let filter = [
            ("classname", "filter_activator_class"),
            ("targetname", "nobody"),
            ("filterclass", "!invulnerable"),
            ("Negated", "Allow entities that match criteria"),
        ];
        let world = World {
            entities: vec![Entity {
                properties: filter.map(|(k, v)| (k.into(), v.into())).to_vec(),
            }],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        assert!(scene.player_takes(&world, 1));
        for (name, takes) in [("nobody", false), ("", true)] {
            assert!(scene.send_named("!player", "SetDamageFilter", name, 0.));
            scene.tick(&world, Vec3::ZERO, 0.015);
            assert_eq!(scene.player_takes(&world, 1), takes);
        }
    }

    #[test]
    fn player_weaponstrip_requests_weapon_and_optional_suit_removal() {
        let world = World {
            entities: vec![Entity {
                properties: vec![
                    ("classname".into(), "player_weaponstrip".into()),
                    ("targetname".into(), "strip".into()),
                ],
            }],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        assert!(scene.send_named("strip", "Strip", "", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert_eq!(scene.strip_player.take(), Some(false));

        assert!(scene.send_named("strip", "StripWeaponsAndSuit", "", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert_eq!(scene.strip_player, Some(true));
    }
}
