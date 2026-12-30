//! Game-neutral data and extension boundary. All positions are Z-up, in Source units.
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub mod animation;
mod brush_set;
pub use brush_set::BrushSet;
pub mod decals;
pub mod lighting;
mod liquids;
pub mod look;
pub mod model_sight;
pub mod movement;
mod opened;
pub use opened::OpenedRegion;
mod provenance;
pub use provenance::{Frame, Provenance};
pub mod step_smoothing;
pub mod studio_decals;
pub mod viewmodel;
pub mod world_extension;
pub use liquids::{Liquid, Liquids, CONTENTS_LIQUID, CONTENTS_SLIME};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vertex {
    pub position: Vec3,
    pub uv: Vec2,
    pub color: [u8; 4],
    #[serde(default)]
    pub light_uv: Vec2,
    #[serde(default)]
    pub skin: Option<animation::Weights>,
    /// Unit model-space normal (studio models); zero where unused.
    #[serde(default)]
    pub normal: Vec3,
}
/// A coarser level of detail of a studio model: the LOD metric it takes over at (its .vtx switch
/// point) and its surfaces.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModelLod {
    pub switch_point: f32,
    pub surfaces: Vec<Surface>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Surface {
    #[serde(default)]
    pub background: bool,
    pub material: String,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    #[serde(default)]
    pub lightmap: Option<usize>,
    /// Studio mesh this surface came from and each vertex's mesh-local index, so facial
    /// flex vertex deltas can be applied.
    #[serde(default)]
    pub flex_source: Option<FlexSource>,
}
/// Material, lightmap page and 3D-skybox flag: world surfaces sharing them draw as one batch.
pub type SurfaceKey = (String, Option<usize>, bool);
impl Surface {
    pub fn key(&self) -> SurfaceKey {
        (self.material.clone(), self.lightmap, self.background)
    }
    /// One world surface per key. Surfaces that share a key (the pieces of static decals of one
    /// material on one lightmap page) keep all their triangles, in order.
    pub fn batch(surfaces: impl IntoIterator<Item = Surface>) -> BTreeMap<SurfaceKey, Surface> {
        let mut batches = BTreeMap::<SurfaceKey, Surface>::new();
        for surface in surfaces {
            match batches.entry(surface.key()) {
                std::collections::btree_map::Entry::Occupied(mut batch) => {
                    let batch = batch.get_mut();
                    let base = batch.vertices.len() as u32;
                    batch.vertices.extend(surface.vertices);
                    batch
                        .indices
                        .extend(surface.indices.iter().map(|i| base + i));
                }
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(surface);
                }
            }
        }
        batches
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlexSource {
    pub bodypart: usize,
    pub model: usize,
    pub mesh: usize,
    pub vertex_ids: Vec<u16>,
    /// VVD tangent S and binormal sign, indexed by mesh-local vertex ID.
    #[serde(default)]
    pub tangents: Vec<[f32; 4]>,
    /// Baked static-prop lighting (VHV) stores one colour record per VTX strip
    /// group, in strip-group vertex order. For every emitted vertex this holds
    /// the flat record ordinal (body part -> submodel -> LOD -> mesh -> strip
    /// group) and the index into that strip group's vertex list. Empty until a
    /// studio mesh is read; `append_static_prop_surfaces` uses it to look up
    /// baked vertex colours.
    #[serde(default)]
    pub baked_vertices: Vec<(u32, u16)>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entity {
    pub properties: Vec<(String, String)>,
}
fn is_plain_actor_class(class: &str) -> bool {
    matches!(class, "generic_actor" | "cycler_actor")
}
/// A class whose model is one body of the physics from the start: props, supply crates (a
/// CPhysicsProp) and vehicles.
pub fn moves_by_physics(class: &str) -> bool {
    class.starts_with("prop_physics")
        || matches!(
            class,
            "item_item_crate" | "prop_vehicle_airboat" | "prop_vehicle_apc" | "prop_vehicle_jeep"
        )
}
/// `Entity::is_actor` by class.
pub fn is_actor_class(class: &str) -> bool {
    class.starts_with("npc_") || is_plain_actor_class(class)
}
impl Entity {
    /// Whether this is its targetname; names have no case in Source.
    pub fn is_named(&self, name: &str) -> bool {
        self.get("targetname")
            .is_some_and(|own| own.eq_ignore_ascii_case(name))
    }
    /// Whether scripts and scenes may take it: an NPC, or an actor without a mind of its own
    /// (genericactor.cpp; Lamarr in Kleiner's lab is one).
    pub fn is_actor(&self) -> bool {
        is_actor_class(self.class())
    }
    /// The actors of genericactor.cpp.
    pub fn is_plain_actor(&self) -> bool {
        is_plain_actor_class(self.class())
    }
    pub fn get(&self, key: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }
    /// The classname: the first key of a parsed map entity, otherwise found by scanning.
    pub fn class(&self) -> &str {
        match self.properties.first() {
            Some((key, value)) if key.eq_ignore_ascii_case("classname") => value,
            _ => self.get("classname").unwrap_or("unknown"),
        }
    }
    pub fn origin(&self) -> Vec3 {
        parse_vec3(self.get("origin").unwrap_or("0 0 0")).unwrap_or(Vec3::ZERO)
    }
}
pub fn parse_vec3(s: &str) -> Option<Vec3> {
    let v: Vec<f32> = s
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    (v.len() == 3 && v.iter().all(|v| v.is_finite())).then(|| Vec3::new(v[0], v[1], v[2]))
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Plane {
    pub normal: Vec3,
    pub distance: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Brush {
    pub planes: Vec<Plane>,
    pub contents: u32,
}
impl Brush {
    /// An axis-aligned box brush.
    pub fn cuboid(min: Vec3, max: Vec3, contents: u32) -> Self {
        let faces = [
            (Vec3::X, max.x),
            (-Vec3::X, -min.x),
            (Vec3::Y, max.y),
            (-Vec3::Y, -min.y),
            (Vec3::Z, max.z),
            (-Vec3::Z, -min.z),
        ];
        let planes = faces.map(|(normal, distance)| Plane { normal, distance });
        Self {
            planes: planes.to_vec(),
            contents,
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct World {
    #[serde(default)]
    pub background_camera: Option<BackgroundCamera>,
    /// Material (lower-case, "" for none) of each side of `brushes[i]`, side order as
    /// in the brush's planes; empty when the loader did not record them.
    #[serde(default)]
    pub brush_side_materials: Vec<Vec<String>>,
    /// Material -> $surfaceprop (lower-case) for brush-side materials, resolved at
    /// load from the owned VMTs.
    #[serde(default)]
    pub material_surfaceprops: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub background_entities: Vec<usize>,
    pub name: String,
    pub surfaces: Vec<Surface>,
    pub brushes: Vec<Brush>,
    /// The map's water and slime (`CONTENTS_LIQUID`), which nothing collides with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub water_brushes: Vec<Brush>,
    /// Space a world extension opened where the map's visibility data says solid. Empty for a
    /// retail map.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opened: Vec<OpenedRegion>,
    /// Boxes, `[min, max]`, where an extension changed the ground: no detail sprite (grass)
    /// grows from a point in one. Empty for a retail map.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bare: Vec<[Vec3; 2]>,
    /// What made the brushes a generator added, for tools. Empty for a retail map.
    pub provenance: Vec<Provenance>,
    pub entities: Vec<Entity>,
    #[serde(default)]
    pub model_instances: Vec<ModelInstance>,
    /// Fixed model lighting in linear Source cube order, keyed by entity.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub model_ambient: std::collections::BTreeMap<usize, world_extension::ModelAmbient>,
    /// Spaces with ambient samples of their own. Empty for a retail map.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ambient_volumes: Vec<world_extension::AmbientVolume>,
    /// Where characters may walk and climb in what world extensions added.
    #[serde(default, skip_serializing_if = "world_extension::NavSpace::is_empty")]
    pub nav: world_extension::NavSpace,
    /// World-space probe overrides keyed by the BSP static-prop ordinal. Static props
    /// occupy the initial slots of model_instances when the loader batches geometry.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub static_prop_lighting_origins: std::collections::BTreeMap<usize, Vec3>,
    /// Static props the map marks as casting no shadow in its baked light, by their place in
    /// `model_instances`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub shadowless_static_props: std::collections::BTreeSet<usize>,
    /// Static props a world extension took out, by their place in `model_instances`. They stay
    /// there until the models load, as the BSP numbers each prop's baked lighting by it. Empty
    /// for a retail map.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub removed_static_props: std::collections::BTreeSet<usize>,
    /// World-space `env_cubemap` sample origins from the BSP cubemaps lump.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cubemap_origins: Vec<Vec3>,
    /// Map-specific strength of environment reflections by lower-case material path.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub reflections: std::collections::BTreeMap<String, f32>,
    /// Cubemap probe origin keyed by index into `World::surfaces`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub surface_cubemap_probes: std::collections::BTreeMap<usize, Vec3>,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub brush_models: Vec<BrushModel>,
    #[serde(default)]
    pub terrain: Vec<Surface>,
    /// info_overlay fragments on world faces (drawn like world surfaces; not decal or impact
    /// receivers).
    #[serde(default)]
    pub overlays: Vec<Surface>,
    #[serde(default)]
    pub model_assets: std::collections::BTreeMap<String, Vec<Surface>>,
    /// Each model asset's levels of detail coarser than the root LOD, finest first.
    #[serde(default)]
    pub model_lods: std::collections::BTreeMap<String, Vec<ModelLod>>,
    /// Collision convexes are separate from visible model triangles.
    #[serde(default)]
    pub model_collision: std::collections::BTreeMap<String, Vec<ConvexPiece>>,
    #[serde(default)]
    pub lightmaps: Vec<Lightmap>,
    /// Faces lit by light styles other than 0, recomposed when a style's value changes.
    #[serde(default)]
    pub lightmap_styles: Vec<StyledLightmap>,
    #[serde(default)]
    pub rigs: std::collections::BTreeMap<String, animation::Rig>,
    /// Leaf ambient samples and world lights for model lighting (None if unreadable).
    #[serde(default)]
    pub lighting: Option<std::sync::Arc<lighting::LightingData>>,
    /// The lamps with a light style that light the static props in `surfaces`.
    #[serde(default)]
    pub prop_lamps: lighting::PropLamps,
    /// Studio illumination origin and flags per model asset key.
    #[serde(default)]
    pub illumination: std::collections::BTreeMap<String, lighting::ModelIllumination>,
    /// Authored VPhysics solid parameters (.phy "solid" block) per model asset key.
    #[serde(default)]
    pub model_physics: std::collections::BTreeMap<String, PhysicsSolid>,
    /// The first compiled VPhysics solid's parameters per brush model index (the map's
    /// PHYSCOLLIDE lump text): what a func_physbox's body is made from.
    #[serde(default)]
    pub brush_model_physics: std::collections::BTreeMap<usize, PhysicsSolid>,
    /// The convex pieces of that solid (VBSP's shrunk brushes, model space), each with its
    /// brush's contents, for the models of func_physbox entities.
    #[serde(default)]
    pub brush_model_collision: std::collections::BTreeMap<usize, Vec<(ConvexPiece, u32)>>,
    /// A static prop's .phy solid surfaceprop per model asset key: what a VPhysics trace
    /// against its hull reports (static props have no `model_physics` entry).
    #[serde(default)]
    pub model_surfaceprops: std::collections::BTreeMap<String, String>,
    /// How looks and shots pass a model, by asset key.
    #[serde(default)]
    pub model_sight: std::collections::BTreeMap<String, model_sight::ModelSight>,
    /// Ragdolls (.phy ragdoll section) per NPC model asset key, prepared at load.
    #[serde(default)]
    pub model_ragdolls: std::collections::BTreeMap<String, std::sync::Arc<RagdollModel>>,
    /// Studio header mass (Studio_GetMass, the NPC physics shadow's mass) per NPC model
    /// asset key.
    #[serde(default)]
    pub model_mass: std::collections::BTreeMap<String, f32>,
    /// Studio body parts (submodel count, body value stride) per lowercase model path,
    /// for models whose bodygroups change at runtime (SetBodygroup); their body variants
    /// are preloaded in `model_assets`.
    #[serde(default)]
    pub model_body_parts: std::collections::BTreeMap<String, Vec<(usize, i32)>>,
    /// prop_data health per model asset key (CPropData::ParsePropData: the MDL's
    /// prop_data block over its propdata.txt base chain); 0 = unbreakable.
    #[serde(default)]
    pub model_prop_health: std::collections::BTreeMap<String, f32>,
    /// Gibs (.phy `break` blocks) per breakable model asset key; each gib model's
    /// physics is in `model_physics`/`model_collision` under its skin-0 key.
    #[serde(default)]
    pub model_breaks: std::collections::BTreeMap<String, Vec<BreakModel>>,
    /// The resolved prop_data block per breakable model asset key (damage modifiers,
    /// damage table, propdata chunk sets).
    #[serde(default)]
    pub model_prop_data: std::collections::BTreeMap<String, PropData>,
    /// Prop data of breakable brushes by their `propdata` keyvalue.
    #[serde(default)]
    pub brush_prop_data: std::collections::BTreeMap<i32, PropData>,
    /// The bones of an animated prop that carry a solid, each with its pieces in the bone's
    /// space, per model asset key.
    #[serde(default)]
    pub bone_followers: std::collections::BTreeMap<String, Vec<(usize, Vec<ConvexPiece>)>>,
    /// What each door entity sounds like.
    #[serde(default)]
    pub door_sounds: std::collections::BTreeMap<usize, DoorSounds>,
    /// scripts/propdata.txt "BreakableModels": chunk set name -> chunk models (smallest
    /// first), each model's physics under its skin-0 key when a map prop can use it.
    #[serde(default)]
    pub breakable_chunks: Vec<(String, Vec<String>)>,
    /// Resolved surfaceproperties entries (lowercase name, "base" inheritance applied).
    #[serde(default)]
    pub surface_materials: std::collections::BTreeMap<String, SurfaceMaterial>,
    /// Materials of world faces flagged `SURF_NOSHADOWS` (water): no projected shadow lands on
    /// them.
    #[serde(default)]
    pub no_shadow_materials: std::collections::BTreeSet<String>,
    /// Share of the light each world material gives back, by linear color (the map compiler's
    /// texture reflectivity). Materials the map does not use are absent.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub reflectivity: std::collections::BTreeMap<String, Vec3>,
}
/// One .phy "solid" block. Defaults follow SDK g_PhysDefaultObjectParams
/// (physics_shared.cpp): mass 1, inertia 1, damping 0.1, rotdamping 0.1, "DEFAULT".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhysicsSolid {
    pub index: i32,
    /// Kilograms.
    pub mass: f32,
    /// Multiplier on the shape inertia tensor.
    pub inertia: f32,
    pub damping: f32,
    pub rotdamping: f32,
    pub surfaceprop: String,
    /// Cubic inches, 0 when absent.
    pub volume: f32,
    /// The collision model's precomputed IVP mass center (Source units) and principal
    /// rotation inertia per kilogram (m^2, Source axes), when the solid was read.
    #[serde(default)]
    pub compact_inertia: Option<(Vec3, Vec3)>,
    /// The collision file's stored drag fractions (VPHY header, stored order), when read.
    #[serde(default)]
    pub drag_fractions: Option<Vec3>,
    /// Air drag coefficient (`drag`), 1 when absent.
    #[serde(default)]
    pub drag: Option<f32>,
}
/// A door's sounds, by soundscript name or wave path; an empty one is silent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DoorSounds {
    pub opening: String,
    pub closing: String,
    pub opened: String,
    pub closed: String,
    /// The handle of a locked door, and of one that opens.
    pub locked: String,
    pub unlocked: String,
}
/// A prop's prop_data after CPropData::ParsePropFromKV: the propdata.txt "base" chain
/// first, then the model's own block. Defaults follow CBreakableProp (modifiers 1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PropData {
    pub health: f32,
    pub dmg_bullets: f32,
    pub dmg_club: f32,
    pub dmg_explosive: f32,
    /// Custom physics impact damage table ("glass"); None = the NPC table.
    pub damage_table: Option<String>,
    /// Propdata chunk set ("WoodChunks") used when the model has no .phy gibs.
    pub breakable_model: Option<String>,
    pub breakable_count: i32,
    pub breakable_skin: i32,
    /// explosive_damage / explosive_radius when the prop_data section sets them (they
    /// override the entity's ExplodeDamage / ExplodeRadius keyvalues).
    pub explosive_damage: Option<f32>,
    pub explosive_radius: Option<f32>,
    /// fire_interactions (PROPINTER_FIRE_FLAMMABLE, _EXPLOSIVE_RESIST,
    /// _IGNITE_HALFHEALTH): the model's sections beside prop_data, or a base's own.
    #[serde(default)]
    pub flammable: bool,
    #[serde(default)]
    pub explosive_resist: bool,
    #[serde(default)]
    pub ignite_halfhealth: bool,
    /// physgun_interactions onbreak explode_fire (PROPINTER_PHYSGUN_BREAK_EXPLODE: the gas
    /// can's PropaneTank.Burst instead of the explosion sound).
    #[serde(default)]
    pub break_explode: bool,
    /// physgun_interactions onlaunch spin_zaxis (PROPINTER_PHYSGUN_LAUNCH_SPIN_Z: the
    /// sawblade): a slicing object (FVPHYSICS_DMG_SLICE), held at its preferred carry
    /// angles, launched spinning about its z axis.
    #[serde(default)]
    pub spin_z: bool,
    /// physgun_interactions onworldimpact stick (PROPINTER_PHYSGUN_WORLD_STICK): the
    /// first world hit after a gravity gun launch can embed it (the sawblade).
    #[serde(default)]
    pub world_stick: bool,
    /// The model's physgun_interactions preferred_carryangles (pitch yaw roll), read by
    /// CPhysicsProp::GetPropDataAngles.
    #[serde(default)]
    pub carry_angles: Option<[f32; 3]>,
}
impl PropData {
    /// Prop data with the default modifiers (CBreakableProp's 1.0) and nothing else.
    pub const DEFAULT: Self = Self {
        health: 0.,
        dmg_bullets: 1.,
        dmg_club: 1.,
        dmg_explosive: 1.,
        damage_table: None,
        breakable_model: None,
        breakable_count: 0,
        breakable_skin: 0,
        explosive_damage: None,
        explosive_radius: None,
        flammable: false,
        explosive_resist: false,
        ignite_halfhealth: false,
        break_explode: false,
        spin_z: false,
        world_stick: false,
        carry_angles: None,
    };
}
impl Default for PropData {
    fn default() -> Self {
        Self::DEFAULT
    }
}
/// One gib of a breakable model: a .phy `break` block (CBreakParser defaults: health 1,
/// fadetime 20 s, not a ragdoll, no offset).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BreakModel {
    /// Normalized "models/....mdl" path (FixupModelName).
    pub model: String,
    pub ragdoll: bool,
    pub offset: Vec3,
    pub health: f32,
    pub fade_time: f32,
    /// Some(true): COLLISION_GROUP_DEBRIS ("debris" > 0, or a "fadetime" without an
    /// earlier "debris"); Some(false): INTERACTIVE; None: the breaking prop's group.
    pub debris: Option<bool>,
    pub motion_disabled: bool,
    /// "burst": outward speed (units/s) away from the parent origin; absent = the
    /// breaking prop's default (CBreakableProp::Break: 100).
    #[serde(default)]
    pub burst: Option<f32>,
}
impl Default for PhysicsSolid {
    fn default() -> Self {
        Self {
            index: 0,
            mass: 1.,
            inertia: 1.,
            damping: 0.1,
            rotdamping: 0.1,
            surfaceprop: "default".into(),
            volume: 0.,
            compact_inertia: None,
            drag_fractions: None,
            drag: None,
        }
    }
}
/// surfacedata_t fields that gameplay uses (vphysics_interface.h), values from
/// scripts/surfaceproperties*.txt after "base" inheritance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceMaterial {
    pub friction: f32,
    pub elasticity: f32,
    /// kg / m^3.
    pub density: f32,
    pub hardness_factor: f32,
    pub hard_threshold: f32,
    pub hard_velocity_threshold: f32,
    pub roughness_factor: f32,
    pub rough_threshold: f32,
    pub impact_hard: Option<String>,
    pub impact_soft: Option<String>,
    pub scrape_smooth: Option<String>,
    pub scrape_rough: Option<String>,
    pub break_sound: Option<String>,
    /// Game material character ('X' marks no-sound surfaces such as sky/nodraw).
    pub game_material: Option<char>,
    /// surfacegameprops_t jumpFactor / maxSpeedFactor (player movement on this
    /// ground; 1 unless a script lowers them, e.g. slipperyslime's jumpfactor).
    #[serde(default = "one")]
    pub jump_factor: f32,
    #[serde(default = "one")]
    pub max_speed_factor: f32,
    /// surfacephysicsparams_t thickness (inches; sheet materials) and dampening
    /// (contact drag). Parsed for reference: vphysics' use of them is not in the SDK.
    #[serde(default)]
    pub thickness: f32,
    #[serde(default)]
    pub dampening: f32,
}
fn one() -> f32 {
    1.
}
impl Default for SurfaceMaterial {
    fn default() -> Self {
        Self {
            friction: 0.,
            elasticity: 0.,
            density: 0.,
            hardness_factor: 0.,
            hard_threshold: 0.,
            hard_velocity_threshold: 0.,
            roughness_factor: 0.,
            rough_threshold: 0.,
            impact_hard: None,
            impact_soft: None,
            scrape_smooth: None,
            scrape_rough: None,
            break_sound: None,
            game_material: None,
            jump_factor: 1.,
            max_speed_factor: 1.,
            thickness: 0.,
            dampening: 0.,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConvexPiece {
    pub vertices: Vec<Vec3>,
    pub indices: Vec<[u32; 3]>,
}
/// A model's ragdoll (ragdoll_shared.cpp RagdollCreateObjects): one body per .phy solid,
/// its convex pieces in its bone's space, joined by ragdoll constraints.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RagdollModel {
    pub bodies: Vec<RagdollBody>,
    pub joints: Vec<RagdollJoint>,
    /// CRagdollCollisionRules: false ("selfcollisions" "0") lets only `collision_pairs`
    /// (body indices) collide with each other.
    pub self_collisions: bool,
    pub collision_pairs: Vec<(usize, usize)>,
    /// CRagdollAnimatedFriction ("animatedfriction"): min and max joint friction, then the
    /// ramp-in, ramp-out and hold times (C_ClientRagdoll::HandleAnimatedFriction).
    pub animated_friction: Option<[f32; 5]>,
}
/// One ragdoll solid: the studio bone it simulates and its authored parameters.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RagdollBody {
    pub bone: usize,
    /// Convex pieces in bone space (Source units and axes).
    pub pieces: Vec<ConvexPiece>,
    /// Kilograms.
    pub mass: f32,
    pub inertia: f32,
    pub damping: f32,
    pub rotdamping: f32,
    pub surfaceprop: String,
    /// The solid's IVP mass center (bone space) and rotation inertia per kilogram.
    pub compact_inertia: Option<(Vec3, Vec3)>,
}
/// constraint_ragdollparams_t: the child body's rotation limits about its own x, y and
/// z axes (degrees) relative to the parent, with the friction torque per axis.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RagdollJoint {
    pub parent: usize,
    pub child: usize,
    pub limits: [(f32, f32); 3],
    pub friction: [f32; 3],
    /// Studio_CalcBoneToBoneTransform at the reference pose: the child bone's frame in
    /// the parent bone's space (translation, rotation).
    pub child_in_parent: (Vec3, glam::Quat),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackgroundCamera {
    pub origin: Vec3,
    pub scale: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lightmap {
    pub width: u16,
    pub height: u16,
    /// Linear, unclamped baked light as IEEE half-float bits (RGBA16F texels).
    pub rgba: Vec<u16>,
    /// Directional lightmap sub-pages 1..=3 (`SURF_BUMPLIGHT` basis 0..=2) as RGBA16F texels,
    /// present only on atlas pages carrying bumped faces.
    #[serde(default)]
    pub bump: Option<Box<[Vec<u16>; 3]>>,
}
/// Light samples by the style that scales them. A compiled map numbers its styles below 64 and has at most four on a face. What an extension
/// adds may use any number, and as many on a face as it needs.
pub type StyleSamples = Vec<(u16, Vec<[f32; 3]>)>;
/// A face's atlas rectangle lit by more than style 0: each style's linear samples (row-major,
/// width x height), summed times the style's value.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StyledLightmap {
    pub page: usize,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
    pub styles: StyleSamples,
    #[serde(default)]
    pub bump_styles: Option<[StyleSamples; 3]>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BrushModel {
    pub id: usize,
    pub surfaces: Vec<Surface>,
    pub brushes: Vec<Brush>,
    pub mins: Vec3,
    pub maxs: Vec3,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ModelInstance {
    #[serde(default)]
    pub background: bool,
    pub model: String,
    pub origin: Vec3,
    /// Pitch, yaw, roll, in degrees, applied in Source's Z-up convention.
    pub angles: Vec3,
    pub skin: usize,
    /// The studio body value (m_nBody: each body part's submodel, SetBodygroup).
    #[serde(default)]
    pub body: i32,
    pub scale: f32,
    pub kind: String,
    #[serde(default)]
    pub solid: bool,
    /// Original Source static-prop SolidType byte; absent for entity models and
    /// portable inputs that do not supply this engine-specific collision mode.
    #[serde(default)]
    pub solid_mode: Option<u8>,
    #[serde(default)]
    pub entity: Option<usize>,
    /// What its materials show changed, as [`look::Look::name`] writes it after no material
    /// (`?tint=1,2,3`); empty for the model as it is.
    #[serde(default)]
    pub look: String,
}
impl ModelInstance {
    /// Whether it collides as its model's collision file says (SOLID_VPHYSICS, the editor's
    /// default for props), not as it looks.
    pub fn solid_as_compiled(&self, entities: &[Entity]) -> bool {
        match self.kind.as_str() {
            "static_prop" => self.solid_mode == Some(6),
            // A plain slab without the handle, on which the player climbed.
            "prop_door_rotating" => true,
            "prop_dynamic" | "prop_dynamic_override" | "dynamic_prop" => (self.entity)
                .and_then(|id| entities.get(id))
                .is_none_or(|prop| prop.get("solid").unwrap_or("6").trim() == "6"),
            _ => false,
        }
    }
    pub fn asset_key(&self) -> String {
        let (model, skin, look) = (self.model.to_lowercase(), self.skin, &self.look);
        if self.body == 0 {
            format!("{model}#{skin}{look}")
        } else {
            format!("{model}#{skin}@{}{look}", self.body)
        }
    }
}
impl World {
    /// Merge a late-loaded model's tables (keys this world lacks only) and its warnings.
    pub fn merge_model_tables(&mut self, loaded: World) {
        fn merge<K: Ord, V>(
            into: &mut std::collections::BTreeMap<K, V>,
            from: std::collections::BTreeMap<K, V>,
        ) {
            for (k, v) in from {
                into.entry(k).or_insert(v);
            }
        }
        merge(&mut self.model_assets, loaded.model_assets);
        merge(&mut self.model_lods, loaded.model_lods);
        merge(&mut self.model_collision, loaded.model_collision);
        merge(&mut self.model_surfaceprops, loaded.model_surfaceprops);
        // A rig that is in takes the clips it lacks: an extension adds some only once asked.
        for (key, rig) in loaded.rigs {
            match self.rigs.entry(key) {
                std::collections::btree_map::Entry::Occupied(mut had) => {
                    merge(&mut had.get_mut().clips, rig.clips);
                }
                std::collections::btree_map::Entry::Vacant(free) => {
                    free.insert(rig);
                }
            }
        }
        merge(&mut self.illumination, loaded.illumination);
        merge(&mut self.model_physics, loaded.model_physics);
        merge(&mut self.model_mass, loaded.model_mass);
        merge(&mut self.model_body_parts, loaded.model_body_parts);
        merge(&mut self.model_ragdolls, loaded.model_ragdolls);
        merge(&mut self.model_prop_health, loaded.model_prop_health);
        merge(&mut self.model_prop_data, loaded.model_prop_data);
        merge(&mut self.model_breaks, loaded.model_breaks);
        merge(&mut self.model_sight, loaded.model_sight);
        self.warnings.extend(loaded.warnings);
    }
    /// CBasePlayer::EntSelectSpawnPoint without a landmark start spot: FindPlayerStart
    /// takes the info_player_start with SF_PLAYER_START_MASTER (spawnflags 1), else the
    /// first one; info_player_deathmatch is this host's last resort.
    pub fn spawn(&self) -> (Vec3, f32) {
        let starts = || {
            self.entities
                .iter()
                .filter(|e| e.class() == "info_player_start")
        };
        let master = starts().find(|e| {
            e.get("spawnflags")
                .and_then(|f| f.trim().parse::<u32>().ok())
                .is_some_and(|f| f & 1 != 0)
        });
        if let Some(e) = master.or_else(|| starts().next()).or_else(|| {
            self.entities
                .iter()
                .find(|e| e.class() == "info_player_deathmatch")
        }) {
            let yaw = parse_vec3(e.get("angles").unwrap_or("0 0 0"))
                .unwrap_or(Vec3::ZERO)
                .y
                .to_radians();
            return (e.origin() + Vec3::Z * 64., yaw);
        }
        (Vec3::new(0., 0., 128.), 0.)
    }
    /// Player hull sweep against convex brush planes and the player brush mask.
    /// This geometric query does not implement material or moving-ground behavior.
    pub fn trace(&self, start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3) -> Trace {
        trace_brushes(&self.brushes, start, end, mins, maxs, 0x1400b)
    }
    pub fn slide(&self, mut position: Vec3, mut delta: Vec3, mins: Vec3, maxs: Vec3) -> Vec3 {
        for _ in 0..4 {
            let hit = self.trace(position, position + delta, mins, maxs);
            if hit.all_solid {
                break;
            }
            position += delta * hit.fraction;
            if hit.fraction >= 1. {
                break;
            }
            delta *= 1. - hit.fraction;
            delta -= hit.normal * delta.dot(hit.normal).min(0.);
        }
        position
    }
    pub fn raycast(&self, origin: Vec3, direction: Vec3, max_distance: f32) -> Option<Vec3> {
        let mut nearest = max_distance;
        for surface in &self.surfaces {
            for tri in surface.indices.as_chunks::<3>().0 {
                let a = surface.vertices[tri[0] as usize].position;
                let b = surface.vertices[tri[1] as usize].position;
                let c = surface.vertices[tri[2] as usize].position;
                let edge1 = b - a;
                let edge2 = c - a;
                let p = direction.cross(edge2);
                let determinant = edge1.dot(p);
                if determinant.abs() < 1e-6 {
                    continue;
                }
                let inv = 1. / determinant;
                let t = origin - a;
                let u = t.dot(p) * inv;
                if !(0. ..=1.).contains(&u) {
                    continue;
                }
                let q = t.cross(edge1);
                let v = direction.dot(q) * inv;
                if v < 0. || u + v > 1. {
                    continue;
                }
                let distance = edge2.dot(q) * inv;
                if distance > 0. && distance < nearest {
                    nearest = distance;
                }
            }
        }
        (nearest < max_distance).then(|| origin + direction * nearest)
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Trace {
    pub fraction: f32,
    pub normal: Vec3,
    pub start_solid: bool,
    /// The sweep stays inside a solid throughout, rather than merely starting inside.
    pub all_solid: bool,
}

/// Sweep an axis-aligned hull against the actual convex brush planes, including
/// BSP bevel planes. Preserve the collision epsilon without approximate GJK normals.
/// Overlap uses half that epsilon so touching a floor is not a penetrating start.
pub fn trace_brushes(
    brushes: &[Brush],
    start: Vec3,
    end: Vec3,
    mins: Vec3,
    maxs: Vec3,
    contents_mask: u32,
) -> Trace {
    let mut result = Trace::miss();
    for brush in brushes {
        if brush.contents & contents_mask != 0 {
            sweep_planes(&brush.planes, start, end, mins, maxs, &mut result);
        }
    }
    result
}

/// Sweep a hull against one axis-aligned box using the same planes and contact rules as a brush.
pub fn trace_box(start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3, bounds: (Vec3, Vec3)) -> Trace {
    let (lo, hi) = bounds;
    let planes = [
        (Vec3::X, hi.x),
        (-Vec3::X, -lo.x),
        (Vec3::Y, hi.y),
        (-Vec3::Y, -lo.y),
        (Vec3::Z, hi.z),
        (-Vec3::Z, -lo.z),
    ]
    .map(|(normal, distance)| Plane { normal, distance });
    let mut result = Trace::miss();
    sweep_planes(&planes, start, end, mins, maxs, &mut result);
    result
}

impl Trace {
    /// A sweep that met nothing.
    pub(crate) fn miss() -> Self {
        Self {
            fraction: 1.,
            normal: Vec3::ZERO,
            start_solid: false,
            all_solid: false,
        }
    }
}

/// Adds one brush to a sweep's result. Brushes must be added in their list order: the first
/// brush owns an equal-fraction normal, and a solid end keeps the normal found before it.
pub(crate) fn sweep_planes(
    planes: &[Plane],
    start: Vec3,
    end: Vec3,
    mins: Vec3,
    maxs: Vec3,
    result: &mut Trace,
) {
    if !planes.is_empty() {
        let mut enter = -1f32;
        let mut leave = 1f32;
        let mut normal = Vec3::ZERO;
        let mut start_inside = true;
        let mut end_inside = true;
        let mut reject = false;
        for plane in planes {
            let n = plane.normal;
            let support = Vec3::new(
                if n.x >= 0. { mins.x } else { maxs.x },
                if n.y >= 0. { mins.y } else { maxs.y },
                if n.z >= 0. { mins.z } else { maxs.z },
            );
            let distance = plane.distance - n.dot(support);
            let a = n.dot(start) - distance;
            let b = n.dot(end) - distance;
            start_inside &= a < -0.015625;
            end_inside &= b < -0.015625;
            if a > 0. && b > 0. {
                // Retail (engine.dll's box and plane clips alike): a sweep that stays in
                // front of a face misses the brush, however close it ends. Only one that
                // enters it stops, the epsilon short.
                reject = true;
                break;
            }
            if a <= 0. && b <= 0. {
                // A touching/shallow start can move tangentially or outward;
                // movement into its boundary still has a time-zero contact.
                if a >= -0.015625 && b < a && enter < 0. {
                    enter = 0.;
                    normal = n;
                }
                continue;
            }
            if a > b {
                let f = ((a - 0.03125) / (a - b)).max(0.);
                if f > enter {
                    enter = f;
                    normal = n;
                }
            } else {
                leave = leave.min((a + 0.03125) / (a - b));
            }
        }
        if reject {
            return;
        }
        if start_inside {
            result.start_solid = true;
            if end_inside {
                result.all_solid = true;
                result.fraction = 0.;
            }
            return;
        }
        if enter >= 0. && enter < leave && enter < result.fraction {
            result.fraction = enter;
            result.normal = normal;
        }
    }
}

/// Hosts supply assets and collision; mods add portable content without depending on Source.
pub trait ModPlugin {
    fn name(&self) -> &str;
    fn on_load(&mut self, world: &World);
    fn tick(&mut self, dt: f32, context: &mut ModContext<'_>);
}
pub struct ModContext<'a> {
    pub world: &'a World,
    pub blocks: &'a mut Vec<Block>,
    pub player: Vec3,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Block {
    pub position: Vec3,
    pub size: f32,
    pub color: [u8; 4],
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_player_spawns_at_the_master_player_start() {
        let start = |origin: &str, flags: &str| Entity {
            properties: vec![
                ("classname".into(), "info_player_start".into()),
                ("origin".into(), origin.into()),
                ("angles".into(), "0 90 0".into()),
                ("spawnflags".into(), flags.into()),
            ],
        };
        // d1_trainstation_01: the master start in front of the intro G-Man comes later.
        let mut world = World {
            entities: vec![
                start("-4690 -1186 -27", "0"),
                start("-14576 -14208 -1300", "1"),
            ],
            ..Default::default()
        };
        assert_eq!(world.spawn().0, Vec3::new(-14576., -14208., -1236.));
        world.entities[1].properties[3].1 = "0".into();
        assert_eq!(world.spawn().0, Vec3::new(-4690., -1186., 37.));
    }
    #[test]
    fn surface_batches_keep_every_piece_sharing_a_key() {
        let triangle = |material: &str, lightmap, x: f32| Surface {
            background: false,
            material: material.into(),
            vertices: [0., 1., 2.]
                .map(|y| Vertex {
                    position: Vec3::new(x, y, 0.),
                    uv: Vec2::ZERO,
                    color: [255; 4],
                    light_uv: Vec2::ZERO,
                    skin: None,
                    normal: Vec3::Z,
                })
                .to_vec(),
            indices: vec![0, 1, 2],
            lightmap,
            flex_source: None,
        };
        // Two decals of one material on one lightmap page, one on another page.
        let batches = Surface::batch([
            triangle("decals/leaves", Some(0), 1.),
            triangle("decals/leaves", Some(1), 2.),
            triangle("decals/leaves", Some(0), 3.),
        ]);
        assert_eq!(batches.len(), 2);
        let page0 = &batches[&("decals/leaves".into(), Some(0), false)];
        assert_eq!(page0.indices, [0, 1, 2, 3, 4, 5]);
        let xs: Vec<f32> = page0.vertices.iter().map(|v| v.position.x).collect();
        assert_eq!(xs, [1., 1., 1., 3., 3., 3.]);
    }
    fn cube() -> World {
        World {
            brushes: vec![Brush {
                contents: 1,
                planes: vec![
                    Plane {
                        normal: Vec3::X,
                        distance: 1.,
                    },
                    Plane {
                        normal: -Vec3::X,
                        distance: 1.,
                    },
                    Plane {
                        normal: Vec3::Y,
                        distance: 1.,
                    },
                    Plane {
                        normal: -Vec3::Y,
                        distance: 1.,
                    },
                    Plane {
                        normal: Vec3::Z,
                        distance: 1.,
                    },
                    Plane {
                        normal: -Vec3::Z,
                        distance: 1.,
                    },
                ],
            }],
            ..Default::default()
        }
    }
    #[test]
    fn sweep_stops_at_wall() {
        let t = cube().trace(Vec3::new(3., 0., 0.), Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
        assert!((t.fraction - 2. / 3.).abs() < 0.02);
        assert_eq!(t.normal, Vec3::X);
    }
    #[test]
    fn hull_expands_obstacle() {
        let t = cube().trace(
            Vec3::new(4., 0., 0.),
            Vec3::ZERO,
            Vec3::splat(-1.),
            Vec3::splat(1.),
        );
        assert!((t.fraction - 0.5).abs() < 0.02);
    }
    #[test]
    fn slide_preserves_tangent() {
        let p = cube().slide(
            Vec3::new(3., 0., 0.),
            Vec3::new(-3., 0.5, 0.),
            Vec3::ZERO,
            Vec3::ZERO,
        );
        assert!(p.x > 1. && p.x < 1.05);
        assert!((p.y - 0.5).abs() < 0.01);
    }
    #[test]
    fn duplicate_entity_outputs_survive() {
        let e = Entity {
            properties: vec![
                ("OnTrigger".into(), "a".into()),
                ("OnTrigger".into(), "b".into()),
            ],
        };
        assert_eq!(e.properties.len(), 2);
    }
    #[test]
    fn merge_model_tables_gives_a_rig_that_is_in_the_clips_it_lacks() {
        let rig = |names: &[&str]| crate::animation::Rig {
            clips: (names.iter())
                .map(|n| {
                    let clip = crate::animation::Clip {
                        events: Vec::new(),
                        fps: 30.,
                        looping: false,
                        frames: Vec::new(),
                        layer: Default::default(),
                    };
                    ((*n).to_owned(), clip)
                })
                .collect(),
            ..Default::default()
        };
        let mut base = World::default();
        base.rigs.insert("m".into(), rig(&["idle"]));
        let mut incoming = World::default();
        incoming.rigs.insert("m".into(), rig(&["press"]));
        base.merge_model_tables(incoming);
        assert!(["idle", "press"]
            .iter()
            .all(|n| base.rigs["m"].clips.contains_key(*n)));
    }
    #[test]
    fn merge_model_tables_adds_ragdolls_and_body_parts_without_overwriting() {
        let mut base = World::default();
        base.model_body_parts
            .insert("models/existing.mdl".into(), vec![(1, 1)]);
        base.model_ragdolls.insert(
            "models/existing.mdl#0".into(),
            std::sync::Arc::new(RagdollModel::default()),
        );
        let mut incoming = World::default();
        incoming
            .model_body_parts
            .insert("models/existing.mdl".into(), vec![(9, 9)]);
        incoming
            .model_body_parts
            .insert("models/new.mdl".into(), vec![(2, 1)]);
        incoming.model_ragdolls.insert(
            "models/new.mdl#0".into(),
            std::sync::Arc::new(RagdollModel::default()),
        );
        base.merge_model_tables(incoming);
        assert_eq!(base.model_body_parts["models/existing.mdl"], vec![(1, 1)]);
        assert_eq!(base.model_body_parts["models/new.mdl"], vec![(2, 1)]);
        assert!(base.model_ragdolls.contains_key("models/new.mdl#0"));
    }
}
