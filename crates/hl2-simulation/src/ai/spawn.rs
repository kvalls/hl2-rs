//! Developer NPC spawning: the F4 overlay's data model (class and weapon choice, spawn
//! at the crosshair) and the Source console commands npc_create / npc_create_aimed /
//! npc_create_equipment (ai_concommands.cpp CC_NPC_Create, CC_NPC_Create_Aimed). The
//! class/weapon lists are developer choices, not SDK data. Placement follows the SDK.
//! Hidden template entities per class are appended at map load (`append_pool`), so
//! every load-time system (models, animation, physics, AI) loads and builds that
//! class like a map NPC; each spawn then creates a new entity copied from a template
//! (DESIGN 14r part A: `instantiate`), so any number can be created, like
//! CreateEntityByName after the class is precached.
use glam::Vec3;
use serde::Serialize;

/// Classes offered by the overlay (developer choice, not SDK data). The weapon column
/// comes from the SDK rules instead (bits_CAP_USE_WEAPONS + Weapon_CanUse on the
/// loaded model; `Overlay::set_usable`).
pub const SPAWN_CLASSES: &[&str] = &[
    "npc_metropolice",
    "npc_combine_s",
    "npc_combine_s_shotgunner",
    "npc_combine_s_elite",
    "npc_combine_s_prisonguard",
    "npc_citizen",
    "npc_citizen_rebel",
    "npc_citizen_refugee",
    "npc_citizen_medic",
    "npc_barney",
    "npc_alyx",
    "npc_vortigaunt",
    "npc_dog",
    "npc_kleiner",
    "npc_eli",
    "npc_mossman",
    "npc_breen",
    "npc_gman",
    "npc_monk",
    "npc_zombie",
    "npc_zombie_torso",
    "npc_fastzombie",
    "npc_poisonzombie",
    "npc_headcrab",
    "npc_headcrab_fast",
    "npc_headcrab_black",
    "npc_headcrab_poison",
    "npc_barnacle",
    "npc_antlion",
    "npc_antlionguard",
    "npc_ichthyosaur",
    "npc_crow",
    "npc_pigeon",
    "npc_seagull",
    "npc_stalker",
    "npc_manhack",
    "npc_cscanner",
    "npc_clawscanner",
    "npc_rollermine",
    "npc_turret_floor",
    "npc_turret_ceiling",
    "npc_combine_camera",
    "npc_sniper",
    "npc_strider",
    "npc_combinegunship",
    "npc_helicopter",
    "npc_combinedropship",
];
/// The overlay's Props tab when no installation listing was set (`Overlay::set_props`;
/// unit tests): common HL2 props, every one with a .phy, spawned like
/// `prop_physics_create <model>` (the argument is relative to models/).
pub const SPAWN_PROPS: &[&str] = &[
    "props_c17/oildrum001.mdl",
    "props_c17/oildrum001_explosive.mdl",
    "props_junk/wood_crate001a.mdl",
    "props_junk/wood_crate002a.mdl",
    "props_junk/cardboard_box001a.mdl",
    "props_junk/watermelon01.mdl",
    "props_junk/popcan01a.mdl",
    "props_junk/gascan001a.mdl",
    "props_junk/propane_tank001a.mdl",
    "props_junk/trafficcone001a.mdl",
    "props_junk/metal_paintcan001a.mdl",
    "props_junk/garbage_metalcan001a.mdl",
    "props_junk/cinderblock01a.mdl",
    "props_junk/sawblade001a.mdl",
    "props_junk/harpoon002a.mdl",
    "props_c17/furniturechair001a.mdl",
    "props_c17/furnituretable001a.mdl",
    "props_c17/furniturestove001a.mdl",
    "props_c17/furniturebathtub001a.mdl",
    "props_interiors/furniture_couch01a.mdl",
    "props_wasteland/cafeteria_bench001a.mdl",
    "props_borealis/bluebarrel001.mdl",
    "props_c17/canister01a.mdl",
    "props_c17/metalpot001a.mdl",
    "props_c17/doll01.mdl",
    "props_lab/monitor01a.mdl",
    "props_debris/metal_panel01a.mdl",
    "props_vehicles/car002a_physics.mdl",
];
/// Plain names for the common props (shown and searchable in the Props tab).
pub const SPAWN_PROP_NAMES: &[(&str, &str)] = &[
    ("props_c17/oildrum001.mdl", "oil drum"),
    ("props_c17/oildrum001_explosive.mdl", "explosive barrel"),
    ("props_junk/wood_crate001a.mdl", "wooden crate"),
    ("props_junk/wood_crate002a.mdl", "wooden crate, long"),
    ("props_junk/cardboard_box001a.mdl", "cardboard box"),
    ("props_junk/watermelon01.mdl", "watermelon"),
    ("props_junk/popcan01a.mdl", "soda can"),
    ("props_junk/gascan001a.mdl", "gas can"),
    ("props_junk/propane_tank001a.mdl", "propane tank"),
    ("props_junk/trafficcone001a.mdl", "traffic cone"),
    ("props_junk/metal_paintcan001a.mdl", "paint can"),
    ("props_junk/garbage_metalcan001a.mdl", "metal can"),
    ("props_junk/cinderblock01a.mdl", "cinder block"),
    ("props_junk/sawblade001a.mdl", "sawblade"),
    ("props_junk/harpoon002a.mdl", "harpoon"),
    ("props_c17/furniturechair001a.mdl", "chair"),
    ("props_c17/furnituretable001a.mdl", "table"),
    ("props_c17/furniturestove001a.mdl", "stove"),
    ("props_c17/furniturebathtub001a.mdl", "bathtub"),
    ("props_interiors/furniture_couch01a.mdl", "couch"),
    ("props_wasteland/cafeteria_bench001a.mdl", "cafeteria bench"),
    ("props_borealis/bluebarrel001.mdl", "blue barrel"),
    ("props_c17/canister01a.mdl", "gas canister"),
    ("props_c17/metalpot001a.mdl", "metal pot"),
    ("props_c17/doll01.mdl", "doll"),
    ("props_lab/monitor01a.mdl", "monitor"),
    ("props_debris/metal_panel01a.mdl", "metal panel"),
    ("props_vehicles/car002a_physics.mdl", "car"),
];
/// NPC tab entries.
pub fn entry_count() -> usize {
    SPAWN_CLASSES.len()
}
/// An overlay entry's entity class and extra keyvalues: citizen variants are npc_citizen
/// with a `citizentype` (CT_REFUGEE 2, CT_REBEL 3) and the medic spawnflag; every pooled
/// citizen has SF_CITIZEN_RANDOM_HEAD, so CNPC_Citizen::SelectModel gives each slot its
/// own least-used head (`citizens::select_models`). Plain npc_citizen takes the map's
/// citizen type like native npc_create.
pub fn spawn_class(label: &str) -> (&str, Vec<(&'static str, String)>) {
    use crate::citizens::{SF_CITIZEN_MEDIC, SF_CITIZEN_RANDOM_HEAD};
    let head = SF_CITIZEN_RANDOM_HEAD.to_string();
    match label {
        "npc_citizen" => ("npc_citizen", vec![("spawnflags", head)]),
        "npc_citizen_rebel" => (
            "npc_citizen",
            vec![("citizentype", "3".into()), ("spawnflags", head)],
        ),
        "npc_citizen_refugee" => (
            "npc_citizen",
            vec![("citizentype", "2".into()), ("spawnflags", head)],
        ),
        "npc_citizen_medic" => (
            "npc_citizen",
            vec![
                ("citizentype", "3".into()),
                (
                    "spawnflags",
                    (SF_CITIZEN_RANDOM_HEAD | SF_CITIZEN_MEDIC).to_string(),
                ),
            ],
        ),
        // CNPC_Combine::CalcWeaponProficiency gives a shotgun holder COMBINE_SKIN_SHOTGUNNER
        // (1); the pool entity is built with it (the F4 shotgun choice on the plain
        // soldier keeps skin 0: skins are chosen at map load).
        "npc_combine_s_shotgunner" => ("npc_combine_s", vec![("skin", "1".into())]),
        // CNPC_CombineS::Precache: m_fIsElite for this model (sk_combine_guard_health,
        // AR2 combine balls).
        "npc_combine_s_elite" => (
            "npc_combine_s",
            vec![("model", "models/combine_super_soldier.mdl".into())],
        ),
        "npc_combine_s_prisonguard" => (
            "npc_combine_s",
            vec![("model", "models/combine_soldier_prisonguard.mdl".into())],
        ),
        class => (class, Vec::new()),
    }
}
/// The weapon the overlay preselects for an entry (developer choice; native npc_create
/// gives none unless npc_create_equipment is set). Used only when the class can use it.
pub fn default_weapon(label: &str) -> &'static str {
    match label {
        "npc_citizen_rebel" | "npc_citizen_medic" => "weapon_smg1",
        "npc_metropolice" => "weapon_stunstick",
        "npc_combine_s" | "npc_combine_s_prisonguard" => "weapon_smg1",
        "npc_combine_s_shotgunner" => "weapon_shotgun",
        "npc_combine_s_elite" => "weapon_ar2",
        "npc_barney" => "weapon_pistol",
        "npc_alyx" => "weapon_alyxgun",
        "npc_monk" => "weapon_annabelle",
        _ => "",
    }
}
/// Hidden pooled entities per overlay class (appended at map load).
pub const POOL_PER_CLASS: usize = 3;
/// Keyvalue marking a pooled spawn entity (not a Source key).
pub const POOL_KEY: &str = "hl2rs_spawn_pool";
/// Where pooled entities wait (far below any HL2 map).
pub const POOL_ORIGIN: Vec3 = Vec3::new(0., 0., -15000.);
pub use source_assets::npc_models::default_model;
/// Pooled slots per class: one for the very large models (load time), else
/// POOL_PER_CLASS.
pub fn pool_count(class: &str) -> usize {
    match class {
        "npc_strider"
        | "npc_combinegunship"
        | "npc_helicopter"
        | "npc_combinedropship"
        | "npc_antlionguard"
        | "npc_ichthyosaur" => 1,
        _ => POOL_PER_CLASS,
    }
}
/// Pooled slots per overlay entry: plain npc_citizen keeps one template per random head
/// (each spawn picks the least-used head like CNPC_Citizen::SelectModel), the rest
/// `pool_count` of their class.
pub fn pool_slots(label: &str) -> usize {
    if label == "npc_citizen" {
        crate::citizens::RANDOM_HEADS.len()
    } else {
        pool_count(spawn_class(label).0)
    }
}
/// Build one hidden pool template entity for `label` and `slot`, or `None` when the
/// class has no known default model.
pub fn template_entity(label: &str, slot: usize) -> Option<modkit_core::Entity> {
    let (class, keyvalues) = spawn_class(label);
    let model = default_model(class)?;
    let mut properties: Vec<(String, String)> = vec![
        ("classname".into(), class.into()),
        (
            "origin".into(),
            format!("{} {} {}", POOL_ORIGIN.x, POOL_ORIGIN.y, POOL_ORIGIN.z),
        ),
        (POOL_KEY.into(), label.into()),
    ];
    // Plain npc_citizen keeps one template per random head: each spawn picks the
    // least-used head like CNPC_Citizen::SelectModel (citizens::least_used_template);
    // the variants keep POOL_PER_CLASS heads chosen at load.
    if label == "npc_citizen" {
        let heads = &crate::citizens::RANDOM_HEADS;
        properties.push(("model".into(), heads[slot % heads.len()].into()));
        return Some(modkit_core::Entity { properties });
    }
    // Citizens get their head from SelectModel (citizens::select_models).
    if class != "npc_citizen" && !keyvalues.iter().any(|(k, _)| *k == "model") {
        properties.push(("model".into(), model.into()));
    }
    properties.extend(keyvalues.iter().map(|(k, v)| ((*k).into(), v.clone())));
    if class == "npc_metropolice" {
        properties.push(("additionalequipment".into(), "weapon_stunstick".into()));
    }
    Some(modkit_core::Entity { properties })
}
/// Whether `label` can be precached on demand when no pool template is loaded yet.
pub fn can_late_precache(label: &str) -> bool {
    template_entity(label, 0).is_some()
}
/// Append the hidden spawn pool to a freshly loaded map's entities (before models
/// load). Existing entity ids are unchanged; the pool goes at the end.
pub fn append_pool(world: &mut modkit_core::World) {
    for label in SPAWN_CLASSES {
        for slot in 0..pool_slots(label) {
            if let Some(entity) = template_entity(label, slot) {
                world.entities.push(entity);
            }
        }
    }
}
/// Models that CreateRagGib turns into client ragdolls at runtime (CZombie::Precache
/// precaches the halves and the crab): one hidden "raggib" template each, label
/// `raggib <model>`, all bodygroups 0 (the torso and the whole zombie without their crab:
/// a headless zombie's corpse and DieChopped's torso).
pub const GIB_MODELS: &[&str] = &[
    "models/zombie/classic_legs.mdl",
    "models/zombie/classic_torso.mdl",
    "models/zombie/classic.mdl",
    "models/headcrabclassic.mdl",
    // CNPC_PoisonZombie::GetHeadcrabModel (its head crab's RELEASE_RAGDOLL).
    "models/headcrabblack.mdl",
    // CFastZombie::GetHeadcrabModel.
    "models/headcrab.mdl",
];
pub fn gib_label(model: &str) -> String {
    format!("raggib {model}")
}
/// Build one hidden `raggib` pool template entity for `model`.
pub fn gib_template_entity(model: &str) -> modkit_core::Entity {
    modkit_core::Entity {
        properties: vec![
            ("classname".into(), "raggib".into()),
            (
                "origin".into(),
                format!("{} {} {}", POOL_ORIGIN.x, POOL_ORIGIN.y, POOL_ORIGIN.z),
            ),
            ("model".into(), model.into()),
            (POOL_KEY.into(), gib_label(model)),
        ],
    }
}
/// Append the hidden raggib templates (after `append_pool`, before models load).
pub fn append_gib_pool(world: &mut modkit_core::World) {
    for model in GIB_MODELS {
        world.entities.push(gib_template_entity(model));
    }
}
/// Runtime NPC and raggib pool dependencies required by map or extra NPC classes.
pub fn required_pool_dependencies<'a>(
    classes: impl IntoIterator<Item = &'a str>,
) -> (Vec<&'static str>, Vec<&'static str>) {
    let mut npcs = std::collections::BTreeSet::new();
    let mut gibs = std::collections::BTreeSet::new();
    for class in classes {
        match spawn_class(class).0.to_ascii_lowercase().as_str() {
            "npc_zombie" => {
                npcs.extend(["npc_zombie_torso", "npc_headcrab"]);
                gibs.extend([
                    "models/zombie/classic_legs.mdl",
                    "models/zombie/classic_torso.mdl",
                    "models/zombie/classic.mdl",
                    "models/headcrabclassic.mdl",
                ]);
            }
            "npc_zombie_torso" => {
                npcs.insert("npc_headcrab");
                gibs.extend([
                    "models/zombie/classic_torso.mdl",
                    "models/headcrabclassic.mdl",
                ]);
            }
            "npc_fastzombie" | "npc_fastzombie_torso" => {
                npcs.insert("npc_headcrab_fast");
                gibs.insert("models/headcrab.mdl");
            }
            "npc_poisonzombie" => {
                npcs.insert("npc_headcrab_poison");
                gibs.insert("models/headcrabblack.mdl");
            }
            _ => {}
        }
    }
    (npcs.into_iter().collect(), gibs.into_iter().collect())
}
/// The class of the NPCs that an entity of the map makes: an npc_maker's, the manhacks on a cop's
/// belt and the crabs in a canister. The map itself may hold none of them.
fn makes(e: &modkit_core::Entity) -> Option<String> {
    match e.class() {
        "npc_maker" => Some(e.get("NPCType")?.trim().to_lowercase()),
        "npc_metropolice" => {
            let manhacks: i32 = e.get("manhacks")?.trim().parse().ok()?;
            (manhacks > 0).then(|| "npc_manhack".into())
        }
        "env_headcrabcanister" => Some(crate::headcrab_canisters::crab_class(e).into()),
        _ => None,
    }
}
/// Append hidden pool templates for `extra_labels`, for what the entities in `world` make, and
/// for the NPCs and raggibs that both turn into, without duplicating labels.
pub fn append_required_pool(
    world: &mut modkit_core::World,
    extra_labels: &std::collections::BTreeSet<String>,
) {
    let made: Vec<String> = world.entities.iter().filter_map(makes).collect();
    let made = || made.iter().map(String::as_str);
    let (dep_labels, dep_gibs) = {
        let entity_classes = world.entities.iter().map(|e| e.class());
        let extra_classes = extra_labels
            .iter()
            .flat_map(|label| [label.as_str(), spawn_class(label).0]);
        required_pool_dependencies(entity_classes.chain(extra_classes).chain(made()))
    };
    for label in extra_labels {
        if templates(world, label).is_empty() {
            for slot in 0..pool_slots(label) {
                if let Some(entity) = template_entity(label, slot) {
                    world.entities.push(entity);
                }
            }
        }
    }
    for dep in dep_labels.into_iter().chain(made()) {
        if !extra_labels.contains(dep) && templates(world, dep).is_empty() {
            if let Some(entity) = template_entity(dep, 0) {
                world.entities.push(entity);
            }
        }
    }
    let shooters = crate::env_shooter::ragdoll_models(world);
    let gibs = dep_gibs.into_iter().map(str::to_owned).chain(shooters);
    append_gib_templates(world, gibs.map(|model| (model, 0)));
}
/// Append a hidden raggib template for each of `gibs` (model, skin) that has none, labelled
/// by its render key.
pub fn append_gib_templates(
    world: &mut modkit_core::World,
    gibs: impl IntoIterator<Item = (String, i32)>,
) {
    for (model, skin) in gibs {
        let label = gib_label(&crate::gibs::render_key(&model, skin));
        if !templates(world, &label).is_empty() {
            continue;
        }
        let mut template = gib_template_entity(&model);
        if skin != 0 {
            template.properties.retain(|(key, _)| key != POOL_KEY);
            template.properties.push(("skin".into(), skin.to_string()));
            template.properties.push((POOL_KEY.into(), label));
        }
        world.entities.push(template);
    }
}
/// Source's edict limit (MAX_EDICT_BITS 11, a compile-time constant tied to the
/// network entity handles): native npc_create past it fails in ED_Alloc ("no free
/// edicts"). Runtime spawns stop at this many live entities; the host's
/// `--max-edicts N` changes it (0: no limit), which native cannot.
pub static MAX_EDICTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(2048);
/// The hidden template entities of an overlay entry (a class or citizen variant), in
/// load order: spawns cycle through them (citizen templates carry different heads).
pub fn templates(world: &modkit_core::World, label: &str) -> Vec<usize> {
    world
        .entities
        .iter()
        .enumerate()
        .filter_map(|(id, e)| (e.get(POOL_KEY) == Some(label)).then_some(id))
        .collect()
}
/// A new entity copied from a template (DESIGN 14r part A): its keyvalues without the
/// pool marker, at `origin` facing `yaw` (DispatchSpawn + Teleport of CC_NPC_Create),
/// and its model instance (same model/skin/scale) for the new id. The caller appends
/// both (`Scene::spawn_entity`, then `world.model_instances`).
pub fn instantiate(
    world: &modkit_core::World,
    template: usize,
    id: usize,
    origin: Vec3,
    yaw: f32,
) -> (modkit_core::Entity, Option<modkit_core::ModelInstance>) {
    instantiate_angles(world, template, id, origin, Vec3::new(0., yaw, 0.))
}

/// [`instantiate`] with full pitch/yaw/roll angles (an `env_entity_maker` copy carries the
/// template child's composed angles, not just a yaw).
pub fn instantiate_angles(
    world: &modkit_core::World,
    template: usize,
    id: usize,
    origin: Vec3,
    angles: Vec3,
) -> (modkit_core::Entity, Option<modkit_core::ModelInstance>) {
    let mut entity = world.entities[template].clone();
    entity.properties.retain(|(k, _)| k != POOL_KEY);
    set_pose(&mut entity, origin, angles);
    let instance = world
        .model_instances
        .iter()
        .find(|i| i.entity == Some(template))
        .map(|i| modkit_core::ModelInstance {
            origin,
            angles,
            entity: Some(id),
            background: false,
            ..i.clone()
        });
    (entity, instance)
}
pub(crate) fn set_pose(entity: &mut modkit_core::Entity, origin: Vec3, angles: Vec3) {
    for (key, value) in [
        ("origin", format!("{} {} {}", origin.x, origin.y, origin.z)),
        ("angles", format!("{} {} {}", angles.x, angles.y, angles.z)),
    ] {
        entity
            .properties
            .retain(|(k, _)| !k.eq_ignore_ascii_case(key));
        entity.properties.push((key.into(), value));
    }
}
/// The first unused pooled entity of an overlay entry (a class or citizen variant).
pub fn free_slot(
    world: &modkit_core::World,
    label: &str,
    used: &std::collections::BTreeSet<usize>,
) -> Option<usize> {
    world
        .entities
        .iter()
        .enumerate()
        .find_map(|(id, e)| (e.get(POOL_KEY) == Some(label) && !used.contains(&id)).then_some(id))
}
/// Flying classes (bits_CAP_MOVE_FLY) are placed 36 units back along the aim.
pub fn flies(class: &str) -> bool {
    matches!(
        class,
        "npc_manhack"
            | "npc_cscanner"
            | "npc_clawscanner"
            | "npc_combinegunship"
            | "npc_helicopter"
            | "npc_combinedropship"
    )
}
/// MAX_TRACE_LENGTH.
pub const MAX_TRACE_LENGTH: f32 = 56755.84;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SpawnRequest {
    pub classname: String,
    pub name: Option<String>,
    pub equipment: String,
    /// npc_create_aimed: face the player's aim yaw (pitch and roll 0).
    pub aimed: bool,
    /// The F4 overlay's per-spawn side (npc_create: the class default).
    pub allegiance: Allegiance,
    /// The overlay entry (citizen variants); empty: `classname`.
    pub variant: String,
    /// The F4 NumGrenades keyvalue for classes that read it (CNPC_Combine); None: the
    /// entity's own value (npc_create: none, so 0 like native).
    pub grenades: Option<i32>,
    /// Created by ent_create: CC_Ent_Create's placement (no hull test, no flying offset).
    pub ent_create: bool,
    /// The yaw of an ent_create `angles` keyvalue (degrees).
    pub yaw: Option<f32>,
    /// ent_create's `squadname` keyvalue (CAI_BaseNPC m_SquadName).
    pub squad: Option<String>,
}
impl SpawnRequest {
    /// Keyvalues the new entity gets before it spawns (targetname, squadname).
    pub fn keyvalues(&self) -> Vec<(&'static str, String)> {
        let mut keyvalues = Vec::new();
        if let Some(name) = &self.name {
            keyvalues.push(("targetname", name.clone()));
        }
        if let Some(squad) = &self.squad {
            keyvalues.push(("squadname", squad.clone()));
        }
        keyvalues
    }
    /// The pool entry this request draws from.
    pub fn pool_label(&self) -> &str {
        if self.variant.is_empty() {
            &self.classname
        } else {
            &self.variant
        }
    }
}
/// The F4 overlay's per-spawn side toward the player, like an ai_relationship entity
/// aimed at the spawned NPC (Foe: D_HT, Friend: D_LI; Default: the class relationship
/// table). The opposite side (friends hating foes) needs NPC-vs-NPC enemies, which the
/// AI does not choose yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Allegiance {
    #[default]
    Default,
    Foe,
    Friend,
}
impl Allegiance {
    pub fn disposition(self) -> Option<super::relationships::Disposition> {
        use super::relationships::Disposition;
        match self {
            Self::Default => None,
            Self::Foe => Some(Disposition::HT),
            Self::Friend => Some(Disposition::LI),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "class default",
            Self::Foe => "foe (hates the player)",
            Self::Friend => "friend (likes the player)",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Self::Default => Self::Foe,
            Self::Foe => Self::Friend,
            Self::Friend => Self::Default,
        }
    }
}

/// Console state: the npc_create_equipment cvar.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Console {
    pub equipment: String,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Command {
    Spawn(SpawnRequest),
    SetEquipment(String),
    /// prop_physics_create (or ent_create of a physics prop) with this model argument,
    /// relative to models/.
    SpawnProp(String),
    SpawnPickup(String, Vec<(String, String)>),
    /// An entity with no model or body: its class and keys.
    SpawnPoint {
        classname: String,
        keys: Vec<(String, String)>,
    },
}
/// The ent_create classes that are CPhysicsProp (they need a `model` keyvalue).
const PHYSICS_PROP_CLASSES: &[&str] = &[
    "prop_physics",
    "prop_physics_override",
    "prop_physics_multiplayer",
    "physics_prop",
];
impl Console {
    /// Parse one console line: `npc_create <class> [name]`, `npc_create_aimed <class>
    /// [name]`, `npc_create_equipment <weapon>`, `prop_physics_create <model>` (SDK
    /// CC_Prop_Physics_Create: exactly one argument, else nothing happens) and
    /// `ent_create <class> [key value ...]` (CC_Ent_Create; here only NPC classes, with
    /// targetname / squadname / additionalequipment / NumGrenades / angles, and physics
    /// props with a model).
    /// Ok(None) for other commands.
    pub fn parse(&mut self, line: &str) -> Result<Option<Command>, String> {
        let args = tokens(line);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let Some(command) = args.first() else {
            return Ok(None);
        };
        match command.to_ascii_lowercase().as_str() {
            "npc_create_equipment" => {
                let value = args
                    .get(1)
                    .copied()
                    .unwrap_or("")
                    .trim_matches('"')
                    .to_owned();
                self.equipment = value.clone();
                Ok(Some(Command::SetEquipment(value)))
            }
            c @ ("npc_create" | "npc_create_aimed") => {
                let class = args
                    .get(1)
                    .ok_or_else(|| format!("{c}: missing npc class"))?;
                // CreateEntityByName succeeds only for CAI_BaseNPC classes; the spawn panel's variants
                // (npc_citizen_rebel ...) are not entity classes.
                if !class.starts_with("npc_") || spawn_class(class).0 != *class {
                    return Err(format!("{c}: {class} is not an NPC class"));
                }
                Ok(Some(Command::Spawn(SpawnRequest {
                    classname: (*class).to_owned(),
                    // CC_NPC_Create names the NPC when given exactly two arguments.
                    name: (args.len() == 3).then(|| args[2].to_owned()),
                    equipment: self.equipment.clone(),
                    aimed: c == "npc_create_aimed",
                    allegiance: Allegiance::Default,
                    variant: String::new(),
                    grenades: None,
                    ..Default::default()
                })))
            }
            "prop_physics_create" => {
                Ok((args.len() == 2)
                    .then(|| Command::SpawnProp(args[1].trim_matches('"').to_owned())))
            }
            "ent_create" => entity_create(&args[1..]),
            _ => Ok(None),
        }
    }
}

fn entity_create(args: &[&str]) -> Result<Option<Command>, String> {
    let Some(class) = args
        .first()
        .map(|c| c.trim_matches('"').to_ascii_lowercase())
    else {
        return Ok(None);
    };
    let pairs: Vec<(String, &str)> = args[1..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|kv| {
            (
                kv[0].trim_matches('"').to_ascii_lowercase(),
                kv[1].trim_matches('"'),
            )
        })
        .collect();
    let value = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| *v);
    if PHYSICS_PROP_CLASSES.contains(&class.as_str()) {
        // CBaseProp::Spawn removes a prop without a model.
        let model = value("model")
            .ok_or_else(|| format!("ent_create: {class} missing modelname, removed"))?;
        return Ok(Some(Command::SpawnProp(model.to_owned())));
    }
    if source_assets::models::physical_pickup(&class) {
        let properties = pairs
            .into_iter()
            .filter(|(key, _)| matches!(key.as_str(), "angles" | "targetname" | "spawnflags"))
            .map(|(key, value)| (key, value.to_owned()))
            .collect();
        return Ok(Some(Command::SpawnPickup(class, properties)));
    }
    if matches!(
        class.as_str(),
        "player_weaponstrip" | "ai_goal_follow" | "ai_goal_lead"
    ) {
        let keys = pairs
            .into_iter()
            .map(|(key, value)| (key, value.to_owned()));
        return Ok(Some(Command::SpawnPoint {
            classname: class,
            keys: keys.collect(),
        }));
    }
    if class.starts_with("npc_") && spawn_class(&class).0 == class {
        // ent_create does not read npc_create_equipment; the weapon comes from
        // the additionalequipment keyvalue (CAI_BaseNPC::KeyValue).
        return Ok(Some(Command::Spawn(SpawnRequest {
            classname: class.clone(),
            name: value("targetname").map(str::to_owned),
            equipment: value("additionalequipment").unwrap_or("").to_owned(),
            aimed: false,
            allegiance: Allegiance::Default,
            variant: String::new(),
            grenades: value("numgrenades")
                .filter(|_| reads_num_grenades(&class))
                .and_then(|n| n.parse().ok()),
            ent_create: true,
            squad: value("squadname").map(str::to_owned),
            // "pitch yaw roll" (CBaseEntity::KeyValue angles).
            yaw: value("angles").and_then(|a| a.split_whitespace().nth(1)?.parse().ok()),
        })));
    }
    Err(format!(
        "ent_create: runtime creation of {class} is not implemented (NPCs, loose pickups, physics props and follow goals only)"
    ))
}

/// Console arguments like CCommand::Tokenize: whitespace separates them, a double-quoted
/// argument keeps its spaces (without the quotes).
pub fn tokens(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '"' {
            chars.next();
            args.push(chars.by_ref().take_while(|c| *c != '"').collect());
        } else {
            let mut arg = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() || c == '"' {
                    break;
                }
                arg.push(c);
                chars.next();
            }
            args.push(arg);
        }
    }
    args
}
/// Where the spawned NPC goes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Placement {
    pub origin: Vec3,
    /// Yaw in degrees (npc_create keeps the spawn angles, 0).
    pub yaw: f32,
}
/// World queries placement needs (MASK_NPCSOLID).
pub trait PlacementWorld {
    /// AI_TraceLine: the end point, or None when nothing is hit.
    fn trace_line(&self, start: Vec3, end: Vec3) -> Option<Vec3>;
    /// UTIL_DropToFloor: the floor position below, if any.
    fn drop_to_floor(&self, class: &str, origin: Vec3) -> Option<Vec3>;
    /// The 1-unit upward hull check: true when the NPC's hull fits.
    fn hull_fits(&self, class: &str, origin: Vec3) -> bool;
}
/// CC_NPC_Create / CC_NPC_Create_Aimed placement. Err for "Bad Position" (the SDK
/// removes the NPC). A miss leaves the NPC at its spawn origin (world origin here).
/// CC_Ent_Create: the aim end raised 12 units and dropped to the floor, for every class,
/// with no hull test; the yaw comes from its `angles` keyvalue.
pub fn place(
    request: &SpawnRequest,
    eye: Vec3,
    forward: Vec3,
    world: &dyn PlacementWorld,
) -> Result<Placement, String> {
    let forward = forward.normalize_or_zero();
    let yaw = request.yaw.unwrap_or(if request.aimed {
        forward.y.atan2(forward.x).to_degrees()
    } else {
        0.
    });
    let Some(end) = world.trace_line(eye, eye + forward * MAX_TRACE_LENGTH) else {
        return Ok(Placement {
            origin: Vec3::ZERO,
            yaw,
        });
    };
    let origin = if flies(&request.classname) && !request.ent_create {
        end - forward * 36.
    } else {
        let raised = end + Vec3::Z * 12.;
        world
            .drop_to_floor(&request.classname, raised)
            .unwrap_or(raised)
    };
    if !request.ent_create && !world.hull_fits(&request.classname, origin) {
        // The SDK message, then our diagnostics (aim end and the tested origin).
        return Err(format!(
            "Can't create {}.  Bad Position! (aim end {:.1} {:.1} {:.1}, origin {:.1} {:.1} {:.1})",
            request.classname, end.x, end.y, end.z, origin.x, origin.y, origin.z
        ));
    }
    Ok(Placement { origin, yaw })
}

pub fn reads_num_grenades(class: &str) -> bool {
    class.eq_ignore_ascii_case("npc_combine_s")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_pool_has_slots_for_every_overlay_class() {
        let mut world = modkit_core::World::default();
        append_pool(&mut world);
        assert_eq!(
            world.entities.len(),
            SPAWN_CLASSES.iter().map(|c| pool_slots(c)).sum::<usize>()
        );
        // Plain citizens: one template per random head, each with its fixed head.
        let heads: Vec<&str> = templates(&world, "npc_citizen")
            .into_iter()
            .map(|id| world.entities[id].get("model").unwrap())
            .collect();
        assert_eq!(heads, crate::citizens::RANDOM_HEADS);
        assert!(SPAWN_CLASSES
            .iter()
            .all(|c| default_model(spawn_class(c).0).is_some()));
        // Citizen variants: rebel slots carry CT_REBEL and a random head, no model.
        let rebel = free_slot(&world, "npc_citizen_rebel", &Default::default()).unwrap();
        assert_eq!(world.entities[rebel].class(), "npc_citizen");
        assert_eq!(world.entities[rebel].get("citizentype"), Some("3"));
        assert_eq!(world.entities[rebel].get("model"), None);
        let mut used = std::collections::BTreeSet::new();
        for _ in 0..POOL_PER_CLASS {
            used.insert(free_slot(&world, "npc_combine_s", &used).unwrap());
        }
        assert!(free_slot(&world, "npc_combine_s", &used).is_none());
        let cop = free_slot(&world, "npc_metropolice", &used).unwrap();
        assert_eq!(world.entities[cop].get("model"), Some("models/police.mdl"));
    }
    struct Floor;
    impl PlacementWorld for Floor {
        fn trace_line(&self, start: Vec3, end: Vec3) -> Option<Vec3> {
            // Ground plane z = 0, a wall at x = 1000.
            let d = end - start;
            let t_floor = if d.z < 0. {
                -start.z / d.z
            } else {
                f32::INFINITY
            };
            let t_wall = if d.x > 0. {
                (1000. - start.x) / d.x
            } else {
                f32::INFINITY
            };
            let t = t_floor.min(t_wall);
            (t <= 1.).then(|| start + d * t)
        }
        fn drop_to_floor(&self, _: &str, origin: Vec3) -> Option<Vec3> {
            Some(Vec3::new(origin.x, origin.y, 0.))
        }
        fn hull_fits(&self, _: &str, origin: Vec3) -> bool {
            origin.x < 990.
        }
    }
    #[test]
    fn prop_physics_create_and_ent_create_parse_like_the_sdk_commands() {
        let mut console = Console::default();
        // CC_Prop_Physics_Create: exactly one argument, else nothing happens.
        assert_eq!(
            console
                .parse("prop_physics_create props_c17/oildrum001")
                .unwrap(),
            Some(Command::SpawnProp("props_c17/oildrum001".into()))
        );
        assert_eq!(console.parse("prop_physics_create").unwrap(), None);
        assert_eq!(console.parse("prop_physics_create a b").unwrap(), None);
        // ent_create: keyvalue pairs; physics props need a model.
        assert_eq!(
            console
                .parse("ent_create prop_physics model models/props_junk/watermelon01.mdl")
                .unwrap(),
            Some(Command::SpawnProp(
                "models/props_junk/watermelon01.mdl".into()
            ))
        );
        assert!(console.parse("ent_create prop_physics").is_err());
        // NPCs take targetname/additionalequipment/NumGrenades, not npc_create_equipment.
        console
            .parse("npc_create_equipment weapon_stunstick")
            .unwrap();
        let Some(Command::Spawn(r)) = console
            .parse("ent_create npc_combine_s targetname s1 additionalequipment weapon_ar2 NumGrenades 3")
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(
            (
                r.classname.as_str(),
                r.name.as_deref(),
                r.equipment.as_str(),
                r.grenades,
                r.aimed
            ),
            ("npc_combine_s", Some("s1"), "weapon_ar2", Some(3), false)
        );
        assert!(r.ent_create && r.yaw.is_none());
        assert_eq!(r.keyvalues(), [("targetname", "s1".to_string())]);
        let Some(Command::Spawn(r)) = console
            .parse("ent_create npc_metropolice squadname cops")
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(r.keyvalues(), [("squadname", "cops".to_string())]);
        // Quoted values keep their spaces: angles "pitch yaw roll".
        let Some(Command::Spawn(r)) = console
            .parse("ent_create npc_citizen \"angles\" \"0 135 0\"")
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(r.yaw, Some(135.));
        let Some(Command::Spawn(r)) = console.parse("ent_create npc_metropolice").unwrap() else {
            panic!()
        };
        assert_eq!((r.equipment.as_str(), r.grenades), ("", None));
        // Our citizen variants are overlay labels, not entity classes; other classes are
        // not runtime-creatable yet.
        assert!(console.parse("ent_create npc_citizen_rebel").is_err());
        assert_eq!(
            console
                .parse("ent_create item_healthkit targetname medkit")
                .unwrap(),
            Some(Command::SpawnPickup(
                "item_healthkit".into(),
                vec![("targetname".into(), "medkit".into())]
            ))
        );
        assert!(console.parse("ent_create item_dynamic_resupply").is_err());
        assert_eq!(console.parse("ent_create").unwrap(), None);
    }
    #[test]
    fn console_commands_follow_source_semantics() {
        let mut console = Console::default();
        assert_eq!(
            console
                .parse("npc_create_equipment weapon_stunstick")
                .unwrap(),
            Some(Command::SetEquipment("weapon_stunstick".into()))
        );
        let Some(Command::Spawn(r)) = console.parse("npc_create npc_metropolice cop1").unwrap()
        else {
            panic!()
        };
        assert_eq!(
            (
                r.classname.as_str(),
                r.name.as_deref(),
                r.equipment.as_str(),
                r.aimed
            ),
            ("npc_metropolice", Some("cop1"), "weapon_stunstick", false)
        );
        let Some(Command::Spawn(r)) = console.parse("npc_create_aimed npc_citizen").unwrap() else {
            panic!()
        };
        assert!(r.aimed && r.name.is_none());
        assert!(
            console.parse("npc_create npc_citizen_rebel").is_err(),
            "a spawn panel variant is no entity class, so retail creates nothing"
        );
        assert!(console.parse("npc_create prop_physics").is_err());
        assert!(console.parse("npc_create").is_err());
        assert_eq!(console.parse("sv_cheats 1").unwrap(), None);
    }
    #[test]
    fn placement_drops_raised_hits_to_the_floor_and_rejects_bad_positions() {
        let eye = Vec3::new(0., 0., 64.);
        let request = |class: &str, aimed| SpawnRequest {
            classname: class.into(),
            name: None,
            equipment: String::new(),
            aimed,
            ..Default::default()
        };
        let down = Vec3::new(1., 0., -0.25).normalize();
        let p = place(&request("npc_metropolice", true), eye, down, &Floor).unwrap();
        assert!(
            (p.origin - Vec3::new(256., 0., 0.)).length() < 1e-2,
            "{p:?}"
        );
        assert_eq!(p.yaw, 0.);
        let p = place(
            &request("npc_metropolice", false),
            eye,
            Vec3::new(0., 1., -0.25),
            &Floor,
        )
        .unwrap();
        assert_eq!(p.yaw, 0.);
        let p = place(&request("npc_manhack", true), eye, down, &Floor).unwrap();
        assert!((p.origin - (Vec3::new(256., 0., 0.) - down * 36.)).length() < 1e-2);
        // Into the wall: the hull does not fit.
        assert!(place(&request("npc_metropolice", true), eye, Vec3::X, &Floor).is_err());
        // ent_create: no hull test, no flying offset, the angles keyvalue's yaw.
        let ent = |class: &str| SpawnRequest {
            ent_create: true,
            yaw: Some(90.),
            ..request(class, false)
        };
        let p = place(&ent("npc_metropolice"), eye, Vec3::X, &Floor).unwrap();
        assert_eq!((p.origin, p.yaw), (Vec3::new(1000., 0., 0.), 90.));
        let p = place(&ent("npc_manhack"), eye, down, &Floor).unwrap();
        assert!((p.origin - Vec3::new(256., 0., 0.)).length() < 1e-2);
        // Straight up: no hit, the NPC stays at its spawn origin.
        assert_eq!(
            place(&request("npc_citizen", true), eye, Vec3::Z, &Floor)
                .unwrap()
                .origin,
            Vec3::ZERO
        );
    }
    #[test]
    fn template_entity_matches_pool_entries_and_rejects_unknown_classes() {
        let vort = template_entity("npc_vortigaunt", 0).unwrap();
        assert_eq!(vort.class(), "npc_vortigaunt");
        assert_eq!(vort.get("model"), Some("models/vortigaunt.mdl"));
        assert_eq!(vort.get(POOL_KEY), Some("npc_vortigaunt"));
        let cop = template_entity("npc_metropolice", 0).unwrap();
        assert_eq!(cop.get("additionalequipment"), Some("weapon_stunstick"));
        let elite = template_entity("npc_combine_s_elite", 0).unwrap();
        assert_eq!(elite.class(), "npc_combine_s");
        assert_eq!(elite.get("model"), Some("models/combine_super_soldier.mdl"));
        assert!(can_late_precache("npc_vortigaunt"));
        assert!(!can_late_precache("npc_not_a_real_class"));
        assert!(template_entity("prop_physics", 0).is_none());
    }
    #[test]
    fn what_the_map_makes_is_in_the_pool() {
        let entity = |pairs: &[(&str, &str)]| modkit_core::Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        };
        let mut world = modkit_core::World {
            entities: vec![
                entity(&[("classname", "npc_maker"), ("NPCType", "npc_Crow")]),
                entity(&[("classname", "npc_maker"), ("NPCType", "npc_crow")]),
                entity(&[("classname", "npc_maker"), ("NPCType", "npc_fastzombie")]),
                entity(&[("classname", "npc_metropolice"), ("manhacks", "1")]),
                entity(&[("classname", "npc_metropolice"), ("manhacks", "0")]),
                entity(&[("classname", "env_headcrabcanister"), ("HeadcrabType", "2")]),
            ],
            ..Default::default()
        };
        append_required_pool(&mut world, &std::collections::BTreeSet::new());
        for (class, count) in [
            ("npc_crow", 1),
            ("npc_fastzombie", 1),
            ("npc_headcrab_fast", 1),
            ("npc_manhack", 1),
            ("npc_headcrab_poison", 1),
            ("npc_headcrab", 0),
        ] {
            assert_eq!(templates(&world, class).len(), count, "{class}");
        }
    }
    #[test]
    fn append_required_pool_adds_only_needed_dependencies_without_duplicates() {
        let mut empty_world = modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![("classname".into(), "npc_metropolice".into())],
            }],
            ..Default::default()
        };
        append_required_pool(&mut empty_world, &std::collections::BTreeSet::new());
        assert_eq!(empty_world.entities.len(), 1);

        let mut zombie_world = modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![("classname".into(), "npc_zombie".into())],
            }],
            ..Default::default()
        };
        append_required_pool(&mut zombie_world, &std::collections::BTreeSet::new());
        assert_eq!(templates(&zombie_world, "npc_zombie_torso").len(), 1);
        assert_eq!(templates(&zombie_world, "npc_headcrab").len(), 1);
        for gib in [
            "models/zombie/classic_legs.mdl",
            "models/zombie/classic_torso.mdl",
            "models/zombie/classic.mdl",
            "models/headcrabclassic.mdl",
        ] {
            assert_eq!(templates(&zombie_world, &gib_label(gib)).len(), 1, "{gib}");
        }
        assert_eq!(zombie_world.entities.len(), 1 + 2 + 4);

        let mut fast_poison_world = modkit_core::World {
            entities: vec![
                modkit_core::Entity {
                    properties: vec![("classname".into(), "npc_fastzombie".into())],
                },
                modkit_core::Entity {
                    properties: vec![("classname".into(), "npc_poisonzombie".into())],
                },
            ],
            ..Default::default()
        };
        append_required_pool(&mut fast_poison_world, &std::collections::BTreeSet::new());
        assert_eq!(templates(&fast_poison_world, "npc_headcrab_fast").len(), 1);
        assert_eq!(
            templates(&fast_poison_world, "npc_headcrab_poison").len(),
            1
        );
        assert_eq!(
            templates(&fast_poison_world, &gib_label("models/headcrab.mdl")).len(),
            1
        );
        assert_eq!(
            templates(&fast_poison_world, &gib_label("models/headcrabblack.mdl")).len(),
            1
        );
        assert_eq!(fast_poison_world.entities.len(), 2 + 2 + 2);

        let mut extra_world = modkit_core::World::default();
        let extras =
            std::collections::BTreeSet::from(["npc_zombie".into(), "npc_metropolice".into()]);
        append_required_pool(&mut extra_world, &extras);
        append_required_pool(&mut extra_world, &extras);
        assert_eq!(
            templates(&extra_world, "npc_zombie").len(),
            pool_slots("npc_zombie")
        );
        assert_eq!(
            templates(&extra_world, "npc_metropolice").len(),
            pool_slots("npc_metropolice")
        );
        assert_eq!(templates(&extra_world, "npc_zombie_torso").len(), 1);
        assert_eq!(templates(&extra_world, "npc_headcrab").len(), 1);
        for gib in [
            "models/zombie/classic_legs.mdl",
            "models/zombie/classic_torso.mdl",
            "models/zombie/classic.mdl",
            "models/headcrabclassic.mdl",
        ] {
            assert_eq!(templates(&extra_world, &gib_label(gib)).len(), 1, "{gib}");
        }
    }

    #[test]
    fn ent_create_accepts_player_weaponstrip() {
        let mut console = Console::default();
        assert_eq!(
            console.parse("ent_create player_weaponstrip"),
            Ok(Some(Command::SpawnPoint {
                classname: "player_weaponstrip".into(),
                keys: Vec::new(),
            }))
        );
        let goal =
            console.parse("ent_create ai_goal_follow actor barney goal !player StartActive 1");
        let keys = [
            ("actor", "barney"),
            ("goal", "!player"),
            ("startactive", "1"),
        ];
        assert_eq!(
            goal,
            Ok(Some(Command::SpawnPoint {
                classname: "ai_goal_follow".into(),
                keys: keys.map(|(k, v)| (k.into(), v.into())).to_vec(),
            }))
        );
    }
}
