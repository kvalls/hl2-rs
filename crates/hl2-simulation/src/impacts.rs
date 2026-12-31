//! Shared owned impact selection and triangle-clipped marks. No GPU or file I/O in add.
mod groups;
mod physics_sounds;
use crate::{
    entities::Scene,
    physics::{Physics, RayHit},
    random::Random,
};
use glam::Vec3 as GVec3;
use modkit_core::{decals, Surface, World};
use source_assets::{keyvalues, vpk::Vfs, vtf};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};
// VPhysics hulls can sit slightly outside a model's visible triangles. Keep
// a bounded, same-receiver projection instead of painting the collision plane.
// This is an approximate render-mesh adapter, not Source's studio decal system.
/// How far a static prop's drawn mesh may sit from its hull for a decal (our bound, not a
/// Source constant: a curved bench back or a tree trunk sits a few units inside its hull).
const STATIC_PROP_GAP: f32 = 4.;
/// How far from a hit its drawn receiver may lie: an entity model's hull 1.5 units (model
/// space), a static prop's hull STATIC_PROP_GAP, the world's own faces nothing.
fn receiver_gap(hit: &RayHit, world: &World, physics: &Physics, scale: f32) -> f32 {
    if hit.entity < world.entities.len() {
        1.5 / scale
    } else if physics.static_surfaceprop(hit).is_some() {
        STATIC_PROP_GAP
    } else {
        0.
    }
}
struct Located<'a> {
    surfaces: std::borrow::Cow<'a, [Surface]>,
    /// The surfaces are the static world's, which `Impacts::world_index` covers.
    indexed: bool,
    /// A face of the world or a brush model, not a model's mesh.
    face: bool,
    center: GVec3,
    normal: GVec3,
    rotation: glam::Quat,
    scale: f32,
    prop: String,
}
pub struct Mark {
    pub id: usize,
    pub vertices: Vec<decals::DecalVertex>,
    /// Only temporary brush decals participate in face-local replacement.
    pub(crate) faces: overlap::Faces,
    pub material: String,
    pub entity: usize,
    pub scale: f32,
    /// Linear light at the hit for translucent (lightmapped) decals; white otherwise.
    pub tint: [f32; 3],
}
pub struct Texture {
    pub image: Arc<vtf::Image>,
    pub scale: f32,
    /// `$translucent` decals alpha-blend over the surface (beersplash, blood_gunshot_decal);
    /// DecalModulate always modulates it (bullet holes, blood), whatever its `$translucent`.
    pub translucent: bool,
}
impl Texture {
    /// Half the width of a mark made with it, in units.
    pub fn radius(&self) -> f32 {
        f32::from(self.image.width) * self.scale * 0.5
    }
}
/// A decal on a skinned NPC (DESIGN 13f): built by the host from the model as posed
/// now, then carried by its bones.
#[derive(Clone, Debug, serde::Serialize)]
pub struct StudioDecal {
    pub id: usize,
    pub entity: usize,
    pub position: glam::Vec3,
    /// The shot's direction (into the model).
    pub direction: glam::Vec3,
    /// The world decal's `$modelmaterial` (its texture is in `Impacts::textures`).
    pub material: String,
    /// Half the world decal's width (subrect width x $decalscale / 2).
    pub radius: f32,
}
mod npc;
mod overlap;
mod surface_index;
pub use npc::RICOCHET_SOUND;
/// The surface of a model that names none; most HL2 humans and Combine name this one.
const FLESH: &str = "flesh";
/// TranslationData "F" -> Impact.Flesh (owned scripts/decals_subrect.txt).
const FLESH_DECALS: [&str; 5] = [
    "decals/flesh/blood1_subrect",
    "decals/flesh/blood2_subrect",
    "decals/flesh/blood3_subrect",
    "decals/flesh/blood4_subrect",
    "decals/flesh/blood5_subrect",
];
#[derive(Default)]
pub struct Impacts {
    pub marks: Vec<Mark>,
    pub textures: HashMap<String, Texture>,
    properties: BTreeMap<String, keyvalues::Entry>,
    surfaceprops: BTreeMap<String, String>,
    /// Surfaceprops of authored VPhysics bodies (their impact sounds are preloaded).
    vphysics_props: std::collections::BTreeSet<String>,
    pub errors: BTreeMap<String, String>,
    pub created: usize,
    pub unclippable: usize,
    /// Studio decals waiting for the host to build them, and how many were queued.
    pub studio_requests: Vec<StudioDecal>,
    pub studio_created: usize,
    dice: Random,
    /// World decal -> its `$modelmaterial` (drawn on models instead).
    pub(crate) model_materials: HashMap<String, String>,
    /// The static world's triangles by box, so a mark tests only those it can reach.
    world_index: Option<surface_index::SurfaceIndex>,
    sky_index: Option<surface_index::SurfaceIndex>,
}
fn decal_materials() -> Vec<String> {
    ["metal", "wood", "glass", "sand", "concrete"]
        .into_iter()
        .flat_map(|family| (0..5).map(move |n| npc::bullet_hole(family, n)))
        .chain([crate::weapon_bugbait::SPLAT_DECAL.to_string()])
        .chain(crate::ai::manhack::body::CUT_DECALS.map(String::from))
        .chain(
            groups::BLOOD
                .iter()
                .chain(&groups::YELLOW_BLOOD)
                .chain(&crate::projectiles::detonation::SCORCH_DECALS)
                .chain(&crate::projectiles::detonation::SMALL_SCORCH_DECALS)
                .chain(&FLESH_DECALS)
                .copied()
                .chain(
                    [
                        npc::METAL_DECALS,
                        npc::CONCRETE_DECALS,
                        npc::ALIEN_DECALS,
                        npc::ANTLION_DECALS,
                        npc::BLOODY_DECALS,
                    ]
                    .into_iter()
                    .flatten(),
                )
                .map(String::from),
        )
        .collect()
}

/// The display brightness of the baked light at `point` (1 on a map without light data): the
/// lighting half of GetColorForSurface.
fn surface_light(world: &World, point: GVec3) -> f32 {
    let Some(lighting) = world.lighting.as_ref() else {
        return 1.;
    };
    let Some(leaf) = lighting.leaf_at(point) else {
        return 1.;
    };
    let cube = lighting.leaf_ambient(leaf, point);
    let mean = cube.iter().copied().sum::<GVec3>() / 6.;
    mean.max_element().max(0.).powf(1. / 2.2).clamp(0.05, 1.)
}

/// PerformCustomEffects' effect for a surface's game material, if it has one here (`magnitude`
/// carries the light at the hit). Computer sparks and the antlion's impact are not modeled.
fn impact_effect(
    material: &str,
    hit: &RayHit,
    direction: GVec3,
    (at, light): (f64, f32),
) -> Option<crate::projectiles::Effect> {
    use crate::projectiles::EffectKind::{Dust, Flecks, MetalSpark, WoodFlecks};
    let kind = match material {
        "C" | "T" => Flecks,
        "W" => WoodFlecks,
        "D" | "N" => Dust,
        "M" | "V" => MetalSpark,
        _ => return None,
    };
    let reflect = direction - hit.normal * direction.dot(hit.normal) * 2.;
    Some(crate::projectiles::Effect {
        id: 0,
        magnitude: light,
        kind,
        position: hit.position
            + if kind == MetalSpark {
                hit.normal
            } else {
                GVec3::ZERO
            },
        normal: if kind == MetalSpark {
            reflect
        } else {
            hit.normal
        },
        at,
        radius: 0.,
    })
}

impl Impacts {
    /// Whether the 3D skybox of `world`, if it has one, can be searched for what hides the sun:
    /// that of a map loaded without a sun is not.
    pub fn finds_sky(&self, world: &World) -> bool {
        world.background_camera.is_none() || self.sky_index.is_some()
    }

    /// The trees over the map's triangles take as long as the rest, so another core builds them.
    pub fn new(vfs: &Vfs, world: &World) -> Self {
        std::thread::scope(|scope| {
            let indexes = scope.spawn(|| surface_index::SurfaceIndex::of_world(world));
            let mut result = Self::without_indexes(vfs, world);
            (result.world_index, result.sky_index) = indexes
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            result
        })
    }
    fn without_indexes(vfs: &Vfs, world: &World) -> Self {
        let mut properties = BTreeMap::new();
        if let Ok(Some(manifest)) = vfs.read("scripts/surfaceproperties_manifest.txt") {
            if let Ok(entries) = keyvalues::parse(&String::from_utf8_lossy(&manifest)) {
                for file in entries
                    .iter()
                    .flat_map(|e| e.children())
                    .filter(|e| e.key.eq_ignore_ascii_case("file"))
                {
                    if let Some(file) = file.text() {
                        if let Ok(Some(data)) = vfs.read(file) {
                            if let Ok(entries) = keyvalues::parse(&String::from_utf8_lossy(&data)) {
                                for entry in entries {
                                    properties.insert(entry.key.to_lowercase(), entry);
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut result = Self {
            properties,
            // Static props' hulls are VPhysics objects too (World::model_surfaceprops).
            vphysics_props: world
                .model_physics
                .values()
                .map(|s| s.surfaceprop.clone())
                .chain(world.model_surfaceprops.values().cloned())
                .collect(),
            ..Default::default()
        };
        for surface in world
            .surfaces
            .iter()
            .chain(world.brush_models.iter().flat_map(|m| &m.surfaces))
            .chain(world.model_assets.values().flatten())
        {
            result
                .surfaceprops
                .entry(surface.material.clone())
                .or_insert_with(|| {
                    vfs.material_value(&surface.material, "$surfaceprop")
                        .ok()
                        .flatten()
                        .unwrap_or("default".into())
                });
        }
        // Doors, boxes and platforms made of brushes are VPhysics objects too.
        let brushes = world.brush_models.iter().flat_map(|m| &m.surfaces);
        let surfaces = brushes.filter_map(|s| result.surfaceprops.get(&s.material).cloned());
        result.vphysics_props.extend(surfaces.collect::<Vec<_>>());
        let mut materials = decal_materials();
        for material in materials.clone() {
            if let Some(model) = vfs
                .material_value(&material, "$modelmaterial")
                .ok()
                .flatten()
                .map(|m| m.trim().replace('\\', "/").to_lowercase())
            {
                result.model_materials.insert(material, model.clone());
                materials.push(model);
            }
        }
        {
            for material in materials {
                match load_decal(vfs, &material) {
                    Ok(texture) => {
                        result.textures.insert(material, texture);
                    }
                    Err(e) => {
                        result.errors.insert(material, format!("{e:#}"));
                    }
                }
            }
        }
        result
    }
    pub fn required_sound_requests(&self) -> Vec<crate::sounds::SoundRequest> {
        let props = self.vphysics_props.iter().map(String::as_str);
        let bodies_and_props = props.chain([FLESH]).chain(npc::SURFACES);
        self.surfaceprops
            .values()
            .map(String::as_str)
            .flat_map(|p| {
                ["bulletimpact", "stepleft", "stepright"].map(|key| self.property(p, key))
            })
            // PrecachePhysicsSounds covers every surface: props and bodies are hit, and the
            // player stands on props too.
            .chain(bodies_and_props.flat_map(|p| {
                [
                    "impacthard",
                    "impactsoft",
                    "scraperough",
                    "scrapesmooth",
                    "bulletimpact",
                    "stepleft",
                    "stepright",
                ]
                .map(|key| self.property(p, key))
            }))
            .flatten()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(Into::into)
            .collect()
    }
    fn property(&self, name: &str, key: &str) -> Option<String> {
        let mut current = name.to_lowercase();
        for _ in 0..32 {
            let e = self.properties.get(&current)?;
            if let Some(value) = e.get(key).and_then(|e| e.text()) {
                return Some(value.into());
            }
            current = e
                .get("base")
                .and_then(|e| e.text())
                .unwrap_or("default")
                .to_lowercase();
            if current == e.key.to_lowercase() {
                break;
            }
        }
        None
    }
    /// The surface a hit lands on, in the hit entity's local frame, and its surface property.
    /// Err(true) means no receiving face was found near the hit.
    fn locate<'a>(
        &self,
        hit: &RayHit,
        world: &'a World,
        physics: &Physics,
        scene: &Scene,
    ) -> Result<Located<'a>, bool> {
        let (surfaces, origin, rotation, scale): (&[Surface], _, _, _) =
            if let Some(e) = world.entities.get(hit.entity) {
                let state = &scene.states[hit.entity];
                if state.killed {
                    return Err(false);
                }
                let (origin, rotation) = physics
                    .entity_pose(hit.entity)
                    .unwrap_or((state.origin, state.rotation));
                if let Some(model) = e
                    .get("model")
                    .and_then(|s| s.strip_prefix('*'))
                    .and_then(|s| s.parse::<usize>().ok())
                    .and_then(|id| world.brush_models.iter().find(|m| m.id == id))
                {
                    (&model.surfaces[..], origin, rotation, 1.)
                } else if let Some(instance) = world
                    .model_instances
                    .iter()
                    .find(|i| i.entity == Some(hit.entity))
                {
                    let Some(surfaces) = world.model_assets.get(&instance.asset_key()) else {
                        return Err(false);
                    };
                    (&surfaces[..], origin, rotation, instance.scale)
                } else {
                    return Err(false);
                }
            } else {
                (&world.surfaces[..], GVec3::ZERO, glam::Quat::IDENTITY, 1.)
            };
        // Project against the currently rendered skeletal pose. Door idle clips
        // can rotate the panel away from the MDL bind pose used by raw vertices.
        let posed = world
            .model_instances
            .iter()
            .find(|i| i.entity == Some(hit.entity))
            .and_then(|instance| world.rigs.get(&instance.asset_key()))
            .zip(scene.states.get(hit.entity))
            .filter(|(rig, state)| rig.clips.contains_key(&state.animation))
            .map(|(rig, _)| {
                let matrices = scene.actor_matrices(rig, hit.entity);
                surfaces
                    .iter()
                    .map(|surface| {
                        let mut surface = surface.clone();
                        for vertex in &mut surface.vertices {
                            if let Some(weights) = &vertex.skin {
                                vertex.position = modkit_core::animation::skin(
                                    vertex.position,
                                    weights,
                                    &matrices,
                                );
                            }
                        }
                        surface
                    })
                    .collect::<Vec<_>>()
            });
        let surfaces_ref = posed.as_deref().unwrap_or(surfaces);
        let center = rotation.inverse() * (hit.position - origin) / scale;
        let normal = rotation.inverse() * hit.normal;
        let gap = receiver_gap(hit, world, physics, scale);
        let index = (self.world_index.as_ref()).filter(|index| {
            posed.is_none() && std::ptr::eq(surfaces, &world.surfaces[..]) && index.covers(surfaces)
        });
        let located = surface_index::receiver(surfaces_ref, index, center, normal, gap);
        let Some((receiver, center)) = located else {
            return Err(true);
        };
        let prop = self.hit_prop(hit, physics, &receiver.material);
        let face = receiver.lightmap.is_some();
        let surfaces = match posed {
            Some(posed) => std::borrow::Cow::Owned(posed),
            None => std::borrow::Cow::Borrowed(surfaces),
        };
        Ok(Located {
            surfaces,
            indexed: index.is_some(),
            face,
            center,
            normal,
            rotation,
            scale,
            prop,
        })
    }
    /// Surface property under a point (SDK CategorizeGroundSurface reads the ground trace's
    /// surface); None when nothing is within `depth` below.
    pub fn ground_property(
        &self,
        world: &World,
        physics: &Physics,
        scene: &Scene,
        feet: GVec3,
        depth: f32,
    ) -> Option<String> {
        let hit = physics.ground_ray(feet + GVec3::Z * 2., -GVec3::Z, depth + 2.)?;
        // A VPhysics body or a static prop's hull names its own surfaceprop (as `hit_prop`
        // prefers): the drawn face under it need not be searched for.
        if let Some(prop) = physics
            .prop_materials
            .get(&hit.entity)
            .map(String::as_str)
            .or_else(|| physics.static_surfaceprop(&hit))
        {
            return Some(prop.to_owned());
        }
        self.locate(&hit, world, physics, scene)
            .ok()
            .map(|l| l.prop)
    }
    /// Footstep sounds and game material of a surface property.
    pub fn step_surface(&self, prop: &str) -> crate::footsteps::Surface {
        crate::footsteps::Surface {
            step_left: self.property(prop, "stepleft"),
            step_right: self.property(prop, "stepright"),
            material: self
                .property(prop, "gamematerial")
                .and_then(|m| m.chars().next())
                .unwrap_or('C'),
        }
    }
    /// The surfaceprop of one side of a contact: authored body's own, else the face
    /// under the contact point, or an NPC's model.
    fn contact_surface(
        &self,
        surfaceprop: Option<&str>,
        entity: Option<usize>,
        outward: GVec3,
        position: GVec3,
        (world, physics, scene): (&World, &Physics, &Scene),
    ) -> String {
        if let Some(prop) = surfaceprop {
            return prop.to_owned();
        }
        if entity
            .and_then(|id| world.entities.get(id))
            .is_some_and(|e| e.class().starts_with("npc_"))
        {
            let id = entity.unwrap_or(usize::MAX);
            return npc::model_surface(id, world, physics)
                .unwrap_or(FLESH)
                .into();
        }
        let hit = RayHit {
            entity: entity.unwrap_or(usize::MAX),
            position,
            normal: outward,
            hitgroup: 0,
            bone: None,
        };
        self.locate(&hit, world, physics, scene)
            .map(|l| l.prop)
            .unwrap_or_else(|_| "default".into())
    }
    /// The surfaceprop of one side of a collision: the authored body's own, else the
    /// face under the contact (world, brush entities, unauthored props), or an NPC's model.
    fn collision_surface(
        &self,
        collision: &crate::physics::PhysicsCollision,
        side: usize,
        world: &World,
        physics: &Physics,
        scene: &Scene,
    ) -> String {
        let outward = if side == 0 {
            collision.normal
        } else {
            -collision.normal
        };
        self.contact_surface(
            collision.surfaceprops[side].as_deref(),
            collision.entities[side],
            outward,
            collision.position,
            (world, physics, scene),
        )
    }
    /// The game material (surfacedata game.material) of one side of a collision.
    pub fn collision_game_material(
        &self,
        collision: &crate::physics::PhysicsCollision,
        side: usize,
        world: &World,
        physics: &Physics,
        scene: &Scene,
    ) -> char {
        let prop = self.collision_surface(collision, side, world, physics, scene);
        self.property(&prop, "gamematerial")
            .and_then(|m| m.chars().next())
            .unwrap_or('C')
    }
    pub fn add(&mut self, hit: RayHit, world: &World, physics: &Physics, scene: &mut Scene) {
        self.add_along(hit, None, world, physics, scene);
    }
    /// `add` for a shot with a known direction (FX_ImpactTrace keeps the ray: studio
    /// decals on NPCs are shot along it).
    pub fn add_shot(
        &mut self,
        hit: RayHit,
        direction: GVec3,
        world: &World,
        physics: &Physics,
        scene: &mut Scene,
    ) {
        self.add_along(hit, Some(direction), world, physics, scene);
    }
    fn add_along(
        &mut self,
        hit: RayHit,
        direction: Option<GVec3>,
        world: &World,
        physics: &Physics,
        scene: &mut Scene,
    ) {
        if world
            .entities
            .get(hit.entity)
            .is_some_and(|e| e.class().starts_with("npc_"))
        {
            self.add_on_npc(&hit, direction, world, physics, scene);
            return;
        }
        // One surface search per shot: it names the surfaceprop and places the decal.
        let located = self.locate(&hit, world, physics, scene);
        let Some(prop) = self.located_prop(&located, &hit, physics) else {
            return;
        };
        // Bullets and the player's crowbar alike (SDK PlayImpactSound).
        if let Some(sound) = self.property(&prop, "bulletimpact") {
            scene.sounds.push(crate::sounds::SoundRequest {
                origin: Some(hit.position),
                ..sound.into()
            });
        }
        let game_material = self.property(&prop, "gamematerial");
        let game_material = game_material.as_deref().unwrap_or("C");
        let at = (
            scene.time,
            surface_light(world, hit.position + hit.normal * 2.),
        );
        scene
            .impact_effects
            .extend(direction.and_then(|d| impact_effect(game_material, &hit, d, at)));
        let family = match game_material {
            "M" | "V" | "G" => "metal",
            "W" => "wood",
            "Y" => "glass",
            "N" => "sand",
            _ => "concrete",
        };
        // A family has four or five holes.
        let material = npc::bullet_hole(family, self.pick(4 * 5));
        // AddDecalToStaticProp: a static prop takes the decal on its drawn mesh along the shot,
        // also where the shot's own line passes the mesh and only a part of the mark reaches it.
        let moved = direction.and_then(|d| {
            let mark = (d, self.textures.get(&material).map_or(0., Texture::radius));
            let prop = physics.static_prop_index(&hit)?;
            crate::static_prop_decals::on_mesh(world, prop, &hit, mark)
        });
        let direction = direction.unwrap_or(-hit.normal);
        match (moved, located) {
            (Some(moved), _) => {
                self.add_decal_along(moved, direction, &material, (world, physics, scene));
            }
            (None, Ok(located)) => self.place_decal(&hit, direction, &material, world, located),
            (None, Err(unclippable)) => self.unclippable += usize::from(unclippable),
        }
    }
    /// A trace reports its collision model's surfaceprop: a VPhysics prop's .phy solid (the gas
    /// can's "metal") or a static prop's hull, else the receiving texture's.
    fn hit_prop(&self, hit: &RayHit, physics: &Physics, material: &str) -> String {
        physics
            .prop_materials
            .get(&hit.entity)
            .map(String::as_str)
            .or_else(|| physics.static_surfaceprop(hit))
            .or_else(|| self.surfaceprops.get(material).map(String::as_str))
            .unwrap_or("default")
            .to_owned()
    }
    /// The surfaceprop of a located hit; None (counted) when it could not be located.
    fn located_prop(
        &mut self,
        located: &Result<Located, bool>,
        hit: &RayHit,
        physics: &Physics,
    ) -> Option<String> {
        match located {
            Ok(located) => Some(located.prop.clone()),
            // A static prop's hull names its surface even where its drawn mesh is out of
            // reach: the sound and particles play, and add_decal counts the decal it cannot
            // place.
            Err(unclippable) => match physics.static_surfaceprop(hit) {
                Some(prop) => Some(prop.to_owned()),
                None => {
                    self.unclippable += usize::from(*unclippable);
                    None
                }
            },
        }
    }
    /// Queue a studio decal on an NPC: the world decal's size, drawn with its
    /// `$modelmaterial`, along the shot (else the reversed hit normal).
    fn add_studio_decal(&mut self, hit: &RayHit, decal: &str, direction: Option<GVec3>) {
        let Some(texture) = self.textures.get(decal) else {
            return;
        };
        let radius = texture.radius();
        let material = self
            .model_materials
            .get(decal)
            .filter(|m| self.textures.contains_key(*m))
            .cloned()
            .unwrap_or_else(|| decal.to_string());
        if self.studio_requests.len() >= 64 {
            self.studio_requests.remove(0);
        }
        self.studio_requests.push(StudioDecal {
            id: self.studio_created,
            entity: hit.entity,
            position: hit.position,
            direction: direction
                .map(GVec3::normalize_or_zero)
                .filter(|d| *d != GVec3::ZERO)
                .unwrap_or(-hit.normal),
            material,
            radius,
        });
        self.studio_created += 1;
    }
    /// UTIL_BloodDecalTrace for a TraceBleed hit: a Blood (red) or YellowBlood decal.
    pub fn add_blood(
        &mut self,
        mark: crate::gameplay::BloodMark,
        world: &World,
        physics: &Physics,
        scene: &Scene,
    ) {
        let group = match mark.color {
            crate::gameplay::BloodColor::Red => &groups::BLOOD,
            crate::gameplay::BloodColor::Yellow => &groups::YELLOW_BLOOD,
        };
        let material = group[self.pick(group.len())];
        self.add_decal_along(mark.hit, mark.direction, material, (world, physics, scene));
    }
    /// UTIL_DecalTrace: project a loaded decal material onto the surface a trace hit;
    /// NPCs get a studio decal request.
    pub fn add_decal(
        &mut self,
        hit: RayHit,
        material: &str,
        world: &World,
        physics: &Physics,
        scene: &Scene,
    ) {
        self.add_decal_along(hit, -hit.normal, material, (world, physics, scene));
    }
    /// Variant of [`Self::add_decal`] preserving the trace `direction` for static-prop
    /// mesh snapping and studio-style projection across curved/sloped facets.
    pub fn add_decal_along(
        &mut self,
        hit: RayHit,
        direction: GVec3,
        material: &str,
        (world, physics, scene): (&World, &Physics, &Scene),
    ) {
        if world
            .entities
            .get(hit.entity)
            .is_some_and(|e| e.class().starts_with("npc_"))
        {
            self.add_studio_decal(&hit, material, Some(direction));
            return;
        }
        if let Some(prop_index) = physics.static_prop_index(&hit) {
            if self.add_static_prop_decal(prop_index, &hit, direction, material, world) {
                return;
            }
        }
        match self.locate(&hit, world, physics, scene) {
            Ok(located) => self.place_decal(&hit, direction, material, world, located),
            Err(unclippable) => self.unclippable += usize::from(unclippable),
        }
    }
    /// A decal of `material` on the surfaces [`Self::locate`] found for `hit`; a model takes it
    /// along `direction`.
    fn place_decal(
        &mut self,
        hit: &RayHit,
        direction: GVec3,
        material: &str,
        world: &World,
        located: Located,
    ) {
        let Located {
            surfaces,
            indexed,
            face,
            center,
            normal,
            rotation,
            scale,
            ..
        } = located;
        let surfaces = &surfaces[..];
        let index = self.world_index.as_ref().filter(|_| indexed);
        let Some(texture) = self.textures.get(material) else {
            return;
        };
        // LightmappedGeneric decals multiply by the lightmap of the surface beneath
        // (DecalBaseTimesLightmapAlphaBlend): sample it at the hit; the leaf ambient
        // cube stands in where the surface has no lightmap (models).
        let tint = if texture.translucent {
            surface_index::lightmap_light(world, surfaces, index, center, normal)
                .or_else(|| {
                    world.lighting.as_ref().map(|lighting| {
                        let n = normal.normalize_or_zero();
                        lighting
                            .state_at(hit.position + n)
                            .vertex_light(hit.position, n, false)
                    })
                })
                .map_or([1.; 3], |light| light.to_array())
        } else {
            [1.; 3]
        };
        let radius = texture.radius() / scale;
        let near = |reach| surface_index::around(surfaces, index, center, reach);
        let mut faces = overlap::Faces::default();
        let vertices = if face {
            let near = near(decals::faces_reach(radius));
            faces.project(surfaces, near, center, normal, radius)
        } else {
            let near = near(modkit_core::studio_decals::reach(radius));
            let shot = (center, rotation, direction, radius);
            crate::static_prop_decals::on_model(surfaces, near, shot)
        };
        if vertices.is_empty() {
            self.unclippable += 1;
            return;
        }
        faces.replace(&mut self.marks, hit.entity);
        if self.marks.len() >= 256 {
            self.marks.remove(0);
        }
        self.marks.push(Mark {
            id: self.created,
            vertices,
            faces,
            material: material.into(),
            entity: hit.entity,
            scale,
            tint,
        });
        self.created += 1;
    }
}

/// A decal material's texture. Retail decals_subrect.txt names "Subrect" materials
/// ($Material atlas, $Pos/$Size in the atlas's full-size texels, own $decalscale); the
/// atlas region is cut from the decoded (possibly reduced) mip.
fn load_decal(vfs: &Vfs, material: &str) -> anyhow::Result<Texture> {
    use anyhow::Context;
    let value = |m: &str, key: &str| vfs.material_value(m, key).ok().flatten();
    let decal_scale = |m: &str| value(m, "$decalscale").and_then(|s| s.trim().parse::<f32>().ok());
    let Some(atlas) = value(material, "$Material") else {
        let sprite = crate::projectile_visuals::load_sprite(vfs, material)?;
        return Ok(Texture {
            image: sprite.image,
            scale: decal_scale(material).unwrap_or(1.),
            translucent: alpha_blended(vfs, material),
        });
    };
    let scale = decal_scale(material)
        .or_else(|| decal_scale(&atlas))
        .unwrap_or(1.);
    let pair = |key: &str| -> anyhow::Result<[usize; 2]> {
        let text = value(material, key).with_context(|| format!("subrect {key} missing"))?;
        let v: Vec<usize> = text
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<_, _>>()
            .with_context(|| format!("subrect {key} {text}"))?;
        anyhow::ensure!(v.len() == 2, "subrect {key} {text}");
        Ok([v[0], v[1]])
    };
    let (pos, size) = (pair("$Pos")?, pair("$Size")?);
    let base = vfs
        .base_texture(&atlas)?
        .context("subrect atlas base texture missing")?;
    let data = vfs
        .read(&format!("materials/{}.vtf", base.trim_end_matches(".vtf")))?
        .context("subrect atlas texture missing")?;
    // VTF header: full-size width/height at bytes 16/18.
    let full = usize::from(u16::from_le_bytes([
        *data.get(16).context("short VTF")?,
        *data.get(17).context("short VTF")?,
    ]));
    let sprite = crate::projectile_visuals::load_sprite(vfs, &atlas)?;
    let atlas_image = &sprite.image;
    let (w, h) = (
        usize::from(atlas_image.width),
        usize::from(atlas_image.height),
    );
    let ratio = w as f32 / full.max(1) as f32;
    let [x0, y0] = pos.map(|v| (v as f32 * ratio) as usize);
    let [cw, ch] = size.map(|v| ((v as f32 * ratio) as usize).max(1));
    anyhow::ensure!(x0 + cw <= w && y0 + ch <= h, "subrect outside its atlas");
    let mut rgba = Vec::with_capacity(cw * ch * 4);
    for y in y0..y0 + ch {
        rgba.extend_from_slice(&atlas_image.rgba[(y * w + x0) * 4..(y * w + x0 + cw) * 4]);
    }
    Ok(Texture {
        // The decal's world size follows the full-size subrect: scale the width the
        // projection reads back up to full-size texels.
        scale: scale * size[0] as f32 / cw as f32,
        image: Arc::new(vtf::Image {
            width: u16::try_from(cw)?,
            height: u16::try_from(ch)?,
            rgba,
            format: atlas_image.format,
            translucent: atlas_image.translucent,
            mips: Vec::new(),
        }),
        translucent: alpha_blended(vfs, &atlas),
    })
}
/// Whether a decal material alpha-blends: `$translucent` on any shader but DecalModulate,
/// whose mod2x blend (DST_COLOR, SRC_COLOR) ignores it. Retail blood (decals/blood1,
/// decals/flesh/blood1, the decals_mod2x atlas) is DecalModulate with `$translucent 1`.
fn alpha_blended(vfs: &Vfs, material: &str) -> bool {
    let translucent = vfs
        .material_value(material, "$translucent")
        .ok()
        .flatten()
        .is_some_and(|v| v.trim() == "1");
    translucent
        && !material_shader(vfs, material).is_some_and(|s| s.eq_ignore_ascii_case("DecalModulate"))
}
/// A VMT's shader (its root key), through `patch` includes.
fn material_shader(vfs: &Vfs, material: &str) -> Option<String> {
    let mut material = material.to_owned();
    for _ in 0..8 {
        let path = format!(
            "materials/{}.vmt",
            material
                .trim_end_matches(".vmt")
                .trim_start_matches("materials/")
        );
        let data = vfs.read(&path).ok().flatten()?;
        let root = keyvalues::parse(&String::from_utf8_lossy(&data))
            .ok()?
            .into_iter()
            .next()?;
        if !root.key.eq_ignore_ascii_case("patch") {
            return Some(root.key);
        }
        material = root.get("include")?.text()?.to_owned();
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    fn flat_world() -> World {
        World {
            surfaces: vec![Surface {
                flex_source: None,
                background: false,
                material: "wall".into(),
                lightmap: None,
                vertices: [
                    GVec3::new(-10., -10., 0.),
                    GVec3::new(10., -10., 0.),
                    GVec3::new(0., 10., 0.),
                ]
                .into_iter()
                .map(|position| modkit_core::Vertex {
                    normal: Default::default(),
                    position,
                    uv: glam::Vec2::ZERO,
                    color: [255; 4],
                    light_uv: glam::Vec2::ZERO,
                    skin: None,
                })
                .collect(),
                indices: vec![0, 1, 2],
            }],
            ..Default::default()
        }
    }
    /// A static prop whose hull's top lies 2 units above its drawn triangle (z = 0) and reaches
    /// past its edges.
    fn bench_world() -> World {
        let mut world = flat_world();
        let key = "bench.mdl#0".to_owned();
        let corners = [-12f32, 12.];
        let vertices = corners
            .iter()
            .flat_map(|&x| {
                corners
                    .iter()
                    .flat_map(move |&y| [GVec3::new(x, y, -6.), GVec3::new(x, y, 2.)])
            })
            .collect();
        world.model_collision.insert(
            key.clone(),
            vec![modkit_core::ConvexPiece {
                vertices,
                indices: Vec::new(),
            }],
        );
        world
            .model_surfaceprops
            .insert(key.clone(), "wood_crate".into());
        world.model_assets.insert(key, world.surfaces.clone());
        world.model_instances.push(modkit_core::ModelInstance {
            background: false,
            model: "bench.mdl".into(),
            origin: GVec3::ZERO,
            angles: GVec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "static_prop".into(),
            solid: true,
            solid_mode: Some(6),
            entity: None,
            look: String::new(),
        });
        world
    }
    #[test]
    fn bounded_marks_keep_unique_ids_and_surface_clipping_without_file_access() {
        let world = flat_world();
        let physics = Physics::new(&world);
        let mut scene = Scene::new(&world);
        let mut impacts = Impacts::default();
        let image = Arc::new(vtf::Image {
            width: 16,
            height: 16,
            rgba: vec![128; 16 * 16 * 4],
            format: 0,
            translucent: false,
            mips: Vec::new(),
        });
        for i in 1..=5 {
            impacts.textures.insert(
                format!("decals/concrete/shot{i}"),
                Texture {
                    image: image.clone(),
                    scale: 0.1,
                    translucent: false,
                },
            );
        }
        for _ in 0..257 {
            impacts.add(
                RayHit {
                    entity: usize::MAX,
                    position: GVec3::ZERO,
                    normal: GVec3::Z,
                    hitgroup: 0,
                    bone: None,
                },
                &world,
                &physics,
                &mut scene,
            );
        }
        assert_eq!(impacts.created, 257);
        assert_eq!(impacts.marks.len(), 256);
        assert_eq!(impacts.marks.first().unwrap().id, 1);
        assert_eq!(impacts.marks.last().unwrap().id, 256);
        assert!(impacts
            .marks
            .iter()
            .flat_map(|m| &m.vertices)
            .all(|v| (v.position.z - 0.06).abs() < 1e-6
                && v.uv.cmpge(glam::Vec2::splat(-1e-5)).all()
                && v.uv.cmple(glam::Vec2::splat(1.00001)).all()));
        impacts.add(
            RayHit {
                entity: usize::MAX,
                position: GVec3::Z * 10.,
                normal: GVec3::Z,
                hitgroup: 0,
                bone: None,
            },
            &world,
            &physics,
            &mut scene,
        );
        assert_eq!(impacts.created, 257);
        assert_eq!(impacts.unclippable, 1);
    }
    /// A shot through the hull just beside the drawn mesh: the mark's part that reaches the mesh
    /// is there, and none where the whole mark lies beside it.
    #[test]
    fn a_shot_past_the_edge_of_a_static_prop_still_marks_it() {
        let world = bench_world();
        let physics = Physics::new(&world);
        let mut scene = Scene::new(&world);
        let mut impacts = Impacts::default();
        let image = Arc::new(vtf::Image {
            width: 16,
            height: 16,
            rgba: vec![128; 16 * 16 * 4],
            format: 0,
            translucent: false,
            mips: Vec::new(),
        });
        for i in 1..=5 {
            let texture = Texture {
                image: image.clone(),
                scale: 0.25,
                translucent: false,
            };
            (impacts.textures).insert(format!("decals/concrete/shot{i}"), texture);
        }
        for (at, made) in [((0., -11.), 1), ((11., 11.), 1)] {
            let from = GVec3::new(at.0, at.1, 20.);
            let hit = physics.impact_ray(from, -GVec3::Z, 40.).expect("hull hit");
            impacts.add_shot(hit, -GVec3::Z, &world, &physics, &mut scene);
            assert_eq!(impacts.created, made, "{at:?}");
        }
        assert_eq!(impacts.unclippable, 1);
        let mark = &impacts.marks[0].vertices;
        assert!(mark
            .iter()
            .all(|v| (-10.001..=-8.999).contains(&v.position.y)));
    }
    /// A static prop's VPhysics hull can sit off its drawn mesh (a bench's curved back, a
    /// tree's trunk): the hit still names the hull's .phy surfaceprop, and the drawn face
    /// within STATIC_PROP_GAP receives it.
    #[test]
    fn static_prop_hull_hits_keep_their_surfaceprop_and_reach_the_mesh() {
        let world = bench_world();
        let physics = Physics::new(&world);
        let hit = physics
            .impact_ray(GVec3::Z * 20., -GVec3::Z, 40.)
            .expect("hull hit");
        assert_eq!(hit.entity, usize::MAX);
        assert!((hit.position.z - 2.).abs() < 0.05, "{:?}", hit.position);
        assert_eq!(physics.static_surfaceprop(&hit), Some("wood_crate"));
        let scene = Scene::new(&world);
        let mut impacts = Impacts::default();
        let located = impacts.locate(&hit, &world, &physics, &scene);
        assert_eq!(
            impacts.located_prop(&located, &hit, &physics).as_deref(),
            Some("wood_crate")
        );
        assert_eq!(impacts.unclippable, 0);
        // Standing on the hull names its surfaceprop too, also past the drawn triangle's
        // corner (11, 11), where no face under the hull receives anything.
        for feet in [GVec3::new(0., 0., 2.), GVec3::new(11., 11., 2.)] {
            assert_eq!(
                impacts
                    .ground_property(&world, &physics, &scene, feet, 4.)
                    .as_deref(),
                Some("wood_crate"),
                "{feet}"
            );
        }
    }
    #[test]
    fn collision_offset_snaps_only_to_nearest_bounded_visible_receiver() {
        let mut world = flat_world();
        let mut far = world.surfaces[0].clone();
        for v in &mut far.vertices {
            v.position.z = -1.;
        }
        world.surfaces.insert(0, far);
        let (surface, center) =
            surface_index::receiver(&world.surfaces, None, GVec3::Z, GVec3::Z, 1.5).unwrap();
        assert_eq!(surface.vertices[0].position.z, 0.);
        assert_eq!(center, GVec3::ZERO);
        assert!(
            surface_index::receiver(&world.surfaces, None, GVec3::Z * 2., GVec3::Z, 1.5).is_none()
        );
        assert!(surface_index::receiver(
            &world.surfaces,
            None,
            GVec3::new(100., 0., 1.),
            GVec3::Z,
            1.5
        )
        .is_none());
        assert!(surface_index::receiver(&world.surfaces, None, GVec3::Z, GVec3::Z, 0.).is_none());
    }
    #[test]
    #[ignore = "requires owned installed HL2"]
    fn owned_marks_use_preloaded_textures_and_surface_sounds() {
        let vfs = Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        let data = vfs.read("maps/d1_trainstation_02.bsp").unwrap().unwrap();
        let world = source_assets::bsp::Bsp::parse(&data)
            .unwrap()
            .world("d1_trainstation_02")
            .unwrap();
        let mut impacts = Impacts::new(&vfs, &world);
        // 24 bullet decals (four of them in sand), bug bait splash, Flesh(5+5), beersplashmodel, Blood/YellowBlood(12+12),
        // ManhackCut(3+3), Scorch(2+2), SmallScorch(3+3) = 116 decals.
        assert_eq!(impacts.textures.len(), 116, "{:?}", impacts.errors);
        let scorch = &impacts.textures["decals/scorch1_subrect"];
        assert!((f32::from(scorch.image.width) * scorch.scale - 128.0).abs() < 1e-3);
        assert!(scorch.translucent);
        let smscorch = &impacts.textures["decals/smscorch1_subrect"];
        assert!((f32::from(smscorch.image.width) * smscorch.scale - 32.0).abs() < 1e-3);
        assert!(smscorch.translucent);
        assert!(impacts.textures.contains_key("decals/manhackcut3_subrect"));
        assert!(impacts.textures.contains_key("decals/blood1_subrect"));
        assert!(impacts.textures.contains_key("decals/yblood6_subrect"));
        assert!(impacts.textures.contains_key("decals/flesh/blood1"));
        assert!(impacts.textures.contains_key("decals/beersplashmodel"));
        assert!(impacts.textures[crate::weapon_bugbait::SPLAT_DECAL].translucent);
        assert!(!impacts.textures["decals/concrete/shot1"].translucent);
        // Blood is DecalModulate with $translucent 1: mod2x, not alpha-blended (the alpha
        // blend drew the mod2x texture's light edges as a white rim).
        for blood in [
            "decals/blood1_subrect",
            "decals/flesh/blood1_subrect",
            "decals/flesh/blood1",
            "decals/yblood1_subrect",
        ] {
            assert!(!impacts.textures[blood].translucent, "{blood}");
        }
        assert_eq!(impacts.errors.len(), 0);
        assert!(impacts.textures.contains_key("decals/sand/shot4_subrect"));
        let sounds = impacts.required_sound_requests();
        for cue in ["Flesh.ImpactHard", "Flesh.ImpactSoft"] {
            assert!(sounds.iter().any(|s| s.name == cue), "{cue}");
        }
        drop(vfs);
        let surface = world
            .surfaces
            .iter()
            .find(|s| !s.background && s.indices.len() >= 3)
            .unwrap();
        let p = [0, 1, 2].map(|i| surface.vertices[surface.indices[i] as usize].position);
        let center = (p[0] + p[1] + p[2]) / 3.;
        let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        impacts.add(
            RayHit {
                entity: usize::MAX,
                position: center,
                normal,
                hitgroup: 0,
                bone: None,
            },
            &world,
            &physics,
            &mut scene,
        );
        assert_eq!(impacts.created, 1);
        assert!(!impacts.marks[0].vertices.is_empty());
        assert_eq!(scene.sounds.len(), 1);
    }
    #[test]
    #[ignore = "requires owned installed HL2"]
    fn owned_door_collision_hit_attaches_to_rendered_leaf() {
        let mut vfs = Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        let data = vfs.read("maps/d1_trainstation_02.bsp").unwrap().unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
        vfs.mount_pak(bsp.lump(40)).unwrap();
        let mut world = bsp.world("d1_trainstation_02").unwrap();
        source_assets::models::append_models(&mut world, &vfs);
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        for (id, state) in scene.states.iter().enumerate() {
            physics.set_entity(
                id,
                state.origin,
                state.rotation,
                !state.killed && state.visible,
            );
        }
        physics.refresh_queries();
        let hit = physics
            .impact_ray(GVec3::new(-3260., -2024., 128.), GVec3::X, 100.)
            .unwrap();
        let mut impacts = Impacts::new(&vfs, &world);
        impacts.add(hit, &world, &physics, &mut scene);
        assert_eq!(impacts.created, 1);
        assert_eq!(impacts.marks[0].entity, hit.entity);
    }

    #[test]
    fn static_prop_scorch_uses_modelmaterial_and_tags_collider() {
        let mut world = flat_world();
        world.model_assets.insert(
            "slide.mdl#0".into(),
            vec![Surface {
                background: false,
                material: "metal".into(),
                vertices: [
                    GVec3::new(0., -32., 0.),
                    GVec3::new(0., -32., 64.),
                    GVec3::new(32., 32., 64.),
                    GVec3::new(32., 32., 0.),
                ]
                .into_iter()
                .map(|position| modkit_core::Vertex {
                    position,
                    uv: Default::default(),
                    color: [255; 4],
                    light_uv: Default::default(),
                    skin: None,
                    normal: GVec3::new(-0.8944, 0.4472, 0.),
                })
                .collect(),
                indices: vec![0, 1, 2, 0, 2, 3],
                lightmap: None,
                flex_source: None,
            }],
        );
        world.model_instances.push(modkit_core::ModelInstance {
            background: false,
            model: "slide.mdl".into(),
            origin: GVec3::ZERO,
            angles: GVec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "static_prop".into(),
            solid: true,
            solid_mode: Some(0),
            entity: None,
            look: String::new(),
        });
        let physics = Physics::new(&world);
        let hit = physics
            .impact_ray(GVec3::new(-20., 0., 32.), GVec3::X, 60.)
            .expect("static prop collider hit");
        assert_eq!(physics.static_prop_index(&hit), Some(0));

        let mut impacts = Impacts::default();
        impacts.textures.insert(
            "decals/scorch1_subrect".into(),
            Texture {
                image: Arc::new(source_assets::vtf::Image {
                    width: 64,
                    height: 64,
                    rgba: vec![255; 64 * 64 * 4],
                    format: 0,
                    translucent: false,
                    mips: Vec::new(),
                }),
                scale: 1.,
                translucent: false,
            },
        );
        impacts.textures.insert(
            "decals/scorch1model".into(),
            Texture {
                image: Arc::new(source_assets::vtf::Image {
                    width: 64,
                    height: 64,
                    rgba: vec![255; 64 * 64 * 4],
                    format: 0,
                    translucent: false,
                    mips: Vec::new(),
                }),
                scale: 1.,
                translucent: false,
            },
        );
        impacts.model_materials.insert(
            "decals/scorch1_subrect".into(),
            "decals/scorch1model".into(),
        );

        let scene = Scene::new(&world);
        impacts.add_decal_along(
            hit,
            GVec3::X,
            "decals/scorch1_subrect",
            (&world, &physics, &scene),
        );
        assert_eq!(impacts.created, 1);
        assert_eq!(impacts.marks[0].entity, usize::MAX);
        assert_eq!(impacts.marks[0].material, "decals/scorch1model");
        assert!(!impacts.marks[0].vertices.is_empty());
    }

    #[test]
    #[ignore = "requires owned installed HL2"]
    fn owned_trainstation_02_slide_receives_explosion_scorch() {
        let mut vfs = Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        let data = vfs.read("maps/d1_trainstation_02.bsp").unwrap().unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
        vfs.mount_pak(bsp.lump(40)).unwrap();
        let mut world = bsp.world("d1_trainstation_02").unwrap();
        source_assets::models::append_models(&mut world, &vfs);
        let slide = world
            .model_instances
            .iter()
            .position(|i| {
                i.kind == "static_prop" && i.model.to_lowercase().contains("playgroundslide")
            })
            .expect("playgroundslide static prop");
        let inst = &world.model_instances[slide];
        let rot = crate::physics::angles(inst.angles);
        let to_world = |p: GVec3| inst.origin + rot * (p * inst.scale);
        let surface = &world.model_assets[&inst.asset_key()][0];
        let (face_center, face_normal) = surface
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|tri| {
                let [a, b, c] =
                    [0, 1, 2].map(|i| to_world(surface.vertices[tri[i] as usize].position));
                let vn = rot * surface.vertices[tri[0] as usize].normal;
                (vn.z > 0.3 && (a - b).length_squared() > 4.)
                    .then(|| ((a + b + c) / 3., vn.normalize()))
            })
            .max_by(|a, b| a.0.z.total_cmp(&b.0.z))
            .expect("upper sloped triangle on slide");
        let physics = Physics::new(&world);
        let dir = -face_normal;
        let start = face_center + face_normal * 40.;
        let hit = physics.impact_ray(start, dir, 120.).unwrap_or_else(|| {
            panic!(
                "hit playground slide: start={start:?} dir={dir:?} has_phy={}",
                world.model_physics.contains_key(&inst.asset_key())
            )
        });
        assert_eq!(physics.static_prop_index(&hit), Some(slide));
        let mut impacts = Impacts::new(&vfs, &world);
        let scene = Scene::new(&world);
        impacts.add_decal_along(
            hit,
            dir,
            "decals/scorch1_subrect",
            (&world, &physics, &scene),
        );
        assert_eq!(impacts.created, 1);
        assert!(!impacts.marks.is_empty());
        assert!(!impacts.marks[0].vertices.is_empty());
        if let Some(carousel) = world.model_instances.iter().position(|i| {
            i.kind == "static_prop" && i.model.to_lowercase().contains("merry")
                || i.kind == "static_prop" && i.model.to_lowercase().contains("carousel")
        }) {
            let cinst = &world.model_instances[carousel];
            let crot = crate::physics::angles(cinst.angles);
            let cworld = |p: GVec3| cinst.origin + crot * (p * cinst.scale);
            let csurf = &world.model_assets[&cinst.asset_key()][0];
            let (cc, cn) = csurf
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .filter_map(|tri| {
                    let [a, b, c] =
                        [0, 1, 2].map(|i| cworld(csurf.vertices[tri[i] as usize].position));
                    let vn = (crot * csurf.vertices[tri[0] as usize].normal).normalize_or_zero();
                    (vn.length_squared() > 0.5 && (a - b).length_squared() > 4.)
                        .then(|| ((a + b + c) / 3., vn))
                })
                .max_by(|a, b| a.0.z.total_cmp(&b.0.z))
                .expect("triangle on carousel");
            if let Some(chit) = physics.impact_ray(cc + cn * 40., -cn, 120.) {
                if physics.static_prop_index(&chit) == Some(carousel) {
                    impacts.add_decal_along(
                        chit,
                        -cn,
                        "decals/scorch1_subrect",
                        (&world, &physics, &scene),
                    );
                    assert_eq!(impacts.created, 2);
                }
            }
        }
    }
}
