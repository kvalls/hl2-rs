//! Shared actor preparation and fixed-step scene locomotion orchestration.
use crate::{entities::Scene, physics::Physics};
use anyhow::Result;
use modkit_core::{
    movement::{Player, TICK},
    World,
};
use source_assets::vpk::Vfs;

pub fn prepare_choreography_animations(world: &mut World, vfs: &Vfs, scene: &Scene) {
    prepare_actor_animations(world, vfs, scene.required_animation_clips(world));
}
pub fn prepare_actor_animations(
    world: &mut World,
    vfs: &Vfs,
    clips: std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
) {
    let wanted: Vec<_> = clips
        .into_iter()
        .filter_map(|(key, wanted)| {
            let mut instances = world.model_instances.iter();
            let instance = instances.find(|instance| instance.asset_key() == key)?;
            Some((key, instance.model.clone(), wanted))
        })
        .collect();
    let rigs = source_assets::models::parallel_map(&wanted, |(_, model, wanted)| {
        source_assets::animation::load(vfs, model, wanted)
    });
    for ((key, model, _), rig) in wanted.into_iter().zip(rigs) {
        match rig {
            Ok(rig) => {
                if let Some(current) = world.rigs.get_mut(&key) {
                    let same_skeleton = current.bones.len() == rig.bones.len()
                        && current
                            .bones
                            .iter()
                            .zip(&rig.bones)
                            .all(|(a, b)| a.name == b.name && a.parent == b.parent);
                    if same_skeleton {
                        current.clips.extend(rig.clips);
                        current.merge_sequence_metadata(rig.sequences);
                        current.warnings.extend(rig.warnings);
                    } else {
                        current
                            .warnings
                            .push("choreography clip skeleton differs from loaded model".into());
                    }
                } else {
                    world.rigs.insert(key, rig);
                }
            }
            Err(error) => world
                .warnings
                .push(format!("choreography animations {model}: {error:#}")),
        }
    }
}
/// NPC classes registered with the shared human ground-movement controller.
pub const GROUND_HUMANS: [&str; 2] = ["npc_barney", "npc_kleiner"];
/// Human-hull NPC classes registered for AI goals (step 14); scenes and scripted_sequences
/// move them too while they own the actor. SetHullType(HULL_HUMAN) in CNPC_MetroPolice,
/// CNPC_Combine and CNPC_PlayerCompanion (npc_citizen, npc_alyx) Spawn.
pub const AI_GROUND_HUMANS: [&str; 23] = [
    "npc_metropolice",
    "npc_combine_s",
    "npc_citizen",
    "npc_alyx",
    "npc_zombie",
    "npc_zombie_torso",
    "npc_poisonzombie",
    "npc_fastzombie",
    "npc_headcrab",
    "npc_headcrab_fast",
    "npc_headcrab_black",
    "npc_headcrab_poison",
    "npc_crow",
    "npc_pigeon",
    "npc_seagull",
    // Moved by scenes and scripts (d1_trainstation_01's sweeping vort_sweepy); no AI layer.
    "npc_vortigaunt",
    // CGenericActor (d1_trainstation_05's Lamarr runs to her jump); no AI layer.
    "generic_actor",
    // HULL_HUMAN, MOVETYPE_STEP, bits_CAP_MOVE_GROUND (their Spawn in Source SDK game/server/hl2):
    // moved by scenes and scripts (d1_trainstation_05 waits for Eli's walk); no AI layer.
    "npc_eli",
    "npc_mossman",
    "npc_breen",
    "npc_gman",
    "npc_monk",
    // HULL_WIDE_HUMAN, else the same (CNPC_Dog::Spawn): scripts and scenes move him, no AI layer.
    "npc_dog",
];
/// AI movers' walk/run per weapon class ("" unarmed): Weapon_TranslateActivity of
/// ACT_WALK/ACT_RUN when the model has the result (else the base activity), played as
/// the first sequence with that activity. Variants missing a looping sequence are left
/// out (e.g. the unarmed soldier, whose model has only rifle walks and runs).
/// The jump and climb capabilities of a class, from the sequences of its rig.
fn move_caps(
    vfs: &Vfs,
    model: &str,
    class: &str,
    rig: &modkit_core::animation::Rig,
) -> Result<crate::npc::MoveCaps> {
    if !crate::ai::zombie::is_fast_class(class) {
        return Ok(Default::default());
    }
    let wanted = rig
        .sequences
        .iter()
        .filter(|s| crate::npc::links::ACTIVITIES.contains(&s.activity.as_str()))
        .map(|s| s.name.clone())
        .collect();
    let motion = source_assets::models::read_root_motion(vfs, model, &wanted)?;
    Ok(crate::npc::MoveCaps::for_class(class, &motion))
}
/// The sequences the scripted_sequences naming an actor (m_iszEntity) move it with under
/// CINE_MOVETO_CUSTOM (m_iszCustomMove naming a sequence, not ACT_WALK), and those
/// ForceNPCToActBusy sends it to a hint with.
fn custom_moves(world: &World, actor: usize) -> std::collections::BTreeSet<String> {
    let Some(name) = world.entities[actor].get("targetname") else {
        return Default::default();
    };
    (world.entities.iter())
        .filter(|e| e.class() == "scripted_sequence" && e.get("m_fMoveTo") == Some("3"))
        .filter(|e| {
            e.get("m_iszEntity")
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
        .filter(|e| !crate::entities::custom_move_walks(e))
        .filter_map(|e| e.get("m_iszCustomMove").map(|m| m.trim().to_owned()))
        .chain(crate::ai::actbusy::orders::move_sequences(world, name))
        .collect()
}
/// A sequence and its activity.
type Named = (String, String);
/// Walks and runs by weapon class: the plain ones and move and shoot's aiming ones.
type WeaponGaits = (
    Vec<(String, Named, Named)>,
    std::collections::BTreeMap<String, (Named, Named)>,
);
fn weapon_gaits(rig: &modkit_core::animation::Rig) -> WeaponGaits {
    let sequence = |activity: &str| {
        rig.sequences
            .iter()
            .find(|s| s.activity.eq_ignore_ascii_case(activity))
            .map(|s| s.name.clone())
    };
    let pick = |weapon: &str, base: &str| {
        let activity = crate::npc_weapons::translate(weapon, base)
            .filter(|a| sequence(a).is_some())
            .unwrap_or(base);
        sequence(activity).map(|name| (name, activity.to_owned()))
    };
    let mut choices = Vec::new();
    // Move and shoot's aiming walk/run (StartShootWhileMove needs both sequences).
    let mut aims = std::collections::BTreeMap::new();
    for weapon in std::iter::once("").chain(crate::npc_weapons::NPC_WEAPONS.iter().copied()) {
        // A model without ACT_RUN (the classic zombie, whose NPC_TranslateActivity
        // walks instead) runs with its walk; one without ACT_WALK (the headcrab, whose
        // NPC_TranslateActivity runs instead) walks with its run.
        let walk = pick(weapon, "ACT_WALK").or_else(|| pick(weapon, "ACT_RUN"));
        if let (Some(walk), Some(run)) = (walk.clone(), pick(weapon, "ACT_RUN").or(walk)) {
            choices.push((weapon.to_owned(), walk, run));
        }
        // CBlackHeadcrab's panic scurry (ACT_BLACKHEADCRAB_RUN_PANIC) and the burning
        // zombie's walk (CNPC_BaseZombie::NPC_TranslateActivity: ACT_WALK and
        // ACT_RUN_ON_FIRE -> ACT_WALK_ON_FIRE) for both styles.
        if weapon.is_empty() {
            if let Some(fire) = pick("", crate::ai::zombie::WALK_ON_FIRE) {
                choices.push((
                    crate::ai::zombie::WALK_ON_FIRE.to_owned(),
                    fire.clone(),
                    fire,
                ));
            }
            if let Some(panic) = pick("", crate::ai::headcrab::RUN_PANIC) {
                choices.push((
                    crate::ai::headcrab::RUN_PANIC.to_owned(),
                    panic.clone(),
                    panic,
                ));
            }
        }
        if let (Some(walk), Some(run)) = (pick(weapon, "ACT_WALK_AIM"), pick(weapon, "ACT_RUN_AIM"))
        {
            aims.insert(weapon.to_owned(), (walk, run));
        }
    }
    (choices, aims)
}
fn locomotion_variants(
    vfs: &Vfs,
    model: &str,
    rig: &modkit_core::animation::Rig,
    custom: &std::collections::BTreeSet<String>,
) -> Result<std::collections::BTreeMap<String, crate::npc::Locomotion>> {
    use crate::npc::MoveStyle;
    let (choices, aims) = weapon_gaits(rig);
    let required: std::collections::BTreeSet<String> = choices
        .iter()
        .flat_map(|(_, walk, run)| [walk.0.clone(), run.0.clone()])
        .chain(custom.iter().map(|name| name.to_lowercase()))
        .collect();
    let wanted = required
        .iter()
        .cloned()
        .chain(
            aims.values()
                .flat_map(|(walk, run)| [&walk.0, &run.0])
                .filter(|name| rig.clips.contains_key(*name))
                .cloned(),
        )
        .collect();
    let sequences =
        source_assets::models::read_root_motion(vfs, model, &wanted).or_else(|error| {
            if required == wanted {
                Err(error)
            } else {
                source_assets::models::read_root_motion(vfs, model, &required)
            }
        })?;
    Ok(choices
        .into_iter()
        .map(|(weapon, walk, run)| {
            let mut locomotion = crate::npc::Locomotion::from_named(
                &sequences,
                [
                    (MoveStyle::Walk, &walk.0, &walk.1),
                    (MoveStyle::Run, &run.0, &run.1),
                ],
            );
            if let Some((walk, run)) = aims.get(&weapon) {
                locomotion.set_aim((&walk.0, &run.0), &sequences);
            }
            for name in custom {
                locomotion.set_custom(name, &sequences);
            }
            (weapon, locomotion)
        })
        .filter(|(_, locomotion)| locomotion.complete())
        .collect())
}
/// The map's node graph (maps/graphs/<map>.ain), None (with a world warning) when it is
/// missing or does not parse.
fn load_graph(
    world: &mut World,
    vfs: &Vfs,
    map: &str,
    revision: u32,
) -> Option<source_assets::navigation::Graph> {
    let parsed = vfs
        .read(&format!("maps/graphs/{map}.ain"))
        .and_then(|data| {
            data.map(|d| source_assets::navigation::Graph::parse(&d))
                .transpose()
        });
    let mut graph = parsed.unwrap_or_else(|error| {
        world.warnings.push(format!("NPC graph: {error:#}"));
        None
    });
    if let Some(graph) = &mut graph {
        if graph.map_revision != revision {
            let behind = format!("of map revision {}, not {revision}", graph.map_revision);
            world
                .warnings
                .push(format!("NPC graph {behind}: taken as shipped"));
        }
        crate::npc::made_links::add(world, graph);
    }
    graph
}
/// A plain actor whose model has neither a walk nor a run (a face on a screen), or Eli in his pod
/// (CNPC_Eli::Spawn: with a parent he cannot move).
fn stands_only(world: &World, instance: &modkit_core::ModelInstance) -> bool {
    let actor = instance.entity.map(|id| &world.entities[id]);
    let held = |e: &modkit_core::Entity| e.get("parentname").is_some_and(|name| !name.is_empty());
    if actor.is_some_and(|e| e.class() == "npc_eli" && held(e)) {
        return true;
    }
    actor.is_some_and(modkit_core::Entity::is_plain_actor)
        && !world.rigs.get(&instance.asset_key()).is_some_and(|rig| {
            (rig.sequences.iter()).any(|s| matches!(s.activity.as_str(), "ACT_WALK" | "ACT_RUN"))
        })
}
/// VFS-derived registration data for one ground or AI actor, safe to build off the main thread.
pub struct PreparedActor {
    class: String,
    ai_only: bool,
    scale: f32,
    ground: crate::npc_probe::GroundConfig,
    motion: crate::npc::Locomotion,
    variants: Option<std::collections::BTreeMap<String, crate::npc::Locomotion>>,
    move_caps: crate::npc::MoveCaps,
    view_offset: Option<glam::Vec3>,
}
/// Build `PreparedActor` and the animation clip names needed by its locomotion variants.
fn prepare_actor_data(
    world: &World,
    vfs: &Vfs,
    instance: &modkit_core::ModelInstance,
    actor: usize,
    extra_custom: impl IntoIterator<Item = String>,
) -> Result<Option<(PreparedActor, std::collections::BTreeSet<String>)>> {
    let class = world.entities[actor].class();
    let ai_only = AI_GROUND_HUMANS.contains(&class);
    if !GROUND_HUMANS.contains(&class) && !ai_only || stands_only(world, instance) {
        return Ok(None);
    }
    let hull = crate::ai_hull::entity_hull(&world.entities[actor])
        .unwrap_or(crate::ai_hull::HullType::Human);
    let ground = crate::npc::ground_for_hull(hull, instance.scale, 18., 1.)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let (motion, variants, move_caps, wanted) = if ai_only {
        let rig = world
            .rigs
            .get(&instance.asset_key())
            .ok_or_else(|| anyhow::anyhow!("no rig for {}", instance.model))?;
        let mut custom = custom_moves(world, actor);
        custom.extend(extra_custom);
        let variants = locomotion_variants(vfs, &instance.model, rig, &custom)?;
        let equipment = world.entities[actor]
            .get("additionalequipment")
            .unwrap_or("")
            .to_lowercase();
        let motion = variants
            .get(&equipment)
            .or_else(|| variants.get(""))
            .or_else(|| variants.values().next())
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no walk/run locomotion"))?;
        let wanted = variants
            .values()
            .flat_map(|v| v.required_clips())
            .collect::<std::collections::BTreeSet<_>>();
        let move_caps = move_caps(vfs, &instance.model, class, rig)?;
        (motion, Some(variants), move_caps, wanted)
    } else {
        let motion = crate::npc::Locomotion::load(vfs, &instance.model)?;
        let wanted = motion.required_clips();
        (motion, None, Default::default(), wanted)
    };
    let view_offset = (instance.scale == 1.)
        .then(|| source_assets::models::read_eye_position(vfs, &instance.model))
        .transpose()?;
    Ok(Some((
        PreparedActor {
            class: class.to_owned(),
            ai_only,
            scale: instance.scale,
            ground,
            motion,
            variants,
            move_caps,
            view_offset,
        },
        wanted,
    )))
}
/// Register an already-prepared actor in `controller` using only in-memory tables.
pub fn register_prepared_actor(
    controller: &mut crate::npc::Controller,
    world: &World,
    actor: usize,
    prepared: PreparedActor,
) -> Result<()> {
    let class = prepared.class.as_str();
    if prepared.ai_only {
        controller
            .register_ai_actor(actor, prepared.scale, prepared.ground, prepared.motion)
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        if let Some(variants) = prepared.variants {
            controller.set_locomotion_variants(actor, variants);
        }
        // The zombies, crabs and birds have no bits_CAP_DOORS_GROUP (CZombie pounds on doors).
        if crate::ai::zombie::is_zombie_class(class)
            || crate::ai::headcrab::is_headcrab_class(class)
            || crate::ai::bird::Kind::for_class(class).is_some()
        {
            controller.set_opens_doors(actor, false);
        }
        controller.set_headcrab(actor, crate::ai::headcrab::is_headcrab_class(class));
        controller.set_hint_limit(actor, world);
        controller.set_move_caps(actor, prepared.move_caps);
    } else {
        controller
            .register_actor(actor, prepared.scale, prepared.ground, prepared.motion)
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    }
    controller.set_class(actor, class);
    controller.set_nav_ignored(actor, world, class);
    if let Some(eye_offset) = prepared.view_offset {
        controller
            .set_view_offset(actor, eye_offset)
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    }
    if let Some(rig) = world
        .model_instances
        .iter()
        .find(|instance| instance.entity == Some(actor))
        .and_then(|instance| world.rigs.get(&instance.asset_key()))
    {
        controller.bind_strides(actor, rig);
    }
    Ok(())
}
/// Prepare a single late-precached actor off the main thread and load its required clips into `world`.
pub fn prepare_single_actor(
    world: &mut World,
    vfs: &Vfs,
    actor: usize,
    actbusy_clips: &std::collections::BTreeSet<String>,
) -> Result<Option<PreparedActor>> {
    let Some(instance) = world
        .model_instances
        .iter()
        .find(|instance| instance.entity == Some(actor))
        .cloned()
    else {
        return Ok(None);
    };
    let Some((prepared, mut wanted)) = prepare_actor_data(world, vfs, &instance, actor, [])? else {
        return Ok(None);
    };
    wanted.extend(actbusy_clips.iter().cloned());
    let mut clips = std::collections::BTreeMap::new();
    clips.insert(instance.asset_key(), wanted);
    prepare_actor_animations(world, vfs, clips);
    Ok(Some(prepared))
}
pub fn prepare_npcs(
    world: &mut World,
    vfs: &Vfs,
    map: &str,
    revision: u32,
    scene: &crate::entities::Scene,
) -> crate::npc::Controller {
    let graph = load_graph(world, vfs, map, revision);
    let restrictions = graph
        .as_ref()
        .map(|g| crate::npc::NavRestrictions::from_world(world, g))
        .unwrap_or_default();
    let mut controller = crate::npc::Controller::new(graph, restrictions);
    controller.set_doors(world);
    controller.set_nav_space(&world.nav);
    let mut clips = std::collections::BTreeMap::<String, std::collections::BTreeSet<_>>::new();
    // Normal human hull, step movement and ground/door capabilities are verified per factory:
    // Barney (owned executable) and Kleiner (retail CNPC_Kleiner::Spawn, matching SDK 2013).
    // Other NPC factories need their own hull/motor evidence before being registered here.
    for instance in &world.model_instances {
        let Some(actor) = instance.entity else {
            continue;
        };
        let loaded = prepare_actor_data(
            world,
            vfs,
            instance,
            actor,
            scene.scene_move_sequences(world, actor),
        )
        .and_then(|opt| match opt {
            Some((prepared, wanted)) => {
                register_prepared_actor(&mut controller, world, actor, prepared)?;
                Ok(Some(wanted))
            }
            None => Ok(None),
        });
        match loaded {
            // Actors that share a model each bring their own moves.
            Ok(Some(wanted)) => (clips.entry(instance.asset_key()).or_default()).extend(wanted),
            Ok(None) => {}
            Err(error) => world
                .warnings
                .push(format!("NPC {}: {error:#}", instance.model)),
        }
    }
    add_hint_sequences(world, vfs, &mut clips);
    prepare_actor_animations(world, vfs, clips);
    controller.set_climbers(&world.nav.climbers);
    bind_strides(world, &mut controller);
    controller
}
/// The movers' directional strides, from the clips `prepare_actor_animations` loaded.
fn bind_strides(world: &World, controller: &mut crate::npc::Controller) {
    for instance in &world.model_instances {
        if let (Some(actor), Some(rig)) = (instance.entity, world.rigs.get(&instance.asset_key())) {
            controller.bind_strides(actor, rig);
        }
    }
}
/// Every NPC model also loads the busy sequences of the map's actbusy hints
/// (`actbusy::hint_sequences`: LineIdle01, d1_t01_BreakRoom_WatchBreen).
fn add_hint_sequences(
    world: &World,
    vfs: &Vfs,
    clips: &mut std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
) {
    let anims = crate::ai::actbusy::load_busy_anims(vfs);
    let sequences = crate::ai::actbusy::hint_sequences(world, &anims);
    for wanted in clips.values_mut() {
        wanted.extend(sequences.iter().cloned());
    }
}

pub fn tick_npcs(
    controller: &mut crate::npc::Controller,
    scene: &mut Scene,
    world: &World,
    physics: &mut Physics,
    player: &Player,
    fly: bool,
) {
    scene.carry_npcs(world, physics, controller);
    let poses: Vec<_> = world
        .entities
        .iter()
        .enumerate()
        .filter_map(|(entity, e)| {
            let s = &scene.states[entity];
            if !e.is_actor() || s.killed || !s.visible {
                return None;
            }
            let forward = s.rotation * glam::Vec3::X;
            Some(crate::npc::ActorPose {
                entity,
                feet: s.origin,
                yaw_degrees: forward.y.atan2(forward.x).to_degrees(),
                scripted_by: s.scripted_by.or_else(|| scene.body_sequence_owner(entity)),
            })
        })
        .collect();
    let mut transients: Vec<_> = poses
        .iter()
        .filter_map(|p| {
            controller
                .actor_hull(p.entity)
                .map(|hull| crate::npc_probe::ActorHull {
                    entity: Some(p.entity),
                    feet: p.feet,
                    hull,
                })
        })
        .collect();
    if !fly {
        transients.push(crate::npc_probe::ActorHull {
            entity: None,
            feet: player.feet,
            hull: crate::npc_probe::Hull {
                mins: glam::Vec3::new(-16., -16., 0.),
                maxs: glam::Vec3::new(16., 16., if player.crouched { 36. } else { 72. }),
            },
        });
    }
    scene.overlook_player(world, controller);
    scene.show_doors(world, controller);
    for command in scene.movement_commands.drain(..) {
        match command {
            crate::entities::SceneMoveCommand::Cancel(key) => controller.cancel(key),
            crate::entities::SceneMoveCommand::Start { key, request } => {
                if let Some(pose) = poses.iter().find(|p| p.entity == key.actor) {
                    controller.request(key, request, *pose, physics, &transients);
                }
            }
        }
    }
    for update in controller.tick(physics, &poses, &transients, TICK, false) {
        if let Some(door) = update
            .door
            .filter(|_| controller.opens_doors(update.key.actor))
        {
            scene.npc_open_door(world, door, (update.key.actor, update.feet));
        }
        scene.apply_motor_step(update.key, &controller.motor_step(&update));
    }
    scene.follow_walkers(world);
    let on_foot = (!fly).then_some(player);
    scene.meet_player(world, (&mut *controller, &mut *physics), &poses, on_foot);
    for pose in poses {
        let s = &scene.states[pose.entity];
        physics.set_entity(pose.entity, s.origin, s.rotation, s.collides());
    }
    physics.refresh_entity_queries();
}

pub fn prepare_weapons(
    world: &mut World,
    vfs: &Vfs,
    weapons: &std::collections::BTreeMap<String, crate::gameplay::Weapon>,
) -> Result<()> {
    let selected: std::collections::BTreeSet<String> = weapons.keys().cloned().collect();
    prepare_selected_weapons(world, vfs, weapons, &selected)
}

/// Preloads only `selected` weapons from `weapons`.
pub fn prepare_selected_weapons(
    world: &mut World,
    vfs: &Vfs,
    weapons: &std::collections::BTreeMap<String, crate::gameplay::Weapon>,
    selected: &std::collections::BTreeSet<String>,
) -> Result<()> {
    for class in selected {
        if let Some(w) = weapons.get(class) {
            prepare_weapon(world, vfs, w)?;
        }
    }
    Ok(())
}

/// Loads one weapon's `#0`/`#1` viewmodels and animation rig into `world`.
pub fn prepare_weapon(world: &mut World, vfs: &Vfs, w: &crate::gameplay::Weapon) -> Result<()> {
    let mut wanted: std::collections::BTreeSet<String> = [
        "idle01",
        "idle01empty",
        "idle",
        "fire",
        "fire1",
        "fire2",
        "fire3",
        "fire4",
        "fire01",
        "fire02",
        "fire03",
        "fire04",
        "altfire",
        "shake",
        "ir_fire2",
        "reload",
        "reload1",
        "reload2",
        "reload3",
        "pump",
        "dryfire",
        "ir_idle",
        "ir_draw",
        "ir_fire",
        "ir_reload",
        "draw",
        "drawempty",
        // SendWeaponAnim picks among every sequence of these (crowbar swings, dry fire).
        "act_vm_misscenter",
        "act_vm_hitcenter",
        "act_vm_dryfire",
        // weapon_frag (v_grenade.mdl)
        "drawbackhigh",
        "drawbacklow",
        "throw",
        "roll",
        "lob",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    // The remaining arsenal (and custom mod weapons) resolve sequences from activities
    // (SendWeaponAnim), so those viewmodels load every sequence carrying these activities.
    let activities = [
        "act_vm_draw",
        "act_vm_idle",
        "act_vm_fidget",
        "act_vm_primaryattack",
        "act_vm_secondaryattack",
        "act_vm_reload",
        "act_vm_holster",
        "act_vm_haulback",
        "act_vm_throw",
        "act_vm_dryfire",
        "act_vm_idle_lowered",
        "act_vm_lowered_to_idle",
        "act_vm_idle_to_lowered",
        "act_crossbow_draw_unloaded",
    ];
    if !matches!(
        w.class.as_str(),
        "weapon_crowbar"
            | "weapon_pistol"
            | "weapon_357"
            | "weapon_smg1"
            | "weapon_ar2"
            | "weapon_shotgun"
            | "weapon_frag"
    ) {
        wanted.extend(activities.iter().map(|a| (*a).to_owned()));
    }
    let key = format!("{}#0", w.viewmodel.to_lowercase());
    let base = source_assets::models::read_model(vfs, &w.viewmodel, 0)?;
    // Skin 1 (the crossbow's glowing bolt, CWeaponCrossbow::SetSkin): kept when any
    // surface material differs; the host draws only the differing surfaces.
    let alternate = source_assets::models::read_model(vfs, &w.viewmodel, 1)?;
    if alternate.len() == base.len()
        && alternate
            .iter()
            .zip(&base)
            .any(|(a, b)| a.material != b.material)
    {
        world
            .model_assets
            .insert(format!("{}#1", w.viewmodel.to_lowercase()), alternate);
    }
    world.model_assets.insert(key.clone(), base);
    world.rigs.insert(
        key,
        source_assets::animation::load(vfs, &w.viewmodel, &wanted)?,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_every_walker_of_the_first_map_walks_slower_sideways() {
        let game = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount(&game).unwrap();
        let map = "d1_trainstation_01";
        let data = std::fs::read(game.join(format!("hl2/maps/{map}.bsp"))).unwrap();
        let mut world = source_assets::bsp::Bsp::parse(&data)
            .unwrap()
            .world(map)
            .unwrap();
        source_assets::models::append_models(&mut world, &vfs);
        let scene = crate::entities::Scene::new(&world);
        let npcs = prepare_npcs(&mut world, &vfs, map, 0, &scene);
        let mut walkers = std::collections::BTreeSet::new();
        for actor in world.model_instances.iter().filter_map(|i| i.entity) {
            let class = world.entities[actor].class();
            if class == "npc_vortigaunt" || !npcs.has_actor(actor) {
                continue;
            }
            // Barney walks for scenes only: his walk is not an AI mover's.
            let ratio = npcs.walk_ratio(actor, 90.);
            let ratio = ratio.unwrap_or_else(|| panic!("{class} {actor}: no strides"));
            assert!((0.5..0.8).contains(&ratio), "{class} {actor}: {ratio}");
            walkers.insert(class);
        }
        assert!(walkers.contains("npc_barney"), "{walkers:?}");
        assert!(walkers.contains("npc_citizen"), "{walkers:?}");
        assert!(walkers.contains("npc_metropolice"), "{walkers:?}");
    }
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_vortigaunt_sweeps_to_his_spots_with_the_broom_walk() {
        use crate::npc::MoveStyle;
        let vfs = Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        let model = "models/vortigaunt_slave.mdl";
        let wanted = source_assets::models::HUMANOID_AI_ACTIVITIES
            .iter()
            .map(|a| a.to_lowercase())
            .collect();
        let rig = source_assets::animation::load(&vfs, model, &wanted).unwrap();
        let custom = ["Walk_all_HoldBroom".to_owned()].into();
        let variants = locomotion_variants(&vfs, model, &rig, &custom).unwrap();
        let keys: Vec<_> = variants.keys().collect();
        let v = variants
            .get("")
            .unwrap_or_else(|| panic!("variants {keys:?}"));
        assert_eq!(v.custom_failure, None);
        let broom = MoveStyle::custom("walk_all_holdbroom");
        assert_eq!(v.sequence_name(broom), "walk_all_holdbroom");
        assert!(v.required_clips().contains("walk_all_holdbroom"));
    }
    fn zombie_rig(vfs: &Vfs) -> modkit_core::animation::Rig {
        let wanted = source_assets::models::NPC_BASE_AI_ACTIVITIES
            .iter()
            .chain(source_assets::models::ZOMBIE_AI_ACTIVITIES)
            .map(|a| a.to_lowercase())
            .collect();
        source_assets::animation::load(vfs, "models/zombie/classic.mdl", &wanted).unwrap()
    }
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_ai_movers_walk_and_run_with_their_weapon_sequences() {
        use crate::npc::MoveStyle;
        let vfs = Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        // Humanoid rigs load the HUMANOID_AI_ACTIVITIES (the walk/run translations too).
        let wanted = source_assets::models::HUMANOID_AI_ACTIVITIES
            .iter()
            .map(|a| a.to_lowercase())
            .collect();
        let rig = |model: &str| source_assets::animation::load(&vfs, model, &wanted).unwrap();
        let names = |model: &str, weapon: &str| {
            let variants =
                locomotion_variants(&vfs, model, &rig(model), &Default::default()).unwrap();
            let v = &variants[weapon];
            (
                v.sequence_name(MoveStyle::Walk),
                v.sequence_name(MoveStyle::Run),
            )
        };
        // combine_soldier: only rifle walks/runs (no unarmed variant).
        let soldier = "models/combine_soldier.mdl";
        assert_eq!(
            names(soldier, "weapon_smg1"),
            ("walk_all".into(), "runall".into())
        );
        assert_eq!(
            names(soldier, "weapon_ar2"),
            ("walk_all".into(), "runall".into())
        );
        assert!(
            !locomotion_variants(&vfs, soldier, &rig(soldier), &Default::default())
                .unwrap()
                .contains_key("")
        );
        // A male citizen: unarmed walk_all/run_all, armed ACT_WALK/RUN_RIFLE.
        let citizen = "models/humans/group01/male_07.mdl";
        assert_eq!(names(citizen, ""), ("walk_all".into(), "run_all".into()));
        assert_eq!(
            names(citizen, "weapon_smg1"),
            ("walkholdall1".into(), "run_holding_all".into())
        );
        // The classic zombie has no ACT_RUN: it walks for both (CZombie translates
        // ACT_RUN to ACT_WALK), on "walk" despite its 1e-4 sideways drift.
        let zombie = "models/zombie/classic.mdl";
        assert_eq!(names(zombie, ""), ("walk".into(), "walk".into()));
        // Burning (ACT_WALK_ON_FIRE): firewalk for both.
        let variants =
            locomotion_variants(&vfs, zombie, &zombie_rig(&vfs), &Default::default()).unwrap();
        let fire = &variants[crate::ai::zombie::WALK_ON_FIRE];
        assert_eq!(
            (
                fire.sequence_name(MoveStyle::Walk),
                fire.sequence_name(MoveStyle::Run)
            ),
            ("firewalk".into(), "firewalk".into())
        );
    }
    /// d1_trainstation_01: Barney walks through the brush that keeps everybody else out of the
    /// interrogation hall (`excludednpc`), moved by his scene and not by an AI.
    #[test]
    fn a_scripted_actor_passes_the_brushes_that_exclude_its_class() {
        let brush = [("classname", "func_brush"), ("excludednpc", "npc_barney")];
        let world = World {
            entities: vec![modkit_core::Entity {
                properties: brush.map(|(k, v)| (k.to_owned(), v.to_owned())).to_vec(),
            }],
            ..Default::default()
        };
        for (class, passes) in [("npc_barney", vec![3, 0]), ("npc_metropolice", vec![3])] {
            for ai_only in [false, true] {
                let mut controller = crate::npc::Controller::new(None, Default::default());
                let prepared = PreparedActor {
                    class: class.to_owned(),
                    ai_only,
                    scale: 1.,
                    ground: crate::npc::normal_human(1., 18., 1.).unwrap(),
                    motion: crate::npc::tests::locomotion(),
                    variants: None,
                    move_caps: Default::default(),
                    view_offset: None,
                };
                register_prepared_actor(&mut controller, &world, 3, prepared).unwrap();
                assert_eq!(controller.passes(3), passes, "{class} {ai_only}");
            }
        }
    }
    #[test]
    fn prepare_single_actor_skips_classes_without_ground_or_ai_controller() {
        let vfs = Vfs::default();
        let mut world = World {
            entities: vec![modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "npc_strider".into()),
                    ("model".into(), "models/combine_strider.mdl".into()),
                ],
            }],
            model_instances: vec![modkit_core::ModelInstance {
                background: false,
                model: "models/combine_strider.mdl".into(),
                origin: glam::Vec3::ZERO,
                angles: glam::Vec3::ZERO,
                skin: 0,
                body: 0,
                scale: 1.,
                kind: "npc_strider".into(),
                solid: true,
                solid_mode: None,
                entity: Some(0),
                look: String::new(),
            }],
            ..Default::default()
        };
        assert!(
            prepare_single_actor(&mut world, &vfs, 0, &Default::default())
                .unwrap()
                .is_none()
        );
    }
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_prepare_single_actor_loads_vortigaunt_locomotion_and_registers() {
        let vfs = Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        let mut world = World {
            entities: vec![crate::ai::spawn::template_entity("npc_vortigaunt", 0).unwrap()],
            ..Default::default()
        };
        source_assets::models::append_models_lod(&mut world, &vfs, 0);
        let prepared = prepare_single_actor(&mut world, &vfs, 0, &Default::default())
            .unwrap()
            .expect("vortigaunt is an AI_GROUND_HUMANS actor");
        let mut controller = crate::npc::Controller::new(None, Default::default());
        register_prepared_actor(&mut controller, &world, 0, prepared).unwrap();
        assert!(controller.has_actor(0));
        let rig = &world.rigs["models/vortigaunt.mdl#0"];
        assert!(rig
            .clips
            .keys()
            .any(|k| k.contains("walk") || k.contains("run")));
    }
}
