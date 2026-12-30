//! Inputs that only entities of one class take, by class name. [`Scene::deliver`] asks the
//! class's handler first; an input the handler does not take falls back to the inputs every
//! entity takes (Kill, Enable, SetParent, ...), then is reported as unsupported.

use super::{Pending, Scene};
use glam::Vec3;
use modkit_core::{Entity, World};

mod aircraft;
mod beams;
mod client;
mod devices;
#[cfg(test)]
mod door_tests;
mod doors;
mod env;
mod lights;
mod logic;
mod map_effects;
mod objects;
mod player;
mod render;
mod scenes;
mod spawners;
mod trains;
mod triggers;

/// One input being delivered to an entity.
pub(super) struct Delivery<'a> {
    pub world: &'a World,
    pub id: usize,
    pub pending: &'a Pending,
    /// The player's feet, for `OpenAwayFrom !player`.
    pub player_feet: Vec3,
    pub entity: &'a Entity,
    pub class: &'a str,
    /// The input name, lowercased.
    pub input: &'a str,
    /// The parameter as a number (0 when it is not one).
    pub value: f32,
}

/// Runs an input on an entity of its class; `false` when the class does not take that input.
pub(super) type Handler = fn(&mut Scene, &Delivery) -> bool;

/// Class name -> the handler of the inputs only that class takes.
const HANDLERS: &[(&str, Handler)] = &[
    ("player", player::input),
    ("env_fire", beams::fire),
    ("env_firesource", beams::fire),
    ("env_firesensor", beams::fire),
    ("func_breakable_surf", |scene, d| {
        let (parameter, activator) = (&d.pending.parameter, d.pending.activator);
        scene.breakable_surf_input(d.id, d.input, parameter, activator)
    }),
    ("player_weaponstrip", player::weaponstrip),
    ("player_speedmod", client::speedmod),
    ("point_clientcommand", client::client_command),
    ("func_door", doors::door),
    ("func_door_rotating", doors::door),
    ("prop_door_rotating", doors::door),
    ("func_movelinear", doors::movelinear),
    ("func_water_analog", doors::movelinear),
    ("func_button", super::buttons::input),
    ("func_rot_button", super::buttons::input),
    ("momentary_rot_button", super::buttons::input),
    ("func_useableladder", |scene, d| {
        scene.trains.player_ladders.input(d.id, d.input)
    }),
    ("func_tracktrain", trains::tracktrain),
    ("func_rotating", trains::rotating),
    ("func_train", trains::func_train),
    ("func_tank", |scene, d| {
        scene.tank_input(d.world, d.id, d.input, &d.pending.parameter)
    }),
    ("path_track", trains::path_track),
    ("path_corner", trains::path_corner),
    ("point_teleport", trains::point_teleport),
    ("point_playermoveconstraint", player::move_constraint),
    ("prop_physics", objects::object),
    ("prop_physics_multiplayer", objects::object),
    ("prop_physics_override", objects::object),
    ("item_item_crate", objects::object),
    ("func_physbox", objects::object),
    ("func_physbox_multiplayer", objects::object),
    ("func_breakable", objects::breakable),
    ("prop_dynamic", objects::breakable),
    ("prop_dynamic_override", objects::breakable),
    ("phys_ballsocket", devices::constraint),
    ("phys_constraint", devices::constraint),
    ("phys_convert", devices::convert),
    ("phys_hinge", devices::constraint),
    ("phys_lengthconstraint", devices::constraint),
    ("phys_keepupright", devices::drive),
    ("phys_motor", devices::drive),
    ("phys_pulleyconstraint", devices::constraint),
    ("phys_ragdollconstraint", devices::constraint),
    ("phys_slideconstraint", devices::constraint),
    ("phys_thruster", devices::drive),
    ("phys_torque", devices::drive),
    ("point_angularvelocitysensor", devices::sensor),
    ("point_velocitysensor", devices::sensor),
    ("logic_relay", logic::relay),
    ("logic_branch", logic::branch),
    ("logic_case", logic::case),
    ("logic_compare", logic::compare),
    ("math_counter", logic::counter),
    ("math_remap", logic::remap),
    ("point_hurt", super::hurt_points::input),
    ("game_weapon_manager", super::litter::input),
    ("game_ragdoll_manager", super::litter::input),
    ("math_colorblend", logic::color_blend),
    ("logic_achievement", logic::achievement),
    ("trigger_changelevel", triggers::changelevel),
    ("logic_choreographed_scene", scenes::choreographed_scene),
    ("scripted_sequence", scenes::scripted_sequence),
    ("point_template", scenes::template),
    ("npc_metropolice", scenes::rappeller),
    ("npc_combine_s", scenes::rappeller),
    ("npc_vortigaunt", scenes::vortigaunt),
    ("env_entity_maker", spawners::entity_maker),
    ("env_headcrabcanister", spawners::canister),
    ("npc_launcher", spawners::launcher),
    (crate::combine_balls::SPAWNER, spawners::combine_balls),
    (crate::combine_balls::LAUNCHER, spawners::combine_balls),
    ("CAI_BaseNPC", scenes::npc),
    ("point_viewcontrol", env::viewcontrol),
    (super::vehicles::CLASS, super::vehicles::input),
    ("env_zoom", env::zoom),
    ("env_fade", env::fade),
    ("env_fog_controller", env::fog_controller),
    ("env_tonemap_controller", env::tonemap_controller),
    ("color_correction", env::color_correction),
    ("color_correction_volume", env::color_correction),
    ("env_explosion", env::explosion),
    ("env_physexplosion", env::physexplosion),
    ("env_physimpact", env::physimpact),
    ("ambient_generic", env::ambient_generic),
    ("npc_combine_camera", env::combine_camera),
    ("npc_helicopter", aircraft::helicopter),
    ("npc_combinedropship", aircraft::dropship),
    (crate::ai::gunship::CLASS, aircraft::gunship),
    (crate::ai::strider::CLASS, aircraft::strider),
    ("point_spotlight", env::point_spotlight),
    ("env_shake", env::shake),
    ("script_intro", env::script_intro),
    ("env_credits", env::credits),
    ("env_message", env::message),
    ("env_hudhint", env::hud_hint),
    ("game_text", env::game_text),
    ("env_starfield", env::starfield),
    ("env_screenoverlay", super::screen_overlay::input),
    ("material_modify_control", super::material_control::input),
    ("point_commentary_node", env::commentary_node),
    ("light", lights::light),
    ("light_spot", lights::light),
    ("light_glspot", lights::light),
    ("light_dynamic", lights::dynamic),
    ("func_dustcloud", beams::dust),
    ("func_dustmotes", beams::dust),
    ("env_microphone", super::microphones::input),
    ("env_beam", beams::beam),
    ("env_spark", beams::spark),
    ("env_splash", beams::splash),
    ("env_shooter", |scene, d| {
        d.input == "shoot" && scene.env_shooters.shoot(d.id, scene.time)
    }),
    ("env_sprite", beams::sprite),
    ("env_steam", beams::steam_jet),
    ("env_steamjet", beams::steam_jet),
    ("env_smokestack", beams::steam_jet),
    ("env_sun", |scene, d| {
        scene.suns.input(d.id, d.input, &d.pending.parameter)
    }),
    ("env_lightglow", |scene, d| {
        scene.lightglows.input(d.id, d.input, &d.pending.parameter)
    }),
    ("ai_sound", super::noises::ai_sound),
    (crate::vehicles::AIRBOAT, |scene, d| {
        scene.vehicle_input(d.world, d.id, d.input, d.value != 0.)
    }),
    (crate::apc::CLASS, |scene, d| {
        scene.car_input(d.world, d.id, (d.input, &d.pending.parameter))
    }),
    (crate::vehicles::JEEP, |scene, d| {
        scene.car_input(d.world, d.id, (d.input, &d.pending.parameter))
    }),
    ("npc_vehicledriver", |scene, d| {
        scene.driver_input(d.id, d.input, &d.pending.parameter)
    }),
    (crate::apc::DRIVER_CLASS, |scene, d| {
        scene.driver_input(d.id, d.input, &d.pending.parameter)
    }),
    ("func_vehicleclip", |scene, d| {
        scene.vehicle_clip_input(d.id, d.input)
    }),
    ("env_muzzleflash", map_effects::burst),
    ("env_dustpuff", map_effects::burst),
    ("env_ar2explosion", map_effects::burst),
    ("env_flare", map_effects::flare),
    (crate::placed_systems::CLASS, |scene, d| {
        scene.placed_system_input(d.world, d.id, d.input)
    }),
    (crate::scalable_props::CLASS, map_effects::scale_prop),
    (crate::scalable_props::CORE_BALL, map_effects::scale_prop),
    ("func_smokevolume", map_effects::smoke_volume),
    ("env_particlescript", map_effects::particle_script),
    ("env_effectscript", map_effects::particle_script),
    ("env_citadel_energy_core", map_effects::energy_core),
    ("env_alyxemp", map_effects::energy_core),
    ("item_suitcharger", |scene, d| {
        scene.charger_input(d.world, d.id, d.input, d.value)
    }),
    ("item_dynamic_resupply", |scene, d| {
        scene.resupply_input(d.id, d.input)
    }),
];

pub(super) use render::hidden_by_render;

pub(super) use lights::{follow_lights, light_lamps, spawn_lights, use_styles};

/// The handler of `class`'s own inputs, if it has any.
pub(super) fn handler(class: &str) -> Option<Handler> {
    HANDLERS
        .iter()
        .find(|(name, _)| *name == class)
        .map(|&(_, handler)| handler)
}

/// The inputs of the entity's class, and the contexts that every entity can have. Derived NPCs
/// also inherit the base inputs, including classes with their own handler.
pub(super) fn dispatch(scene: &mut Scene, d: &Delivery) -> bool {
    if matches!(d.input, "addcontext" | "removecontext" | "clearcontext") {
        scene.context_input(d.world, d.id, d.input, &d.pending.parameter);
        return true;
    }
    handler(d.class).is_some_and(|handle| handle(scene, d))
        || (crate::npc_makers::is_npc_class(d.class)
            && handler("CAI_BaseNPC").is_some_and(|handle| handle(scene, d)))
        || render::input(scene, d)
}

/// The local player uses a sentinel id rather than an entry in map entity storage.
pub(super) fn deliver_player(scene: &mut Scene, world: &World, id: usize, p: &Pending, feet: Vec3) {
    if id != usize::MAX {
        scene.unsupported_input("player", &p.input);
        return;
    }
    let entity = Entity {
        properties: Vec::new(),
    };
    let delivery = Delivery {
        world,
        id: usize::MAX,
        pending: p,
        player_feet: feet,
        entity: &entity,
        class: "player",
        input: &p.input.to_lowercase(),
        value: 0.,
    };
    if handler("player").is_some_and(|handler| handler(scene, &delivery)) {
        scene.diagnostics.inputs_delivered += 1;
    } else {
        scene.unsupported_input("player", &p.input);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_class_has_one_handler() {
        for (i, (class, _)) in HANDLERS.iter().enumerate() {
            assert!(
                HANDLERS[i + 1..].iter().all(|(other, _)| other != class),
                "duplicate {class}"
            );
        }
        assert!(handler("func_door").is_some());
        assert!(
            handler("FUNC_DOOR").is_none(),
            "class names compare exactly"
        );
        assert!(handler("func_brush").is_none());
    }
}
