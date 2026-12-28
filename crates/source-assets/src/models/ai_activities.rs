//! The activities each AI class's rig preloads, and the sequences a map's entities name.
use modkit_core::{ModelInstance, World};
use std::collections::BTreeSet;

/// Activities every npc_* class may set through the shared AI (the base schedules and
/// tasks, flinches, natural attacks, deaths, jumps and leaps), loaded for every NPC
/// model so classes added later find their sequences; classes add their own lists.
pub const NPC_BASE_AI_ACTIVITIES: &[&str] = &[
    "ACT_IDLE",
    // CAI_ActBusyBehavior's standing busy hint (scripts/actbusy.txt ACT_BUSY_STAND).
    "ACT_BUSY_STAND",
    // CNPC_BaseZombie::NPC_TranslateActivity while burning; CNPC_Combine's burning
    // flail and CNPC_MetroPolice's burning run.
    "ACT_WALK_ON_FIRE",
    "ACT_COMBINE_BUGBAIT",
    "ACT_RUN_ON_FIRE",
    "ACT_IDLE_ON_FIRE",
    "ACT_IDLE_ANGRY",
    "ACT_WALK",
    "ACT_RUN",
    "ACT_TURN_LEFT",
    "ACT_TURN_RIGHT",
    "ACT_MELEE_ATTACK1",
    "ACT_MELEE_ATTACK2",
    "ACT_RANGE_ATTACK1",
    "ACT_RANGE_ATTACK2",
    "ACT_RELOAD",
    "ACT_SMALL_FLINCH",
    "ACT_BIG_FLINCH",
    "ACT_FLINCH_PHYSICS",
    "ACT_COWER",
    "ACT_DIESIMPLE",
    "ACT_DIEBACKWARD",
    "ACT_DIEFORWARD",
    "ACT_DIEVIOLENT",
    // CAI_BaseNPC::SelectDeathPose (the client ragdoll's initial bone velocities).
    "ACT_DIE_FRONTSIDE",
    "ACT_DIE_BACKSIDE",
    "ACT_DIE_LEFTSIDE",
    "ACT_DIE_RIGHTSIDE",
    "ACT_JUMP",
    "ACT_GLIDE",
    "ACT_LAND",
    "ACT_HOP",
    "ACT_LEAP",
    "ACT_CLIMB_UP",
    "ACT_CLIMB_DOWN",
    "ACT_CLIMB_DISMOUNT",
];
/// CNPC_BaseZombie's class activities (DECLARE_ACTIVITY): GetSwatActivity's physics swats,
/// for the zombies that can swat (CanSwatPhysicsObjects: not the fast zombie).
pub const ZOMBIE_AI_ACTIVITIES: &[&str] = &[
    "ACT_ZOM_SWATLEFTMID",
    "ACT_ZOM_SWATRIGHTMID",
    "ACT_ZOM_SWATLEFTLOW",
    "ACT_ZOM_SWATRIGHTLOW",
    // SCHED_ZOMBIE_CHARGE_ENEMY's frustration and SCHED_ZOMBIE_BASH_DOOR (CZombie).
    "ACT_ZOMBIE_TANTRUM",
    "ACT_ZOMBIE_WALLPOUND",
];
/// The activities a class's own AI sets beyond the shared ones: the swatting zombies',
/// CBlackHeadcrab::NPC_TranslateActivity's panic scurry, SCHED_ZOMBIE_POISON_RANGE_ATTACK2's
/// threat, CFastZombie's leap, landings, frenzy and big slash, and the birds' flight.
/// CNPC_Citizen's train ride sequences (npc_citizen17.cpp), loaded for citizens with a
/// map-spawn parent: Sit_Idle, Sit_Exit, Stand, Stand_Exit.
pub const TRAIN_RIDE_SEQUENCES: &[&str] = &[
    "d1_t01_TrainRide_Sit_Idle",
    "d1_t01_TrainRide_Sit_Exit",
    "d1_t01_TrainRide_Stand",
    "d1_t01_TrainRide_Stand_Exit",
];
/// The AI activities and sequences an NPC instance's rig loads beyond the shared lists.
pub fn instance_ai_sequences(world: &World, instance: &ModelInstance) -> Vec<&'static str> {
    let mut out = class_ai_activities(&instance.kind).to_vec();
    let entity = instance.entity.map(|id| &world.entities[id]);
    // Its model may be treated as another class's (`pickups::model_kind`).
    if let Some(entity) = entity.filter(|entity| entity.class() != instance.kind) {
        out.extend(class_ai_activities(entity.class()));
    }
    let parented = entity
        .and_then(|entity| entity.get("parentname"))
        .is_some_and(|p| !p.is_empty());
    if instance.kind == "npc_citizen" && parented {
        out.extend(TRAIN_RIDE_SEQUENCES);
    }
    out
}
pub fn class_ai_activities(class: &str) -> &'static [&'static str] {
    match class {
        "npc_zombie" | "npc_zombie_torso" => ZOMBIE_AI_ACTIVITIES,
        "prop_door_rotating" => &["ACT_DOOR_OPEN", "ACT_DOOR_LOCKED"],
        "prop_vehicle_airboat" => crate::vehicle_models::AIRBOAT_SEQUENCES,
        "prop_vehicle_apc" | "prop_vehicle_jeep" => &["idle"],
        "npc_headcrab_black" | "npc_headcrab_poison" => &["ACT_BLACKHEADCRAB_RUN_PANIC"],
        "npc_poisonzombie" => &["ACT_ZOMBIE_POISON_THREAT"],
        "item_healthcharger" | "item_suitcharger" => &["emptyclick"],
        "item_ammo_crate" => &["open", "close"],
        "npc_crow" | "npc_pigeon" | "npc_seagull" => &[
            "ACT_FLY",
            "ACT_CROW_TAKEOFF",
            "ACT_CROW_SOAR",
            "ACT_CROW_LAND",
        ],
        "npc_combine_camera" => &[
            "ACT_COMBINE_CAMERA_OPEN_IDLE",
            "ACT_COMBINE_CAMERA_CLOSED_IDLE",
            "ACT_COMBINE_CAMERA_CLOSE",
            "deploy",
            "retract",
        ],
        "npc_cscanner" => &["ACT_SCANNER_FLARE_START", "ACT_SCANNER_FLARE_END"],
        "npc_helicopter" => &["ACT_HELICOPTER_DROP_BOMB"],
        "npc_combinegunship" => &["ACT_GUNSHIP_PATROL"],
        "npc_combinedropship" => &[
            "ACT_DROPSHIP_FLY_IDLE_EXAGG",
            "ACT_DROPSHIP_FLY_IDLE_CARGO",
            "ACT_DROPSHIP_LIFTOFF",
        ],
        "prop_dropship_container" => &["open_idle", "close_idle"],
        "npc_manhack" => &["ACT_FLY", "ACT_MANHACK_UNPACK"],
        "npc_vortigaunt" => &["ACT_VORTIGAUNT_HEAL"],
        "npc_barnacle" => &[
            "ACT_BARNACLE_SLURP",
            "ACT_BARNACLE_BITE_HUMAN",
            "ACT_BARNACLE_BITE_PLAYER",
            "ACT_BARNACLE_BITE_SMALL_THINGS",
            "ACT_BARNACLE_CHEW_HUMAN",
            "ACT_BARNACLE_CHEW_SMALL_THINGS",
            "ACT_BARNACLE_TASTE_SPIT",
        ],
        "npc_fastzombie" => &[
            "ACT_FASTZOMBIE_LEAP_STRIKE",
            "ACT_FASTZOMBIE_LAND_RIGHT",
            "ACT_FASTZOMBIE_LAND_LEFT",
            "ACT_FASTZOMBIE_FRENZY",
            "ACT_FASTZOMBIE_BIG_SLASH",
            "ACT_JUMP",
            "ACT_CLIMB_UP",
            "ACT_CLIMB_DISMOUNT",
        ],
        _ => &[],
    }
}
/// Activities the humanoid AI classes (npc_citizen, npc_barney, npc_alyx, npc_combine_s;
/// hl2-simulation ai::humanoid and the base schedules) set, and every acttable result of
/// the weapons they carry (SMG1, AR2, shotgun, pistol, RPG, Alyx gun, crowbar, the citizen
/// package and suitcase; a test in hl2-simulation keeps this in sync with its SDK acttables).
pub const HUMANOID_AI_ACTIVITIES: &[&str] = &[
    // At a mounted gun (ai_behavior_functank.cpp).
    "ACT_IDLE_MANNEDGUN",
    // Down a rope (ai_behavior_rappel.cpp).
    "ACT_RAPPEL_LOOP",
    "ACT_IDLE_ANGRY",
    "ACT_WALK",
    "ACT_RUN",
    "ACT_WALK_AIM",
    "ACT_RUN_AIM",
    "ACT_RANGE_ATTACK1",
    "ACT_RANGE_ATTACK2",
    "ACT_COMBINE_THROW_GRENADE",
    "ACT_COMBINE_AR2_ALTFIRE",
    "ACT_SIGNAL_GROUP",
    "ACT_RELOAD",
    "ACT_SMALL_FLINCH",
    "ACT_BIG_FLINCH",
    "ACT_FLINCH_PHYSICS",
    "ACT_COWER",
    "ACT_COVER_LOW",
    "ACT_RUN_PROTECTED",
    "ACT_TURN_LEFT",
    "ACT_TURN_RIGHT",
    "ACT_MELEE_ATTACK1",
    "ACT_COVER_LOW_RPG",
    "ACT_COVER_PISTOL_LOW",
    "ACT_COVER_SMG1_LOW",
    "ACT_CROUCHIDLE_STIMULATED",
    "ACT_GESTURE_RANGE_ATTACK_AR2",
    "ACT_GESTURE_RANGE_ATTACK_PISTOL",
    "ACT_GESTURE_RANGE_ATTACK_SHOTGUN",
    "ACT_GESTURE_RANGE_ATTACK_SMG1",
    "ACT_GESTURE_RELOAD_PISTOL",
    "ACT_GESTURE_RELOAD_SHOTGUN",
    "ACT_GESTURE_RELOAD_SMG1",
    "ACT_IDLE_AIM_RIFLE_STIMULATED",
    "ACT_IDLE_ANGRY_MELEE",
    "ACT_IDLE_ANGRY_PISTOL",
    "ACT_IDLE_ANGRY_RPG",
    "ACT_IDLE_ANGRY_SHOTGUN",
    "ACT_IDLE_ANGRY_SMG1",
    "ACT_IDLE_PISTOL",
    "ACT_IDLE_RPG",
    "ACT_IDLE_RPG_RELAXED",
    "ACT_IDLE_SHOTGUN_AGITATED",
    "ACT_IDLE_SHOTGUN_RELAXED",
    "ACT_IDLE_SHOTGUN_STIMULATED",
    "ACT_IDLE_SMG1",
    "ACT_IDLE_SMG1_RELAXED",
    "ACT_IDLE_SMG1_STIMULATED",
    "ACT_IDLE_STEALTH_PISTOL",
    "ACT_IDLE_STIMULATED",
    "ACT_IDLE_PACKAGE",
    "ACT_WALK_PACKAGE",
    "ACT_IDLE_SUITCASE",
    "ACT_WALK_SUITCASE",
    "ACT_MELEE_ATTACK_SWING",
    "ACT_RANGE_AIM_AR2_LOW",
    "ACT_RANGE_AIM_PISTOL_LOW",
    "ACT_RANGE_AIM_SMG1_LOW",
    "ACT_RANGE_ATTACK_AR2",
    "ACT_RANGE_ATTACK_PISTOL",
    "ACT_RANGE_ATTACK_PISTOL_LOW",
    "ACT_RANGE_ATTACK_RPG",
    "ACT_RANGE_ATTACK_SHOTGUN",
    "ACT_RANGE_ATTACK_SHOTGUN_LOW",
    "ACT_RANGE_ATTACK_SMG1",
    "ACT_RANGE_ATTACK_SMG1_LOW",
    "ACT_READINESS_PISTOL_AGITATED_TO_STIMULATED",
    "ACT_READINESS_PISTOL_RELAXED_TO_STIMULATED",
    "ACT_READINESS_PISTOL_RELAXED_TO_STIMULATED_WALK",
    "ACT_READINESS_PISTOL_STIMULATED_TO_RELAXED",
    "ACT_RELOAD_PISTOL",
    "ACT_RELOAD_PISTOL_LOW",
    "ACT_RELOAD_SHOTGUN",
    "ACT_RELOAD_SHOTGUN_LOW",
    "ACT_RELOAD_SMG1",
    "ACT_RELOAD_SMG1_LOW",
    "ACT_RUN_AIM_PISTOL",
    "ACT_RUN_AIM_RIFLE",
    "ACT_RUN_AIM_RIFLE_STIMULATED",
    "ACT_RUN_AIM_SHOTGUN",
    "ACT_RUN_AIM_STEALTH_PISTOL",
    "ACT_RUN_CROUCH_AIM_RIFLE",
    "ACT_RUN_CROUCH_RIFLE",
    "ACT_RUN_CROUCH_RPG",
    "ACT_RUN_PISTOL",
    "ACT_RUN_RIFLE",
    "ACT_RUN_RIFLE_RELAXED",
    "ACT_RUN_RIFLE_STIMULATED",
    "ACT_RUN_RPG",
    "ACT_RUN_STEALTH_PISTOL",
    "ACT_RUN_STIMULATED",
    "ACT_WALK_AIM_PISTOL",
    "ACT_WALK_AIM_RIFLE",
    "ACT_WALK_AIM_RIFLE_STIMULATED",
    "ACT_WALK_AIM_SHOTGUN",
    "ACT_WALK_AIM_STEALTH_PISTOL",
    "ACT_WALK_CROUCH_AIM_RIFLE",
    "ACT_WALK_CROUCH_RIFLE",
    "ACT_WALK_CROUCH_RPG",
    "ACT_WALK_PISTOL",
    "ACT_WALK_RIFLE",
    "ACT_WALK_RIFLE_RELAXED",
    "ACT_WALK_RIFLE_STIMULATED",
    "ACT_WALK_RPG",
    "ACT_WALK_STEALTH_PISTOL",
    "ACT_WALK_STIMULATED",
    // CAI_ActBusyBehavior sit/lean activities (scripts/actbusy.txt).
    "ACT_BUSY_SIT_CHAIR",
    "ACT_BUSY_SIT_CHAIR_ENTRY",
    "ACT_BUSY_SIT_CHAIR_EXIT",
    "ACT_BUSY_SIT_GROUND",
    "ACT_BUSY_SIT_GROUND_ENTRY",
    "ACT_BUSY_SIT_GROUND_EXIT",
    "ACT_BUSY_LEAN_LEFT",
    "ACT_BUSY_LEAN_LEFT_ENTRY",
    "ACT_BUSY_LEAN_LEFT_EXIT",
    "ACT_BUSY_LEAN_BACK",
    "ACT_BUSY_LEAN_BACK_ENTRY",
    "ACT_BUSY_LEAN_BACK_EXIT",
];

/// The sequences the map's entities name: what props and scripts play, what a
/// scripted_sequence moves its actor with (m_iszCustomMove), and what an output orders.
pub fn placed_sequences(world: &World) -> BTreeSet<String> {
    const KEYS: [&str; 6] = [
        "DefaultAnim",
        "m_iszPlay",
        "m_iszIdle",
        "m_iszPostIdle",
        "m_iszCustomMove",
        "animation",
    ];
    let named = (world.entities.iter()).flat_map(|e| KEYS.iter().filter_map(|key| e.get(key)));
    let values = world.entities.iter().flat_map(|e| &e.properties);
    let ordered = values.filter_map(|(_, value)| ordered_sequence(value));
    named.chain(ordered).map(str::to_lowercase).collect()
}
/// The sequence that an output ("target,input,parameter,delay,times") orders a prop to play.
fn ordered_sequence(output: &str) -> Option<&str> {
    let mut parts = output.split([',', '\u{1b}']);
    let input = parts.nth(1)?.trim();
    ["SetAnimation", "SetAnimationNoReset", "SetDefaultAnimation"]
        .iter()
        .any(|order| order.eq_ignore_ascii_case(input))
        .then(|| parts.next())?
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

/// studiohdr_t keyvalueindex/keyvaluesize (offsets 312/316 in MDL 44-49): the model's
/// $keyvalues text (prop_data, physgun_interactions, ...).
/// Activities the metrocop AI sets (class schedules, policing, flinches, melee) and
/// their stunstick/pistol/SMG1 acttable translations.
/// (DESIGN 14w adds the pistol, SMG1 and stunstick acttable results.)
pub const METROPOLICE_AI_ACTIVITIES: &[&str] = &[
    // At a mounted gun (ai_behavior_functank.cpp).
    "ACT_IDLE_MANNEDGUN",
    // Down a rope (ai_behavior_rappel.cpp).
    "ACT_RAPPEL_LOOP",
    "ACT_PUSH_PLAYER",
    "ACT_MELEE_ATTACK1",
    "ACT_MELEE_ATTACK_SWING",
    "ACT_ACTIVATE_BATON",
    "ACT_DEACTIVATE_BATON",
    "ACT_POLICE_HARASS1",
    "ACT_POLICE_HARASS2",
    "ACT_IDLE_ANGRY",
    "ACT_IDLE_ANGRY_MELEE",
    "ACT_IDLE_ANGRY_PISTOL",
    "ACT_IDLE_ANGRY_SMG1",
    "ACT_WALK",
    "ACT_RUN",
    "ACT_WALK_PISTOL",
    "ACT_RUN_PISTOL",
    "ACT_WALK_RIFLE",
    "ACT_RUN_RIFLE",
    "ACT_WALK_ANGRY",
    "ACT_SMALL_FLINCH",
    "ACT_BIG_FLINCH",
    "ACT_FLINCH_PHYSICS",
    "ACT_COWER",
    "ACT_RANGE_ATTACK_PISTOL",
    "ACT_RANGE_ATTACK_SMG1",
    "ACT_GESTURE_RANGE_ATTACK_PISTOL",
    "ACT_GESTURE_RANGE_ATTACK_SMG1",
    "ACT_RELOAD_PISTOL",
    "ACT_RELOAD_SMG1",
    "ACT_DUCK_DODGE",
    "ACT_TO_COMBAT_SOUND",
    "ACT_COVER_PISTOL_LOW",
    "ACT_COVER_SMG1_LOW",
    "ACT_GESTURE_RELOAD_PISTOL",
    "ACT_GESTURE_RELOAD_SMG1",
    "ACT_IDLE_PISTOL",
    "ACT_IDLE_SMG1",
    "ACT_IDLE_SMG1_RELAXED",
    "ACT_IDLE_SMG1_STIMULATED",
    "ACT_RANGE_AIM_PISTOL_LOW",
    "ACT_RANGE_AIM_SMG1_LOW",
    "ACT_RANGE_ATTACK1",
    "ACT_RANGE_ATTACK_SMG1_LOW",
    "ACT_RELOAD",
    "ACT_RELOAD_PISTOL_LOW",
    "ACT_RELOAD_SMG1_LOW",
    "ACT_RUN_AIM_PISTOL",
    "ACT_RUN_AIM_RIFLE",
    "ACT_RUN_CROUCH_AIM_RIFLE",
    "ACT_RUN_CROUCH_RIFLE",
    "ACT_RUN_RIFLE_RELAXED",
    "ACT_RUN_RIFLE_STIMULATED",
    "ACT_WALK_AIM_PISTOL",
    "ACT_WALK_AIM_RIFLE",
    "ACT_WALK_CROUCH_AIM_RIFLE",
    "ACT_WALK_CROUCH_RIFLE",
    "ACT_WALK_RIFLE_RELAXED",
    "ACT_WALK_RIFLE_STIMULATED",
];

#[cfg(test)]
mod tests {
    use super::*;
    /// d1_trainstation_01's pacer slid along in his bind pose: his ss_pace scripts move him
    /// with pace_all, which nothing asked for.
    #[test]
    fn a_scripts_custom_move_is_loaded_with_its_other_sequences() {
        let mut world = World::default();
        world.entities.push(modkit_core::Entity {
            properties: [
                ("classname", "scripted_sequence"),
                ("m_iszPlay", "d1_t01_BreakRoom_WatchClock"),
                ("m_iszCustomMove", "Pace_All"),
            ]
            .map(|(k, v)| (k.into(), v.into()))
            .into(),
        });
        let wanted = placed_sequences(&world);
        assert!(wanted.contains("pace_all"), "{wanted:?}");
        assert!(wanted.contains("d1_t01_breakroom_watchclock"));
        assert_eq!(wanted.len(), 2);
    }

    /// The food dispenser's outputs order an animation that no entity names.
    #[test]
    fn an_ordered_animation_is_loaded() {
        let mut world = World::default();
        world.entities.push(modkit_core::Entity {
            properties: [
                ("classname", "logic_relay"),
                (
                    "OnTrigger",
                    "combine_Dispenser,SetAnimation,dispense_Package,0,-1",
                ),
                (
                    "OnTrigger",
                    "door\u{1b}SetDefaultAnimation\u{1b}Open\u{1b}0\u{1b}-1",
                ),
                ("OnTrigger", "food_dispenser_sound,PlaySound,,0,-1"),
                ("OnTrigger", "other,SetAnimation,,0,-1"),
            ]
            .map(|(k, v)| (k.into(), v.into()))
            .into(),
        });
        let wanted: Vec<String> = placed_sequences(&world).into_iter().collect();
        assert_eq!(wanted, ["dispense_package", "open"]);
    }
}
