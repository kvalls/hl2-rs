//! Deterministic map entity I/O. Unsupported inputs are reported instead of silently emulated.
use glam::{Quat, Vec3};
use modkit_core::{parse_vec3, Entity, World};
use serde::Serialize;
use source_assets::scenes::ChoreoScene;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod choreography;
pub mod entity_maker;
mod filters;
mod npc_damage;
pub use npc_damage::NpcDamage;
pub use parts::MovingParts;
pub mod brush_triggers;
pub mod buttons;
pub mod charging;
mod color_correction;
mod door_sounds;
mod facing_queue;
mod giving_way;
mod idles;
mod inputs;
mod io;
mod io_trace;
mod late;
pub use io_trace::IoTrace;
mod microphones;
pub use microphones::Speaker;
mod movers;
mod tick_flags;
pub use choreography::movement::MoveFacing;
pub use tick_flags::TickFlags;
mod next_script;
mod parenting;
mod parts;
mod riding;
pub use parenting::Parent;
pub mod pushers;
mod sequences;
pub(crate) use sequences::custom_move_walks;
mod startup;
pub use startup::weapon_idle_activity;
mod gun_aim;
mod touch;
pub(crate) use touch::own_box;
mod tracktrain;
pub use brush_triggers::WATERY_DEATH_SOUNDS;
pub(crate) mod triggers;
pub use gun_aim::GunAim;
mod turning;
mod types;
pub mod vehicles;
use turning::{angle_diff, clamp_yaw};
pub use types::{ChoreographyState, PhysGunPickup, SceneAnimationState};

/// A base sequence an actor left that still blends over the new one (an entry of the
/// client CSequenceTransitioner's m_animationQueue). It keeps advancing while it fades.
#[derive(Clone, Debug, Serialize)]
pub struct SequenceFade {
    pub sequence: String,
    /// The sequence's own time (seconds) when it was replaced.
    pub time: f32,
    pub changed: f64,
    /// min(previous fadeouttime, new fadeintime).
    pub fade: f32,
}
impl SequenceFade {
    /// C_AnimationLayer::GetFadeout: 1 -> 0 over `fade` on the 3s^2 - 2s^3 spline.
    pub fn weight(&self, now: f64) -> f32 {
        if self.fade <= 0. {
            return 0.;
        }
        let s = 1. - (now - self.changed) as f32 / self.fade;
        if s > 1. {
            1.
        } else if s > 0. {
            3. * s * s - 2. * s * s * s
        } else {
            0.
        }
    }
    /// The sequence time it is drawn at now.
    pub fn time_at(&self, now: f64) -> f32 {
        self.time + (now - self.changed).max(0.) as f32
    }
}
/// The base sequence seen at the last update and the sequences fading out behind it.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SequenceTransitions {
    sequence: String,
    time: f32,
    seen: Option<f64>,
    pub fades: Vec<SequenceFade>,
}
/// studio.h STUDIO_SNAP: the sequence starts without blending from the previous one.
const STUDIO_SNAP: u32 = 0x0002;
pub enum SceneMoveCommand {
    Start {
        key: crate::npc::GoalKey,
        request: crate::npc::MoveRequest,
    },
    Cancel(crate::npc::GoalKey),
}

#[derive(Clone)]
struct MovementAnimation {
    key: crate::npc::GoalKey,
    sequence: String,
    elapsed: f32,
    /// Path direction relative to the turning body (move_yaw pose parameter).
    move_yaw: f32,
    previous: String,
    previous_started: f64,
    previous_done: Option<f64>,
}

enum ScenePause {
    Input,
    Section {
        blocked: bool,
        automated: Option<(bool, f64)>,
    },
    UnsupportedControl,
}
struct Playback {
    elapsed: f64,
    next: usize,
    loops: choreography::control::Loops,
    completed_early: bool,
    pause: Option<ScenePause>,
    actors: Vec<Option<usize>>,
    look_targets: BTreeMap<usize, crate::attention::Target>,
    /// FACE events by index: their targets, and their turns once processed.
    face_targets: BTreeMap<usize, crate::attention::Target>,
    faces: BTreeMap<usize, choreography::facing::Facing>,
}
struct Choreography {
    data: Arc<ChoreoScene>,
    order: Vec<usize>,
    playback: Option<Playback>,
}
#[derive(Clone)]
struct SceneAnimation {
    owner: usize,
    event: usize,
    previous: String,
    previous_started: f64,
    previous_done: Option<f64>,
}
/// The first entity named `name` (FindEntityByName, ignoring case); none for an empty name.
pub(crate) fn named(world: &World, name: &str) -> Option<usize> {
    (!name.is_empty()).then_some(())?;
    world.entities.iter().position(|e| {
        e.get("targetname")
            .is_some_and(|t| t.eq_ignore_ascii_case(name))
    })
}
pub(crate) fn number(e: &Entity, key: &str, default: f32) -> f32 {
    e.get(key)
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}
/// `!target1`..`!target8` name the scene entity's targetN keys.
fn resolve_target_slot<'a>(world: &'a World, scene: usize, name: &'a str) -> &'a str {
    if let Some(slot) = name
        .strip_prefix('!')
        .and_then(|s| s.to_lowercase().strip_prefix("target").map(str::to_owned))
        .and_then(|s| s.parse::<usize>().ok())
    {
        if (1..=8).contains(&slot) {
            return world.entities[scene]
                .get(&format!("target{slot}"))
                .unwrap_or("");
        }
    }
    name
}
fn scene_actor_class(class: &str) -> bool {
    modkit_core::is_actor_class(class) || class.starts_with("prop_dynamic")
}
#[derive(Clone)]
pub(crate) struct Output {
    name: String,
    pub(crate) target: String,
    pub(crate) input: String,
    pub(crate) parameter: String,
    delay: f64,
    remaining: i32,
}
pub(crate) fn output(name: &str, text: &str) -> Option<Output> {
    let separator = if text.contains('\x1b') { '\x1b' } else { ',' };
    let values: Vec<_> = text.split(separator).collect();
    if values.len() != 5 {
        return None;
    }
    let delay = values[3].parse::<f64>().ok()?;
    if !delay.is_finite() || delay < 0. {
        return None;
    }
    Some(Output {
        name: name.into(),
        target: values[0].into(),
        input: values[1].into(),
        parameter: values[2].into(),
        delay,
        remaining: values[4].parse().ok()?,
    })
}
#[derive(Clone)]
struct Pending {
    due: f64,
    sequence: u64,
    target: String,
    input: String,
    parameter: String,
    caller: usize,
    activator: usize,
    opener: Option<Vec3>,
}
#[derive(Clone)]
pub struct State {
    pub origin: Vec3,
    /// The per-tick work this entity's class can have, fixed at spawn: the tick
    /// loop tests bits instead of comparing class strings for every entity.
    tick_flags: TickFlags,
    pub rotation: Quat,
    pub visible: bool,
    /// NPC sleep suppresses drawing and sight without changing its solid body.
    pub ai_sleeping: bool,
    pub enabled: bool,
    pub killed: bool,
    pub animation: String,
    pub default_animation: String,
    pub animation_started: f64,
    /// Fixed sequence time (seconds) for gauge/pose props driven by simulation cycle (`0..duration`).
    pub animation_time_override: Option<f32>,
    animation_done: Option<f64>,
    scene_animation: Option<SceneAnimation>,
    movement_animation: Option<MovementAnimation>,
    /// The AI motor's facing target while moving (AddFacingTarget: point, expiry); the
    /// body turns to it and move_yaw keeps the legs on the path.
    pub ai_move_facing: Option<MoveFacing>,
    /// A standing turn in progress (`Scene::ai_turn`); moving clears it.
    pub ai_turn: Option<turning::AiTurn>,
    /// The gun aim pose of an NPC with bits_CAP_AIM_GUN (`Scene::aim_gun`).
    pub gun_aim: Option<GunAim>,
    /// Whom the body turns to while the NPC walks.
    pub facing: facing_queue::FacingQueue,
    script_actor: Option<usize>,
    pub scripted_by: Option<usize>,
    /// Map I/O can suppress automatic sleep and chatter without taking over the actor.
    pub(crate) in_script: bool,
    /// TurnBoneFollowersOff: nothing meets the bones of npc_dog.
    pub(crate) bones_off: bool,
    /// DisablePlayerCollision of npc_furniture (COLLISION_GROUP_NPC_ACTOR).
    pub(crate) player_goes_through: bool,
    pub(crate) speak_while_scripting: bool,
    /// The scripted_sequence whose post idle holds this actor in NPC_STATE_SCRIPT
    /// (SDK SCRIPT_POST_IDLE: m_hCine stays set until PostIdleDone's CineCleanup; with
    /// SF_SCRIPT_LOOP_IN_POST_IDLE that is never, until cancelled or another script
    /// takes the actor). Only the random look queue reads it; scene ownership stays
    /// with `scripted_by`.
    pub script_post_idle: Option<usize>,
    script_finish: Option<f64>,
    /// A scripted_sequence's walk/run to its mark (SCHED_SCRIPTED_WALK/RUN) in progress.
    script_move: Option<crate::npc::GoalKey>,
    /// When that move's actor is planted on the mark (`finish_script_move`).
    script_plant_at: Option<f64>,
    /// MoveToPosition (m_bWaitForBeginSequence): the actor idles on the mark until BeginSequence.
    script_wait: bool,
    post_idle_done: Option<(f64, usize)>,
    shuffle: Vec<usize>,
    last_shuffle: Option<usize>,
    base_origin: Vec3,
    base_rotation: Quat,
    translation: Vec3,
    angle: f32,
    axis: Vec3,
    fraction: f32,
    target: f32,
    rate: f32,
    pub locked: bool,
    return_at: Option<f64>,
    wait: f64,
    /// Entities touching this trigger, in touch order (CBaseTrigger m_hTouchingEntities).
    touchers: Vec<usize>,
    /// The trigger has touched everything inside it since it last became active.
    touch_armed: bool,
    last_trigger: f64,
    pub value: f32,
    /// When a timer fires next, and from when on a relay fires again.
    timer_at: f64,
    outputs: Vec<Output>,
    /// Movement hierarchy parent (CBaseEntity::SetParent), optionally an attachment.
    pub parent: Option<Parent>,
    /// Dead but still in the world, playing its own death (a barnacle on its ceiling): drawn,
    /// not solid and no target.
    pub corpse: bool,
    /// FSOLID_NOT_SOLID set by the entity itself (a cracked func_breakable_surf): drawn, no collider.
    pub not_solid: bool,
    /// Solid though its `rendermode` hides it: a button over the model of one.
    pub solid_unseen: bool,
    /// Solid on an animated attachment too (`vehicles::passes_player`).
    pub solid_attached: bool,
}
impl State {
    /// A door at or going to its closed position (TS_AT_BOTTOM / TS_GOING_DOWN).
    pub fn door_closed(&self) -> bool {
        self.target <= 0.
    }
    /// How far a door or other mover is from its closed place, as a share of its way: 0 to 1.
    pub fn opened(&self) -> f32 {
        self.fraction.clamp(0., 1.)
    }
    /// Out of play: removed, or a corpse still in the world.
    pub fn dead(&self) -> bool {
        self.killed || self.corpse
    }
    pub fn is_visible(&self) -> bool {
        self.visible && !self.killed && !self.ai_sleeping
    }
    /// The actor plays authored locomotion (IsMoving for look-target choice).
    pub fn is_moving(&self) -> bool {
        self.movement_animation.is_some()
    }
    /// Whether the entity's collider takes part in queries. Gear parented to an animated
    /// attachment (helmets on NPCs) moves with its parent's hierarchy and must not block
    /// that parent; native traces skip hierarchy children of the moving entity.
    pub fn collides(&self) -> bool {
        !self.killed
            && !self.corpse
            && !self.not_solid
            && (self.visible || self.solid_unseen)
            && (self.solid_attached || self.parent.as_ref().is_none_or(|p| p.attachment.is_none()))
    }
}
/// Classes whose own movement code positions them; map-spawn `parentname` is not
/// applied to them here (moving hierarchies remain unfinished).
fn self_positioned(class: &str) -> bool {
    // CFuncBrush and triggers have no movement of their own and doors travel in their
    // parent's frame: parented ones follow it (d1_trainstation_01's car door and triggers). Nor
    // has CBreakable: the glass of a door moves with it (ep1_c17_02a).
    !matches!(
        class,
        "func_brush" | "func_monitor" | "func_breakable" | "func_vehicleclip"
    ) && !movers::travels(class)
        && ["func_", "prop_door", "prop_physics", "npc_"]
            .iter()
            .any(|p| class.starts_with(p))
}
/// The local player in trigger_hurt toucher lists.
const PLAYER: usize = usize::MAX;
#[derive(Clone, Debug)]
struct HurtState {
    /// m_flDamage (grows under damagemodel 1).
    damage: f32,
    /// Next HurtThink; None when the think is cleared.
    next: Option<f64>,
    reset_at: f64,
    /// m_hurtEntities: hurt by the last HurtAllTouchers (PLAYER is the player).
    hurt: Vec<usize>,
    /// Touchers seen in the previous tick, for EndTouch.
    touching: Vec<usize>,
}
#[derive(Default, Serialize)]
pub struct Diagnostics {
    /// The last impacts that damaged physics props.
    pub prop_hits: std::collections::VecDeque<crate::impact_damage::PropHit>,
    pub inputs_delivered: u64,
    pub outputs_fired: u64,
    pub trigger_entries: u64,
    pub door_completions: u64,
    pub unsupported: BTreeMap<String, u64>,
    pub malformed_outputs: usize,
    pub budget_exhaustions: u64,
    pub scenes_loaded: usize,
    pub scene_events_started: u64,
    pub scene_completions: u64,
    /// Scene captions dropped by the caption radius (AttenuateCaption).
    pub attenuated_captions: u64,
}
/// The idle activity a metrocop starts and returns to (CAI_BaseNPC idles on ACT_IDLE;
/// CBaseCombatCharacter::Weapon_TranslateActivity maps it through the held weapon's
/// acttable: weapon_pistol -> ACT_IDLE_PISTOL, weapon_smg1/ar2/shotgun -> ACT_IDLE_SMG1;
/// weapon_stunstick has no ACT_IDLE entry). The sequence is then a weighted choice
/// (SelectWeightedSequence: police.mdl batonidle1 x2 / batonidle2 x1). Before this,
/// every cop without DefaultAnim played "Idle_Baton", a sequence without an activity
/// that leans forward with an arm across the chest (owner report, session 17).
pub fn metropolice_idle_activity(entity: &Entity) -> &'static str {
    weapon_idle_activity(entity.get("additionalequipment").unwrap_or(""))
}
#[derive(Default)]
pub struct Scene {
    pub states: Vec<State>,
    /// Original map and slot for entities brought across a landmark.
    pub arrivals: BTreeMap<usize, (String, usize)>,
    /// KeyValues set at runtime by AddOutput, by (entity, lowercase key).
    pub keyvalue_overrides: BTreeMap<(usize, String), String>,
    /// Bumped by each SetLightingOrigin/SetLightingOriginHack input that changes a model's
    /// lighting origin: the host resolves them again (lighting_origins::resolve).
    pub lighting_origin_changes: u32,
    pub time: f64,
    sequence: u64,
    random: u64,
    queue: Vec<Pending>,
    /// Every entity's origin at the previous trigger pass: NPCs and objects refresh their
    /// touches only when they move (PhysicsTouchTriggers after a step).
    touch_origins: Vec<Vec3>,
    touch_candidates: touch::Candidates,
    pub diagnostics: Diagnostics,
    pub transition: Option<(String, String)>,
    pub sounds: Vec<crate::sounds::SoundRequest>,
    /// Captions from choreographed speech this tick.
    pub captions: Vec<crate::captions::CaptionRequest>,
    /// Active ambient_generic modulation, inputs and 5 Hz RampThink state.
    pub ambient: crate::ambient::AmbientManager,
    pub chargers: crate::chargers::Chargers,
    pub crates: crate::crates::Crates,
    /// env_soundscape selection for the local player (SDK server soundscape system).
    pub soundscape: crate::soundscapes::Selector,
    /// Damage dealt to the player this tick; negative amounts heal.
    pub player_damage: Vec<crate::player_damage::DamageInfo>,
    /// Global entity states (env_global); carried across level changes by the host.
    pub globals: crate::globals::Globals,
    /// Damage dealt to entities by scene logic (trigger_hurt) this tick.
    pub entity_damage: Vec<crate::projectiles::Damage>,
    /// Breakable brushes and props: what broke, and what touch, pressure and impacts do.
    pub breakables: crate::breakables::Breakables,
    /// Burning props (CEntityFlame).
    pub fires: crate::fire::Fires,
    /// This tick's bullet impact effects, for the projectile effect list.
    pub impact_effects: Vec<crate::projectiles::Effect>,
    pub aftermath: crate::impact_damage::Aftermath,
    /// Props broken this tick (CBreakableProp::Break), for the gib spawner.
    pub prop_breaks: Vec<crate::gibs::PropBreak>,
    /// Explosive props broken this tick (CBreakableProp::Break -> ExplosionCreate):
    /// world-space center, integer magnitude and radius, PropaneTank.Burst, attacker.
    pub prop_explosions: Vec<(Vec3, f32, f32, bool, crate::projectiles::Attacker)>,
    /// env_explosions told to explode this tick.
    pub env_explosions: Vec<crate::projectiles::EnvExplosion>,
    /// PROPINTER_PHYSGUN_BREAK_EXPLODE breaks this tick: the break origin, m_explodeRadius
    /// and the attacker whose damage filter the ignition passes (`ignite_near`).
    pub prop_ignitions: Vec<(Vec3, f32, crate::projectiles::Attacker)>,
    /// env_physexplosion entities whose Explode input arrived (phys_explosion).
    pub phys_explosions: Vec<usize>,
    /// env_physimpact entities whose Impact input arrived (phys_explosion).
    pub phys_impacts: Vec<usize>,
    /// Set by the host: a dead player no longer takes damage (m_takedamage).
    pub player_dead: bool,
    /// A flying player has no solid hull for launcher impacts.
    pub player_noclip: bool,
    /// `player_weaponstrip` stripped the player this tick (`Some(true)` removes suit and armor).
    pub strip_player: Option<bool>,
    /// `trigger_weapon_strip` stripped the player's weapons this tick (preserving suit/ammo).
    pub strip_weapons: bool,
    weapon_strip_holders: BTreeSet<usize>,
    pub flashlight: crate::flashlight::PlayerFlashlight,
    /// ScreenFade messages for the local player (env_fade).
    pub screen_fades: Vec<crate::player_damage::ScreenFade>,
    hurt: BTreeMap<usize, HurtState>,
    watery_deaths: BTreeMap<usize, brush_triggers::WateryDeath>,
    unsupported: BTreeSet<String>,
    choreography: BTreeMap<usize, Choreography>,
    pub movement_commands: Vec<SceneMoveCommand>,
    movement_ready: BTreeMap<crate::npc::GoalKey, crate::npc::Progress>,
    scene_actors: choreography::scene_lock::SceneActors,
    pub look_targets: crate::attention::LookTargets,
    pub gestures: crate::gestures::GestureLayers,
    /// CAI_BaseActor head control per actor, driven by look interests.
    pub heads: BTreeMap<usize, crate::attention::Head>,
    /// Client CSequenceTransitioner per NPC: base sequences still fading out.
    pub sequence_transitions: BTreeMap<usize, SequenceTransitions>,
    /// Flex controller values per actor (controller name lowercase -> value in its range).
    pub flex_controllers: BTreeMap<usize, BTreeMap<String, f32>>,
    /// Speech visemes added on top of the scene flex controllers.
    pub lipsync: crate::lipsync::LipSync,
    pub monitors: crate::monitors::Cameras,
    /// Active world (`env_fog_controller`) and 3D-skybox (`sky_camera`) fog.
    pub fog: crate::fog::FogState,
    /// env_tonemap_controller auto-exposure limits and rate.
    pub tonemap: crate::tonemap::Control,
    /// color_correction and color_correction_volume entities.
    pub color_correction: crate::color_correction::ColorCorrection,
    /// The point_viewcontrol and env_zoom the local player's view follows.
    pub view_control: crate::view_control::ViewControl,
    /// The passenger seats that a map's scenes drive (`prop_vehicle_choreo_generic`).
    pub passenger: vehicles::Vehicles,
    /// func_tracktrain trains and the moves they and point_teleport give the player.
    pub trains: crate::trains::Trains,
    pub buttons: buttons::Buttons,
    pub pushers: pushers::Pushers,
    pub lightstyles: crate::lightstyles::LightStyles,
    pub dynamic_lights: crate::dynamic_lights::DynamicLights,
    pub beams: crate::env_beam::EnvBeams,
    pub env_sparks: crate::env_spark::EnvSparks,
    pub env_splashes: crate::water_splash::EnvSplashes,
    pub suns: crate::env_sun::Suns,
    pub lightglows: crate::env_lightglow::EnvLightGlows,
    pub dust: crate::dust::Dust,
    pub steam_jets: crate::steam_jets::SteamJets,
    pub env_fires: crate::env_fire::EnvFires,
    /// func_breakable_surf windows (breakable glass).
    pub breakable_surfs: crate::breakable_surf::BreakableSurfs,
    pub env_shooters: crate::env_shooter::EnvShooters,
    pub sprites: crate::env_sprite::EnvSprites,
    pub map_effects: crate::map_effects::MapEffects,
    pub placed_systems: crate::placed_systems::PlacedSystems,
    pub scalable_props: crate::scalable_props::ScalableProps,
    /// The balls of the map's generators and launchers.
    pub combine_balls: crate::combine_balls::CombineBalls,
    pub func_trains: crate::func_train::FuncTrains,
    /// The new game's intro: script_intro and env_credits' logo.
    pub intro: crate::script_intro::Intro,
    /// Developer commentary state and `point_commentary_node` nodes.
    pub commentary: crate::commentary::CommentaryState,
    /// `player_speedmod` time scale and disabled buttons; `point_clientcommand` lines.
    pub player_mods: crate::player_mods::PlayerMods,
    /// point_template children that do not exist until ForceSpawn, with their authored
    /// visible/enabled state.
    templates: BTreeMap<usize, Vec<(usize, bool, bool)>>,
    /// Player feet from the latest tick; FACE targets of `!player` turn toward it.
    player_feet: Vec3,
    /// Duration of the latest tick (NPC movement turning runs after the scene tick).
    pub(crate) tick_dt: f32,
    pose_memo: choreography::pose::PoseMemo,
    /// Inputs for the AI (step 14): (target entity, lowercase input, parameter,
    /// activator). The AI runtime drains them; without it they are dropped.
    pub ai_inputs: Vec<(usize, String, String, usize)>,
    /// npc_template_maker inputs for `npc_makers` (target, lowercase input, parameter).
    pub maker_inputs: Vec<(usize, String, String)>,
    /// Source's `developer 2` I/O log while the host keeps it (`--io-trace`); None records nothing.
    pub io_trace: Option<IoTrace>,
    /// The logic_auto think the map's spawn scheduled: when, and whether it is a new game.
    logic_auto_at: Option<(f64, bool)>,
    /// Template NPCs and npc_template_makers (DESIGN 14s).
    pub makers: crate::npc_makers::NpcMakers,
    /// env_entity_maker inputs for `entity_maker` (maker, optional spawn point).
    entity_maker_inputs: Vec<(usize, Option<usize>)>,
    /// env_entity_makers and their queued template copies.
    pub entity_makers: entity_maker::EntityMakers,
    /// env_headcrabcanister inputs for `headcrab_canisters` (target, lowercase input).
    pub canister_inputs: Vec<(usize, String)>,
    /// env_headcrabcanisters in flight, landed and opening.
    pub canisters: crate::headcrab_canisters::HeadcrabCanisters,
    /// npc_launcher inputs (target, lowercase input, resolved enemy entity).
    pub launcher_inputs: Vec<(usize, String, Option<usize>)>,
    /// Missile spawns queued by `launchers` for the host's projectile spawn.
    pub launcher_shots: Vec<(usize, crate::projectiles::ProjectileSpawn)>,
    /// npc_launchers and their think state.
    pub launchers: crate::launchers::Launchers,
    /// point_spotlights: which are lit and their beams (DESIGN 14t).
    pub spotlights: crate::point_spotlight::Spotlights,
    pub shakes: crate::screen_shake::ScreenShakes,
    /// skill.cfg values (NPC health, hitgroup damage); SDK defaults when absent.
    pub skill: crate::skill::Skill,
    /// Diagnostics: the last bullet/club hit on an NPC.
    pub last_npc_hit: Option<crate::gameplay::NpcHitReport>,
    /// Hits on NPCs this tick for the AI's OnTakeDamage_Alive; the AI runtime drains it.
    pub npc_damage: Vec<NpcDamage>,
    /// NPCs killed by damage this tick (CBaseCombatCharacter::Event_Killed, not removal
    /// by Kill inputs): the host drops their active weapons (DESIGN 14r part B).
    pub npc_deaths: Vec<usize>,
    /// Attacker credited with each NPC's lethal damage. Entity IDs are map-local.
    pub npc_killers: BTreeMap<usize, crate::projectiles::Attacker>,
    /// The killing damage's force (kg in/s) per NPC killed this tick (CTakeDamageInfo
    /// damage force; the ragdoll's nudge) and the point whose nearest solid takes it
    /// (m_nForceBone; None: the root solid, the server's default force bone 0).
    pub npc_death_forces: BTreeMap<usize, (Vec3, Option<Vec3>)>,
    /// m_iMaxHealth of NPCs whose max differs from their class's Spawn health (zombie
    /// torsos: BecomeTorso halves it).
    pub npc_max_health: BTreeMap<usize, f32>,
    /// Zombies a blast split this tick (CNPC_BaseZombie::BecomeTorso); the host replaces
    /// each with its torso and legs.
    pub zombie_splits: Vec<crate::ai::zombie::TorsoSplit>,
    /// Lethal blasts that would release a zombie's crab as a ragdoll (RELEASE_RAGDOLL) and
    /// the DieChopped outcomes among them: counted, not modeled yet.
    pub zombie_crab_releases: u32,
    pub zombie_chops: u32,
    /// This tick's lethal-blast crab releases for the host (at the zombies' deaths).
    pub crab_releases: Vec<crate::ai::zombie::CrabRelease>,
    /// Studio body values changed at runtime (CBaseAnimating::SetBodygroup), by entity;
    /// the host draws the matching preloaded variant. Others keep their spawn body.
    pub bodies: BTreeMap<usize, i32>,
    /// Skins changed at runtime (the Skin input), drawn the same way.
    pub skins: BTreeMap<usize, usize>,
    /// Runtime model swaps queued by simulation (entity -> model path), applied by the
    /// host's draw rebuild (canister landing swaps to the broken model).
    pub model_swaps: BTreeMap<usize, String>,
    /// Render colors changed at runtime (CBaseEntity::SetRenderColor, e.g. a burning
    /// zombie's Scorch), by entity; the host tints the entity's model (and its client
    /// ragdoll, which keeps the entity id) with it. Others keep their keyvalue color.
    pub render_colors: BTreeMap<usize, [u8; 3]>,
    /// The blast damage that killed an NPC this tick (CNPC_PoisonZombie::Event_Killed's
    /// EvacuateNest(bExplosion, flDamage)).
    pub npc_death_blasts: BTreeMap<usize, f32>,
    /// The latest trace attack's position per NPC (CAI_BaseNPC::TraceAttack keeps the
    /// hit hitbox's physics bone in m_nForceBone): later deaths without a trace (blasts)
    /// push that solid.
    pub npc_force_points: BTreeMap<usize, Vec3>,
    /// CBaseCombatCharacter m_LastHitGroup: the hitgroup of each NPC's last trace attack
    /// (the death pose frame).
    pub npc_hit_groups: BTreeMap<usize, i32>,
    /// CAI_BaseNPC::TraceAttack's m_nForceBone: the last hit hitbox's studio bone per NPC;
    /// the ragdoll solid that simulates it takes the death force.
    pub npc_force_bones: BTreeMap<usize, usize>,
    /// Damage forces of projectile hits applied through the entity damage list this tick
    /// (crossbow bolts: CalculateMeleeDamageForce x 0.7), with the hit position, by NPC.
    pub npc_hit_forces: BTreeMap<usize, (Vec3, Vec3)>,
    /// Client ragdoll effects requested this tick (FX_AffectRagdolls for every bullet
    /// and club impact, C_TEExplosion::AffectRagdolls, the BoltImpact effect).
    pub ragdoll_impacts: Vec<crate::ragdolls::Impact>,
    /// Debug option (ours, F4 overlay): the player's hits hurt friendly-immune NPCs.
    pub player_hurts_friendlies: bool,
    /// CBreakableProp m_hLastAttacker: the last player or NPC whose damage a prop took.
    pub prop_attackers: BTreeMap<usize, crate::projectiles::Attacker>,
    /// CBreakableProp::SetPhysicsAttacker: when the player last picked up or dropped a
    /// prop (+USE, gravity gun pickup/drop/launch/punt; m_flLastPhysicsInfluenceTime).
    pub physics_attackers: BTreeMap<usize, f64>,
    /// Ragdolled NPCs' bone matrices (model space), replacing their animation pose.
    pub ragdoll_matrices: BTreeMap<usize, Vec<glam::Mat4>>,
    /// Barnacle ropes, written over the tongue bones in `actor_matrices`.
    pub tongues: BTreeMap<usize, crate::ai::barnacle::TonguePose>,
    /// The vehicles the player can drive, and the one he is in.
    pub vehicles: crate::vehicles::Vehicles,
    /// The parts that machines among the NPCs turn themselves.
    pub parts: MovingParts,
    /// Last scene time consumed by `ai_auto_movement` for `(actor -> (sequence_name, time))`.
    ai_auto_motion_time: BTreeMap<usize, (String, f64)>,
    /// This tick's gravity gun hand on NPCs, and the NPCs it may hold, listed by the AI stage.
    pub npc_physgun: Vec<(usize, crate::weapon_physcannon::NpcPhysgun)>,
    pub physgun_npcs: Vec<crate::weapon_physcannon::PhysgunNpc>,
    /// Advances every ragdoll update (render pose cache key).
    pub ragdoll_frame: u64,
    /// NPCs whose AI has the player as enemy or in enemy memory (CAI_BaseHumanoid
    /// sneak attacks exclude them); refreshed by the host after each AI tick.
    pub npc_knows_player: std::collections::BTreeSet<usize>,
    /// When the sequence the AI started last ends, per actor.
    ai_sequence_end: BTreeMap<usize, f64>,
    /// Player Geiger counter proximity state (`CTriggerHurt` / `CHudGeiger`).
    pub geiger: crate::geiger::Geiger,
    /// Client-side `renderfx` alpha animation state (`ComputeFxBlend`).
    pub render_fx: crate::render_fx::RenderFxTable,
    /// Active VPhysics sliding scrape sound patches (`m_current[4]`).
    pub scrapes: crate::physics_scrapes::ScrapeTracker,
}
/// AllowedToIgnite: the NPC classes CBaseAnimating::Ignite sets on fire when no level
/// designer asked (CNPC_BaseZombie, CNPC_CombineS, CBaseHeadcrab, CNPC_MetroPolice).
pub fn allowed_to_ignite(class: &str) -> bool {
    crate::ai::zombie::is_zombie_class(class)
        || matches!(
            class,
            "npc_combine_s"
                | "npc_metropolice"
                | "npc_headcrab"
                | "npc_headcrab_fast"
                | "npc_headcrab_black"
                | "npc_headcrab_poison"
        )
}
/// CBaseAnimating::Scorch(rate, floor) on `entity`'s runtime render color (`colors`,
/// starting from its rendercolor keyvalue, default white): each channel above `floor`
/// drops by `rate`.
pub fn scorch(
    colors: &mut BTreeMap<usize, [u8; 3]>,
    entity: &modkit_core::Entity,
    id: usize,
    rate: u8,
    floor: u8,
) {
    let color = colors.entry(id).or_insert_with(|| {
        let c = entity
            .get("rendercolor")
            .and_then(modkit_core::parse_vec3)
            .unwrap_or(Vec3::splat(255.));
        [c.x, c.y, c.z].map(|v| v.clamp(0., 255.) as u8)
    });
    for channel in color.iter_mut() {
        if *channel > floor {
            *channel = channel.saturating_sub(rate);
        }
    }
}
impl Scene {
    pub(crate) fn record_npc_death(
        &mut self,
        entity: usize,
        attacker: crate::projectiles::Attacker,
    ) {
        self.npc_deaths.push(entity);
        self.npc_killers.insert(entity, attacker);
    }
    /// CBaseAnimating::Ignite on a live NPC for `lifetime` seconds: once (already burning
    /// does nothing), only AllowedToIgnite classes unless a level designer asked
    /// (`designer`: the Ignite inputs); CNPC_BaseZombie::Ignite caps its health to about
    /// ten seconds of burning (FLAME_DIRECT_DAMAGE_PER_SEC x (ZOMBIE_BURN_TIME +- noise)).
    /// True when it starts burning. The AI notices the new flame on its next tick.
    pub fn ignite_npc(&mut self, world: &World, id: usize, lifetime: f32, designer: bool) -> bool {
        let Some(entity) = world.entities.get(id) else {
            return false;
        };
        let class = entity.class();
        if (!designer && !allowed_to_ignite(class)) || self.states.get(id).is_none_or(|s| s.killed)
        {
            return false;
        }
        let origin = self.states[id].origin;
        let now = self.time;
        let center = origin + Vec3::Z * crate::ai_hull::center_height(class);
        // m_flSize: the average of the x and y extents.
        let size = crate::ai_hull::class_hull(class).map_or(16., |h| {
            let b = h.bounds();
            (b.maxs.x - b.mins.x + b.maxs.y - b.mins.y) * 0.5
        });
        let flammable = crate::fire::Interactions {
            flammable: true,
            ..Default::default()
        };
        if !self
            .fires
            .ignite(id, flammable, lifetime, size, center, now)
        {
            return false;
        }
        if crate::ai::zombie::is_zombie_class(class) {
            let health = self.skill.npc_entity_health(entity).unwrap_or(50.);
            let roll = crate::fire::roll_public(id, now);
            let state = &mut self.states[id];
            if state.value <= 0. {
                state.value = health;
            }
            state.value = state.value.min(5. * (10. + 4. * roll - 2.));
        }
        true
    }
    /// CBreakableProp::Break for PROPINTER_PHYSGUN_BREAK_EXPLODE, after its explosion:
    /// every live NPC whose bounds touch the `radius` sphere around `origin`
    /// (CEntitySphereQuery) and whose damage filter takes the attacker's damage gets
    /// Ignite(30) (not by a designer: AllowedToIgnite classes only; the player and
    /// citizens never burn this way).
    pub fn ignite_near(
        &mut self,
        world: &World,
        origin: Vec3,
        radius: f32,
        attacker: crate::projectiles::Attacker,
    ) -> Vec<usize> {
        let mut ignited = Vec::new();
        if radius <= 0. {
            return ignited;
        }
        for (id, entity) in world.entities.iter().enumerate() {
            let class = entity.class();
            if !class.starts_with("npc_")
                || self.states.get(id).is_none_or(|s| s.killed)
                || self.fires.burning(id)
            {
                continue;
            }
            let at = self.states[id].origin;
            let hull = crate::ai_hull::class_hull(class)
                .unwrap_or(crate::ai_hull::HullType::Human)
                .bounds();
            let nearest = origin.clamp(at + hull.mins, at + hull.maxs);
            if nearest.distance_squared(origin) > radius * radius
                || crate::gameplay::damage_refused(world, self, id, attacker)
                || !self.passes_damage_filter(world, id, attacker, crate::player_damage::DMG_BURN)
            {
                continue;
            }
            if self.ignite_npc(world, id, 30., false) {
                ignited.push(id);
            }
        }
        ignited
    }
    /// CreateEntityByName + DispatchSpawn's state part: append a runtime entity to the
    /// world (the host owns it: DESIGN 14r part A grows the map's World in place) and
    /// its spawn state; returns its id (never reused; removal marks it killed). Map
    /// entity ids never change. Physics, actors, AI and the host register it
    /// separately.
    pub fn spawn_entity(&mut self, world: &mut World, entity: Entity) -> usize {
        self.spawn_entity_with(world, entity)
    }
    fn spawn_entity_with(&mut self, world: &mut World, entity: Entity) -> usize {
        let state = Self::initial_state(world, &entity, &mut self.diagnostics);
        let id = self.states.len();
        debug_assert_eq!(id, world.entities.len());
        self.states.push(state);
        world.entities.push(entity);
        if self
            .chargers
            .spawn_one(world, id, &self.skill, &mut self.states)
        {
            self.fire(id, "OnFull", id);
        }
        self.crates
            .spawn_one(world, id, &mut self.states, self.time);
        self.render_fx.spawn_one(id, &world.entities[id]);
        self.spawn_set_piece(world, id);
        id
    }
    pub fn animation_time(&self, id: usize) -> f32 {
        let Some(state) = self.states.get(id) else {
            return 0.;
        };
        if let Some(time) = state.animation_time_override {
            return time;
        }
        if let Some(movement) = &state.movement_animation {
            return movement.elapsed;
        }
        let event = state.scene_animation.as_ref().and_then(|a| {
            let scene = self.choreography.get(&a.owner)?;
            let elapsed = scene.playback.as_ref()?.elapsed;
            Some((elapsed, scene.data.events[a.event].start))
        });
        if let Some((elapsed, start)) = event {
            return (elapsed - start as f64).max(0.) as f32;
        }
        (self.time - state.animation_started).max(0.) as f32
    }

    /// A map or runtime entity by id.
    pub fn entity<'a>(&self, world: &'a World, id: usize) -> Option<&'a Entity> {
        world.entities.get(id)
    }
    /// A map or runtime entity by a known-valid id (state indices).
    fn ent<'a>(&self, world: &'a World, id: usize) -> &'a Entity {
        &world.entities[id]
    }
    pub fn new(world: &World) -> Self {
        Self::with_campaign(world, true)
    }
    pub fn with_campaign(world: &World, new_game: bool) -> Self {
        let mut scene = Self::empty_map(world);
        scene.spawn_entities(world, new_game);
        scene
    }
    fn empty_map(world: &World) -> Self {
        Self {
            random: 1,
            soundscape: crate::soundscapes::Selector::new(world),
            globals: crate::globals::Globals::spawn(world),
            monitors: crate::monitors::Cameras::new(world),
            fog: crate::fog::FogState::new(world),
            color_correction: crate::color_correction::ColorCorrection::new(world),
            ..Default::default()
        }
    }
    /// Whether a `trigger_weapon_strip` is currently preventing weapon pickup.
    pub fn prevent_weapon_pickup(&self) -> bool {
        !self.weapon_strip_holders.is_empty()
    }
    /// Whether an entity is a point_template child that has not been spawned yet.
    pub fn template_pending(&self, id: usize) -> bool {
        self.templates
            .values()
            .flatten()
            .any(|(child, ..)| *child == id)
    }
    /// ProcessSceneEvents decays every flex controller by 0.95 per NPC think (0.1 s) before scene
    /// tracks are applied on the next choreography tick.
    fn decay_flex_controllers(&mut self, dt: f32) {
        let decay = 0.95f32.powf((dt / 0.1).clamp(0., 2.));
        self.flex_controllers.retain(|_, values| {
            values.retain(|_, v| {
                *v *= decay;
                v.abs() > 1e-4
            });
            !values.is_empty()
        });
    }

    fn tick_environment(&mut self, world: &World, dt: f32) {
        self.think_logic_autos(world);
        self.monitors.tick(&self.states, self.time);
        self.fog.step(self.time);
        self.ambient.tick(self.time, &mut self.sounds);
        self.update_color_correction(world);
        self.look_targets.cleanup(self.time, |id| {
            self.states.get(id).is_some_and(|s| !s.killed)
        });
        let states = &self.states;
        self.gestures
            .advance(dt, |id| states.get(id).is_some_and(|s| !s.killed));
        self.tick_choreography(world, dt);
        self.pick_standing_idles(world);
        self.step_ai_turns(dt);
        self.update_heads(world, dt);
        self.lipsync.cleanup(self.time);
        self.decay_flex_controllers(dt);
        self.render_fx.tick(&self.states);
    }

    pub fn tick(&mut self, world: &World, player_feet: Vec3, dt: f32) {
        self.trains.player_push = Default::default();
        self.begin_tick(dt);
        if let Some(camera) = self.view_control.expired(world, self.time) {
            self.view_control.disable(camera);
            self.fire(camera, "OnEndFollow", usize::MAX);
        }
        self.player_feet = player_feet;
        self.tick_environment(world, dt);
        self.dust.tick(world, &self.states, dt);
        for id in 0..world.entities.len() {
            if self.states[id].killed {
                continue;
            }
            let flags = self.states[id].tick_flags;
            if flags.scripted_sequence() {
                self.finish_post_idle(world, id);
                self.finish_script_move(world, id);
                self.script_motion(world, id);
                self.script_events(world, id);
            }
            if self.states[id]
                .script_finish
                .is_some_and(|t| t <= self.time)
            {
                self.end_sequence(world, id, false);
            }
            if self.states[id]
                .animation_done
                .is_some_and(|t| t <= self.time)
            {
                self.animation_played(world, id);
            }
            if flags.mover() {
                self.advance_mover(world, id, dt);
            }
            self.think_timer(world, id, flags.logic_timer());
            if flags.trigger() && (self.states[id].enabled || !self.states[id].touchers.is_empty())
            {
                self.tick_trigger(world, id);
            }
        }
        self.remember_touch_origins();
        self.geiger.update_range(self.time);
        self.advance_func_trains(world);
        // Parented children follow this tick's parent poses and animated attachments.
        self.follow_parents(world);
        self.think_effects();
        self.tick_chargers(world);
        for _ in 0..2048 {
            let Some(index) = self
                .queue
                .iter()
                .enumerate()
                .filter(|(_, p)| p.due <= self.time)
                .min_by(|(_, a), (_, b)| a.due.total_cmp(&b.due).then(a.sequence.cmp(&b.sequence)))
                .map(|(i, _)| i)
            else {
                return;
            };
            let p = self.queue.remove(index);
            let targets = if let Some(id) = p
                .target
                .strip_prefix('#')
                .and_then(|s| s.parse::<usize>().ok())
            {
                vec![id]
            } else {
                self.targets(world, &p)
            };
            self.deliver_all(world, targets, &p, player_feet);
        }
        self.diagnostics.budget_exhaustions += 1;
    }
}
/// Source SDK `game/server/baseentity.cpp` NamesMatch: ASCII case-insensitive, and only a `*`
/// ends the comparison (whatever follows it is ignored), so `a*` matches every name starting
/// with `a` and `*` every name.
pub(crate) fn glob(pattern: &str, value: &str) -> bool {
    match pattern.split_once('*') {
        Some((prefix, _)) => value
            .as_bytes()
            .get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix.as_bytes())),
        None => pattern.eq_ignore_ascii_case(value),
    }
}
/// Seconds after its start when CBaseAnimating::StudioFrameAdvanceInternal marks a
/// sequence finished (m_bSequenceFinished, read by IsActivityFinished): at its end, or
/// for a non-looping sequence once the cycle passes GetLastVisibleCycle (one minus
/// fadeouttime times the cycle rate), i.e. fadeouttime (0.2 s on the HL2 shoot/reload
/// sequences) before the end; a sequence shorter than its fade-out finishes at the first frame advance. Native
/// NPCs therefore restart 0.1-0.28 s shoot sequences every think (0.1 s), not once
/// they play through.
pub fn sequence_finish(clip: &modkit_core::animation::Clip) -> f64 {
    let duration = clip.duration().max(0.015);
    if clip.looping {
        f64::from(duration)
    } else {
        f64::from((duration - clip.layer.fade_out).max(0.001))
    }
}

#[cfg(test)]
mod name_match_tests;
#[cfg(test)]
mod tests;
