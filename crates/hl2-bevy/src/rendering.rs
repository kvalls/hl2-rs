//! Baked-lightmap material, independent of Bevy's PBR lighting model.
use crate::{
    Status,
    assets::{LoadedMap, MaterialData},
    source_to_bevy,
};
use bevy::{
    asset::RenderAssetUsages,
    mesh::Indices,
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, PrimitiveTopology},
};
use hl2_ui::extensions::RenderBudget;
use modkit_core::Surface;

pub(crate) mod actor_poses;
mod animated;
pub use animated::{AnimatedMesh, present_entities};
pub(crate) mod breakable_surf;
mod brush_draws;
pub(crate) use brush_draws::{BakedLight, brush_model, build_brush_draws, refresh_brush_draws};
mod draw_material;
mod world_materials;
pub(crate) use world_materials::WorldMaterials;
mod cpu_skin;
pub(crate) mod cubemaps;
pub(crate) mod detail_props;
pub(crate) mod drawing;
pub(crate) mod face_flex;
pub(crate) mod face_split;
pub(crate) mod world_cells;
mod world_edits;
pub use face_flex::FlexModels;
pub(crate) use world_edits::refresh_world_draws;
mod lighting;
pub(crate) use lighting::ModelLit;
pub use lighting::{present_lighting, present_ragdoll_fades, present_render_colors};
mod lightstyles;
pub use lightstyles::{LightmapPages, LightmapWritesPlugin, apply_lightstyles};
pub(crate) mod lod;
mod map_draw;
mod map_geometry;
mod material;
pub use material::MaterialKey;
mod mesh_build;
pub(crate) mod model_cache;
mod model_lighting;
pub use model_lighting::ModelLighting;
mod npc_weapon_draws;
mod placement;
pub(crate) use placement::draw_hidden;
pub(crate) mod portal_windows;
mod retune;
pub(crate) use portal_windows::present_portal_windows;
pub(crate) use retune::retune_draws;
pub(crate) mod render_fx;
pub(crate) use render_fx::present_render_fx;
mod render_color;
pub(crate) use render_color::adopt_render_colors;
pub(crate) mod gamma_layer;
pub(crate) mod main_pass;
pub(crate) mod ropes;
pub(crate) mod runtime;
pub(crate) mod runtime_prebuilt;
pub(crate) mod shader_variants;
pub(crate) mod simple_pass;
pub(crate) mod switches;
pub mod variant_warmup;
pub(crate) mod water;
mod weapons;
use map_draw::{MapDrawContext, insert_map_draw_components};
pub(crate) use map_geometry::MapGeometry;
pub(crate) use material::{
    alpha_mode, black_cube, fallback_bump_array, fallback_images, gpu_image_filtered, image,
    make_material, sampler_descriptor, texture_image,
};
pub use model_cache::ModelCache;
use model_cache::strip_pixels;
pub use runtime::{
    apply_skybox_layers, despawn_killed_runtime_draws, spawn_runtime_draws, swap_runtime_bodies,
};
pub use weapons::{WeaponMesh, present_weapons, sync_viewmodel_camera};
pub(crate) use weapons::{WeaponSkin, viewmodel_sample};

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(MaterialKey)]
pub struct SourceMaterial {
    #[uniform(0)]
    pub(crate) tint: Vec4,
    // x = alpha cutoff, y = ignore base alpha, z = output (1 additive, 2 mod2x), w = second slot
    // (1 iris, 2 WorldVertexTransition base by vertex alpha, 3 glass masks, -1/-2 camera, -3 two-texture, 0 none).
    #[uniform(0)]
    pub(crate) parameters: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub(crate) base: Handle<Image>,
    #[texture(4)]
    #[sampler(5)]
    pub(crate) lightmap: Handle<Image>,
    /// Directional RNM lightmap sub-pages 1..=3 (`texture_2d_array`), sharing `lightmap_sampler`.
    #[texture(17, dimension = "2d_array")]
    pub(crate) lightmap_bump: Handle<Image>,
    #[texture(6)]
    #[sampler(7)]
    pub(crate) iris: Handle<Image>,
    #[texture(8)]
    #[sampler(9)]
    pub(crate) detail: Handle<Image>,
    #[uniform(0)]
    pub(crate) secondary_uv: Mat3,
    #[uniform(0)]
    pub(crate) lighting: ModelLighting,
    /// LightmappedGeneric $envmap; a black fallback cube when absent.
    #[texture(10, dimension = "cube")]
    #[sampler(11)]
    pub(crate) envmap: Handle<Image>,
    /// xyz = $envmaptint, w = 1 when an envmap is bound.
    #[uniform(0)]
    pub(crate) envmap_tint: Vec4,
    /// xyz = $envmapcontrast, w = $fresnelreflection.
    #[uniform(0)]
    pub(crate) envmap_contrast: Vec4,
    /// xyz = $envmapsaturation, w = mask flags: 1 = 1 - base alpha
    /// ($basealphaenvmapmask), 2 = mask RGB ($envmapmask), 4 = mask alpha
    /// ($normalmapalphaenvmapmask on the $bumpmap), 8 = the mask texture is the $bumpmap
    /// and its normals perturb the reflection.
    #[uniform(0)]
    pub(crate) envmap_saturation: Vec4,
    /// The envmap mask texture; white when absent.
    #[texture(15)]
    #[sampler(16)]
    pub(crate) envmap_mask: Handle<Image>,
    /// xyz = $selfillumtint, w = where the self-illum mask comes from: 0 none, 1 base alpha,
    /// 2 the `aux` texture ($selfillummask), 3 the envmap mask's alpha × 8.
    #[uniform(0)]
    pub(crate) self_illum: Vec4,
    /// Models: the self-illum Fresnel ramp's scale, bias, exponent and brightness (w 0: none).
    /// WorldVertexTransition: x 1 when `aux` ($blendmodulatetexture) reshapes the blend.
    /// y selects paired normals (1 XYZ, 2 self-shadowed bump weights).
    #[uniform(0)]
    pub(crate) aux_params: Vec4,
    /// `$selfillummask` or `$blendmodulatetexture`; white when absent.
    #[texture(12)]
    #[sampler(13)]
    pub(crate) aux: Handle<Image>,
    /// Linear terrain normal, using the primary normal sampler.
    #[texture(14)]
    pub(crate) bump2: Handle<Image>,
    /// The flashlight's projected texture (one handle shared by every material).
    #[texture(18)]
    #[sampler(19)]
    pub(crate) flashlight: Handle<Image>,
    #[uniform(0)]
    pub(crate) viewmodel_flashlight: crate::flashlight::ViewmodelLight,
    /// `material_slots`: x material slot, y 1 when it holds the tint colour, z lighting slot (-1 none),
    /// w 1 when detached from a shared lit material for per-draw fade or render color.
    #[uniform(0)]
    pub(crate) dynamic: Vec4,
    /// `$detail`: xy = scale, z = blend factor, w = 0 (off) else `1.0 + blend_mode`.
    #[uniform(0)]
    pub(crate) detail_params: Vec4,
    /// `$detailtint`: xyz = multiplier (linear on models, raw on world), w = unused.
    #[uniform(0)]
    pub(crate) detail_tint: Vec4,
    /// xy = a TextureScroll on `$basetexturetransform`, texture units a second; zw unused.
    #[uniform(0)]
    pub(crate) base_scroll: Vec4,
    /// `$phong`: x = exponent constant (−1 = texture), y = exponent factor, z = boost,
    /// w = flags (1 = exponent texture bound, 2 = base-alpha spec mask). Zero without `$phong`.
    #[uniform(0)]
    pub(crate) phong_spec: Vec4,
    /// `$phongtint` resolved (a negative red channel = albedo tint by exponent texture green).
    #[uniform(0)]
    pub(crate) phong_tint: Vec4,
    /// Encoded `$phongfresnelranges` ((mid−min)·2, mid, (max−mid)·2).
    #[uniform(0)]
    pub(crate) phong_fresnel: Vec4,
    /// The `$phongexponenttexture`; white when absent.
    #[texture(23)]
    #[sampler(24)]
    pub(crate) phong_exponent: Handle<Image>,
    /// Every eye's iris projection rows ([`crate::eyes::EYE_ROWS`]).
    #[storage(20, read_only, visibility(fragment))]
    pub(crate) eye_rows: Handle<bevy::render::storage::ShaderBuffer>,
    /// Per-frame material values ([`crate::material_slots`]).
    #[storage(21, read_only, visibility(fragment))]
    pub(crate) material_rows: Handle<bevy::render::storage::ShaderBuffer>,
    /// Per-entity model lighting rows ([`crate::material_slots`]).
    /// Metal needs the vertex buffer slots for skinned morph prepasses with motion vectors.
    /// Elsewhere the plain model vertex shader also reads this buffer.
    #[cfg_attr(target_os = "macos", storage(22, read_only, visibility(fragment)))]
    #[cfg_attr(not(target_os = "macos"), storage(22, read_only))]
    pub(crate) light_rows: Handle<bevy::render::storage::ShaderBuffer>,
    pub(crate) decal_order: usize,
    pub(crate) alpha: AlphaMode,
    pub(crate) two_sided: bool,
    pub(crate) write_z: bool,
    /// `$phong` is defined: the material takes the `SOURCE_PHONG` pipeline variant.
    pub(crate) phong: bool,
}
impl SourceMaterial {
    /// Returns a copy configured for alpha-blended `opacity` in `0.0..=1.0`.
    pub fn with_blended_opacity(&self, opacity: f32) -> Self {
        let mut copy = self.clone();
        copy.alpha = AlphaMode::Blend;
        copy.tint.w = opacity;
        copy
    }

    /// Copies model lighting from `source` and sets alpha-blended `opacity`.
    pub fn sync_blended_from(&mut self, source: &Self, opacity: f32) -> bool {
        let changed = self.lighting != source.lighting
            || self.alpha != AlphaMode::Blend
            || (self.tint.w - opacity).abs() > 1e-4;
        if changed {
            self.lighting = source.lighting;
            self.alpha = AlphaMode::Blend;
            self.tint.w = opacity;
        }
        changed
    }

    /// True if `source`'s lighting or blended `opacity` differs from `self`.
    pub fn blended_differs(&self, source: &Self, opacity: f32) -> bool {
        self.lighting != source.lighting
            || self.alpha != AlphaMode::Blend
            || (self.tint.w - opacity).abs() > 1e-4
    }

    /// Whether this material currently draws with alpha blending.
    pub fn is_blended(&self) -> bool {
        self.alpha == AlphaMode::Blend
    }
}

impl Default for SourceMaterial {
    fn default() -> Self {
        Self {
            tint: Vec4::ONE,
            parameters: Vec4::ZERO,
            base: Handle::default(),
            lightmap: Handle::default(),
            lightmap_bump: Handle::default(),
            iris: Handle::default(),
            detail: Handle::default(),
            secondary_uv: Mat3::IDENTITY,
            lighting: ModelLighting::default(),
            envmap: Handle::default(),
            envmap_tint: Vec4::ZERO,
            envmap_contrast: Vec4::ZERO,
            envmap_saturation: Vec4::ZERO,
            envmap_mask: Handle::default(),
            self_illum: Vec4::ZERO,
            aux_params: Vec4::ZERO,
            aux: Handle::default(),
            bump2: Handle::default(),
            flashlight: Handle::default(),
            viewmodel_flashlight: crate::flashlight::ViewmodelLight::default(),
            dynamic: Vec4::new(-1., 0., -1., 0.),
            detail_params: Vec4::ZERO,
            detail_tint: Vec4::ONE,
            base_scroll: Vec4::ZERO,
            phong_spec: Vec4::ZERO,
            phong_tint: Vec4::ZERO,
            phong_fresnel: Vec4::ZERO,
            phong_exponent: Handle::default(),
            eye_rows: crate::eyes::EYE_ROWS,
            material_rows: crate::material_slots::MATERIAL_ROWS,
            light_rows: crate::material_slots::LIGHT_ROWS,
            decal_order: 0,
            alpha: AlphaMode::Opaque,
            two_sided: false,
            write_z: false,
            phong: false,
        }
    }
}
/// A model draw lit from its entity's (or the view's) illumination origin.
#[derive(Default)]
pub(crate) struct Batch {
    pub(crate) decal_layer: Option<crate::assets::DecalLayer>,
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) uvs: Vec<[f32; 2]>,
    pub(crate) light_uvs: Vec<[f32; 2]>,
    pub(crate) colors: Vec<[f32; 4]>,
    /// Source-space unit normals.
    pub(crate) normals: Vec<glam::Vec3>,
    pub(crate) tangents: Vec<[f32; 4]>,
    /// Studio-model surfaces (lit per entity rather than by lightmap).
    pub(crate) model: bool,
    pub(crate) indices: Vec<u32>,
    pub(crate) skin: Vec<(glam::Vec3, Option<modkit_core::animation::Weights>)>,
    /// Studio (bodypart, mesh, mesh-local vertex) of each vertex, for facial flexes.
    pub(crate) flex: Vec<Option<[u16; 3]>>,
    /// The 1024-unit cell of a world chunk (`world_cells`), none for a whole batch.
    pub(crate) cell: Option<[i32; 3]>,
}
impl Batch {
    /// Whether it has static props with lamps that something switches: their vertices name these
    /// (`modkit_core::lighting::PropLamps`) where other surfaces have light map coordinates.
    fn has_lamps(&self) -> bool {
        self.light_uvs.iter().any(|[_, count]| *count > 0.)
    }
    fn reserve_for(&mut self, surface: &Surface) {
        let verts = surface.vertices.len();
        self.positions.reserve(verts);
        self.uvs.reserve(verts);
        self.light_uvs.reserve(verts);
        self.colors.reserve(verts);
        self.normals.reserve(verts);
        self.skin.reserve(verts);
        self.flex.reserve(verts);
        self.indices.reserve(surface.indices.len());
    }
    pub(crate) fn append(
        &mut self,
        surface: &Surface,
        transform: Mat4,
        material: Option<&MaterialData>,
    ) {
        self.reserve_for(surface);
        let offset = self.positions.len() as u32;
        self.model |= surface.flex_source.is_some();
        let rotation = Mat3::from_mat4(transform);
        self.append_tangents(surface, rotation, material);
        let rows = material
            .map(|m| m.uv_transform)
            .unwrap_or([[1., 0., 0.], [0., 1., 0.]]);
        for (i, vertex) in surface.vertices.iter().enumerate() {
            self.skin.push((vertex.position, vertex.skin.clone()));
            self.flex.push(surface.flex_source.as_ref().and_then(|f| {
                Some([
                    u16::try_from(f.bodypart).ok()?,
                    u16::try_from(f.mesh).ok()?,
                    *f.vertex_ids.get(i)?,
                ])
            }));
            self.positions.push(
                source_to_bevy(
                    transform.transform_point3(Vec3::from_array(vertex.position.to_array())),
                )
                .to_array(),
            );
            let uv = vertex.uv;
            self.uvs.push([
                rows[0][0] * uv.x + rows[0][1] * uv.y + rows[0][2],
                rows[1][0] * uv.x + rows[1][1] * uv.y + rows[1][2],
            ]);
            self.light_uvs.push(vertex.light_uv.to_array());
            let mut color = vertex.color.map(|v| f32::from(v) / 255.);
            if material.is_some_and(|m| m.unlit && !m.camera_vertex_color) {
                color[0] = 1.;
                color[1] = 1.;
                color[2] = 1.;
            }
            self.colors.push(color);
            let normal = glam::Vec3::from_array(vertex.normal.to_array());
            self.normals.push(
                glam::Mat3::from_cols_array(&rotation.to_cols_array())
                    .mul_vec3(normal)
                    .normalize_or_zero(),
            );
        }
        self.indices
            .extend(surface.indices.iter().map(|i| i + offset));
    }
    /// Bevy recomputes a render mesh's bounds from its positions when it uploads the
    /// mesh (`final_aabb` does not survive) and sorts translucent draws by the center
    /// of those bounds. Two unreferenced vertices at the group's corners give every
    /// layer of an overlapping decal group the same sort center, so only the
    /// placement-order bias decides their order, from any view direction.
    fn anchor_decal_layer_bounds(&mut self) {
        let (Some(layer), Some(&position)) = (self.decal_layer, self.positions.first()) else {
            return;
        };
        let (uv, light_uv, color, normal) = (
            self.uvs[0],
            self.light_uvs[0],
            self.colors[0],
            self.normals[0],
        );
        for corner in [layer.bounds.min, layer.bounds.max] {
            debug_assert!(corner.is_finite(), "decal group bounds {position:?}");
            self.positions.push(corner.to_array());
            self.uvs.push(uv);
            self.light_uvs.push(light_uv);
            self.colors.push(color);
            self.normals.push(normal);
        }
    }
    pub(crate) fn mesh(mut self) -> Mesh {
        self.anchor_decal_layer_bounds();
        let count = self.positions.len();
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            if self.skin.iter().any(|(_, weights)| weights.is_some()) {
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD
            } else {
                RenderAssetUsages::RENDER_WORLD
            },
        );
        mesh.final_aabb = self.decal_layer.map(|layer| layer.bounds);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            self.normals
                .iter()
                .map(|n| {
                    let n = source_to_bevy(Vec3::from_array(n.to_array()));
                    if n == Vec3::ZERO {
                        [0., 1., 0.]
                    } else {
                        n.to_array()
                    }
                })
                .collect::<Vec<_>>(),
        );
        debug_assert_eq!(self.normals.len(), count);
        if !self.tangents.is_empty() && self.tangents.len() == count {
            cpu_skin::install_tangents(&mut mesh, self.tangents);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, self.light_uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}
#[derive(Component)]
pub struct SourceEntity(pub usize);
#[derive(Component)]
pub struct DrawTriangles(pub usize);
pub use crate::eyes::EyeMesh;
fn sample_key(clip: &modkit_core::animation::Clip, time: f32) -> u32 {
    if clip.frames.len() <= 1 {
        0
    } else if !clip.looping && time * clip.fps >= (clip.frames.len() - 1) as f32 {
        u32::MAX
    } else {
        time.to_bits()
    }
}
/// A private copy of an asset (a mesh or material an entity changes on its own).
pub(crate) fn copy_asset<A: Asset + Clone>(
    assets: &mut Assets<A>,
    handle: &Handle<A>,
) -> Option<Handle<A>> {
    let copy = assets.get(handle)?.clone();
    Some(assets.add(copy))
}
/// Conjugate rotation by the same basis change used for vertex positions.
pub(crate) fn entity_transform(origin: glam::Vec3, rotation: glam::Quat) -> Transform {
    let basis = Mat3::from_cols(
        source_to_bevy(Vec3::X),
        source_to_bevy(Vec3::Y),
        source_to_bevy(Vec3::Z),
    );
    Transform::from_translation(source_to_bevy(Vec3::from_array(origin.to_array()))).with_rotation(
        Quat::from_mat3(
            &(basis * Mat3::from_quat(Quat::from_array(rotation.to_array())) * basis.transpose()),
        ),
    )
}
/// A bone-merged NPC weapon mesh ("<world model>#0"): drawn only while it is its
/// owner's active weapon.
#[derive(Component)]
pub struct NpcWeaponDraw(pub String);

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    World,
    SkyWorld,
    Entity(usize),
    Weapon(String),
    /// An NPC's weapon world model, bone-merged onto the NPC (EF_BONEMERGE).
    NpcWeapon(usize, String),
}
impl Owner {
    fn entity(&self) -> Option<usize> {
        match self {
            Self::Entity(id) | Self::NpcWeapon(id, _) => Some(*id),
            _ => None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_map_filtered(
    loaded: &mut LoadedMap,
    commands: &mut Commands,
    (meshes, inverse_binds): (
        &mut Assets<Mesh>,
        &mut Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
    ),
    (materials, slots): (
        &mut Assets<SourceMaterial>,
        &mut crate::material_slots::MaterialSlots,
    ),
    images: &mut Assets<Image>,
    status: &Status,
    (camera_target, cpu_skinning, world_partition): (&Handle<Image>, bool, bool),
    (
        filtering,
        RenderBudget {
            plain_materials,
            nearest,
            ..
        },
    ): hl2_ui::config::TextureSampling,
) {
    // The loader worker built the draw geometry (O49); a map loaded another way builds it here,
    // before the texture upload takes the iris images the private-mesh rule reads.
    let mut geometry = loaded
        .geometry
        .take()
        .filter(|g| g.built_for == (cpu_skinning, world_partition))
        .unwrap_or_else(|| MapGeometry::build(loaded, cpu_skinning, world_partition));
    geometry.record(status, world_partition);
    let (white, black_cube, flashlight, missing) =
        fallback_images(images, loaded.flashlight_cookie.as_deref(), filtering);
    let mut uploaded = material::upload_map_textures(
        loaded,
        images,
        camera_target,
        (filtering, nearest),
        &missing,
    );
    let pages = lightstyles::upload(&loaded.world, images);
    let lightmaps = pages.handles().to_vec();
    let bump_lightmaps = pages.bump_handles().to_vec();
    let bump_fallback = pages.bump_fallback().clone();
    commands.insert_resource(pages);
    let cubes = cubemaps::upload(&loaded.cubemaps, images, &mut uploaded.handles, filtering);
    water::install(
        std::mem::take(&mut loaded.water),
        (&uploaded, &cubes, &black_cube, plain_materials),
        commands,
    );
    let portal_windows = portal_windows::PortalWindows::from_world(&loaded.world);
    let prepare_cx = mesh_build::PrepareContext {
        loaded,
        cpu_skinning,
        portal_windows: &portal_windows,
        images: draw_material::DrawImages {
            uploaded: &uploaded,
            lightmaps: &lightmaps,
            bump_lightmaps: &bump_lightmaps,
            bump_fallback: &bump_fallback,
            white: &white,
            black_cube: &black_cube,
            flashlight: &flashlight,
            missing: &missing,
            plain_materials,
            cubemaps: &cubes,
        },
    };
    mesh_build::resolve_draws(
        &mut geometry,
        &prepare_cx,
        commands,
        (materials, slots),
        inverse_binds,
        status,
    );
    commands.insert_resource(cubes);
    let MapGeometry {
        draws,
        weapon_skins,
        mut shared_levels,
        world_sources,
        ..
    } = geometry;
    commands.insert_resource(world_sources);
    spawn_prepared_draws(
        draws,
        loaded,
        commands,
        (meshes, slots),
        &mut shared_levels,
        (
            &uploaded.two_textures,
            &weapon_skins,
            status,
            &portal_windows,
        ),
    );
    commands.insert_resource(portal_windows);
    commands.insert_resource(ModelCache {
        textures: std::mem::take(&mut uploaded.handles),
        definitions: loaded
            .materials
            .iter()
            .map(|(name, material)| {
                let mut material = material.clone();
                strip_pixels(&mut material);
                (name.clone(), material)
            })
            .collect(),
        white,
        black_cube,
        flashlight,
        missing,
        white_bump_array: bump_fallback,
        plain: plain_materials,
        reflections: loaded.world.reflections.clone(),
        faces: loaded.flexes.clone(),
    });
    let sampling = (filtering, nearest);
    commands.insert_resource(WorldMaterials::new(uploaded, camera_target, sampling));
}

fn spawn_prepared_draws(
    prepared: Vec<mesh_build::PreparedDraw>,
    loaded: &LoadedMap,
    commands: &mut Commands,
    (meshes, slots): (&mut Assets<Mesh>, &mut crate::material_slots::MaterialSlots),
    shared_levels: &mut lod::SharedLevels,
    (two_textures, weapon_skins, status, portal_windows): (
        &map_draw::TwoTextures,
        &mesh_build::WeaponSkins,
        &Status,
        &portal_windows::PortalWindows,
    ),
) {
    let world = &loaded.world;
    let fallback = MaterialData::default();
    let (mut gpu_skinned, mut cpu_skinned) = (0usize, 0usize);
    for mut item in prepared {
        let handle =
            shared_levels.take_prebuilt_root(item.root_key.take(), item.animation.as_mut(), meshes);
        let definition = loaded.materials.get(&item.name).unwrap_or(&fallback);
        let state = item
            .owner
            .entity()
            .and_then(|id| loaded.gameplay.scene.states.get(id));
        let transform = state.map_or(Transform::IDENTITY, |s| {
            entity_transform(s.origin, s.rotation)
        });
        let mut draw = commands.spawn((
            crate::campaign::MapOwned,
            Name::new(item.name.clone()),
            Mesh3d(handle.clone()),
            MeshMaterial3d(item.material),
            transform,
        ));
        if let Some(glass) = item.glass {
            draw.insert(*glass);
        }
        if let Some(world) = item.world {
            draw.insert(world);
        }
        let cx = MapDrawContext {
            owner: &item.owner,
            name: &item.name,
            triangles: item.triangles,
            definition,
            world,
            loaded,
            two_textures,
            weapon_skins,
            portal_windows,
        };
        let lit_draw = item.lit.then(|| map_draw::lit_target(&cx));
        let lods = (&mut *meshes, &mut *shared_levels);
        insert_map_draw_components(&mut draw, &cx, &handle, item.animation.as_ref(), lods);
        if let Some((entity, key, scale)) = lit_draw {
            if let Some(slot_key) = item.shared_lit_key
                && let Some(tag) = slots.assign_draw_tag(draw.id(), slot_key)
            {
                draw.insert(bevy::mesh::MeshTag::new(tag));
            }
            draw.insert(
                ModelLit::new(entity, key, scale, definition.half_lambert)
                    .reflecting(item.reflects),
            );
        }
        if let Some(animation) = item.animation {
            if let Some(skeleton) = &animation.gpu {
                gpu_skinned += 1;
                draw.insert((
                    skeleton.component(),
                    bevy::camera::visibility::DynamicSkinnedMeshBounds,
                ));
            } else {
                cpu_skinned += 1;
            }
            animation.insert_into(&mut draw);
        }
    }
    let mut stats = status.0.lock().expect("status lock");
    stats.gpu_skinned_meshes += gpu_skinned;
    stats.cpu_skinned_meshes += cpu_skinned;
}

struct ModelBatchBuild<'a> {
    cache: &'a ModelCache,
    world: &'a modkit_core::World,
    id: usize,
    instance: &'a modkit_core::ModelInstance,
    rig: Option<&'a modkit_core::animation::Rig>,
    transform: Transform,
    modulation: Vec4,
    fx_entry: Option<hl2_simulation::render_fx::RenderFxEntry>,
}

fn spawn_model_batch(
    commands: &mut Commands,
    (meshes, materials, inverse_binds): (
        &mut Assets<Mesh>,
        &mut Assets<SourceMaterial>,
        &mut Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
    ),
    (skeleton, shared_levels): (
        &mut Option<crate::gpu_skinning::Skeleton>,
        &mut lod::SharedLevels,
    ),
    ctx: &ModelBatchBuild<'_>,
    (name, mut batch): (String, Batch),
) {
    let fallback = MaterialData::default();
    let definition = ctx.cache.definitions.get(&name).unwrap_or(&fallback);
    let lit = batch.model && !definition.unlit && !definition.camera;
    let mut draw_mat = runtime::draw_material(ctx.cache, definition, lit, ctx.modulation);
    if let Some(fx) = ctx.fx_entry {
        render_fx::promote_material(&mut draw_mat, fx);
    }
    let material = materials.add(draw_mat);
    let triangles = batch.indices.len() / 3;
    let mut animation = batch.skin.iter().any(|(_, w)| w.is_some()).then(|| {
        let model = (ctx.instance.asset_key(), ctx.instance.scale);
        AnimatedMesh::from_batch(&mut batch, (Some(ctx.id), None), model, true)
    });
    if let (Some(animation), Some(rig)) = (&mut animation, ctx.rig) {
        if skeleton.is_none() {
            let root = commands
                .spawn((
                    crate::campaign::MapOwned,
                    Transform::IDENTITY,
                    Visibility::Inherited,
                    SourceEntity(ctx.id),
                ))
                .id();
            *skeleton = Some(crate::gpu_skinning::Skeleton::spawn(
                commands,
                inverse_binds,
                rig,
                ctx.instance.scale,
                root,
            ));
        }
        animation.gpu = skeleton.clone();
    }
    let handle = shared_levels.mesh_for_draw(batch, &name, animation.as_mut(), meshes, false);
    let mut draw = commands.spawn((
        crate::campaign::MapOwned,
        Name::new(name.clone()),
        Mesh3d(handle.clone()),
        MeshMaterial3d(material),
        ctx.transform,
        SourceEntity(ctx.id),
    ));
    insert_model_components(&mut draw, ctx, definition, triangles);
    if ctx.fx_entry.is_some() {
        draw.insert(render_fx::RenderFxDraw {
            entity: ctx.id,
            base_opacity: definition.opacity,
        });
    }
    if let Some(levels) = lod::levels_for_draw(
        ctx.world,
        ctx.id,
        &name,
        definition,
        (&handle, animation.as_ref()),
        (&mut *meshes, shared_levels),
    ) {
        draw.insert(levels);
    }
    if lit {
        draw.insert(ctx.cache.model_lit(ctx.id, ctx.instance, definition));
    }
    if let Some(animation) = animation {
        if let Some(skeleton) = &animation.gpu {
            draw.insert((
                skeleton.component(),
                bevy::camera::visibility::DynamicSkinnedMeshBounds,
            ));
        }
        animation.insert_into(&mut draw);
    }
}

/// A model of the 3D skybox is drawn with it; others are culled by the map's visibility. The
/// proxies of a two-texture material run as on the map's own draws.
fn insert_model_components(
    draw: &mut EntityCommands,
    ctx: &ModelBatchBuild<'_>,
    definition: &MaterialData,
    triangles: usize,
) {
    let textures = definition.two_texture.as_ref();
    if let Some((textures, frames)) = textures.zip(ctx.cache.two_textures(definition)) {
        map_draw::insert_two_textures(draw, (ctx.world, Some(ctx.id)), textures, frames);
    }
    if ctx.world.background_entities.contains(&ctx.id) {
        let layer = bevy::camera::visibility::RenderLayers::layer(4);
        draw.insert((layer, crate::sky::SkyDraw));
    } else {
        draw.insert((
            crate::visibility::PvsDraw::default(),
            DrawTriangles(triangles),
        ));
    }
}

/// The body and the skin an entity was given in play; `None` is the one it spawned with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub body: Option<i32>,
    pub skin: Option<usize>,
}

impl Look {
    fn of(self, instance: &modkit_core::ModelInstance) -> modkit_core::ModelInstance {
        modkit_core::ModelInstance {
            body: self.body.unwrap_or(instance.body),
            skin: self.skin.unwrap_or(instance.skin),
            ..instance.clone()
        }
    }
}

/// One runtime entity's studio-model draws (DESIGN 14r part B: models loaded after the
/// map): one mesh per material like the map build's entity batches, lit per entity,
/// GPU-skinned on its own skeleton when the model has bone weights.
pub(crate) fn build_model_draws(
    commands: &mut Commands,
    (meshes, materials, inverse_binds): (
        &mut Assets<Mesh>,
        &mut Assets<SourceMaterial>,
        &mut Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
    ),
    cache: &ModelCache,
    world: &modkit_core::World,
    id: usize,
    transform: Transform,
    look: Look,
) -> usize {
    let Some(instance) = world.model_instances.iter().find(|i| i.entity == Some(id)) else {
        return 0;
    };
    // A runtime body or skin draws its preloaded variant's surfaces; the rig, lighting and
    // animation stay on the spawn key.
    let surface_key = look.of(instance).asset_key();
    let Some(surfaces) = world.model_assets.get(&surface_key) else {
        return 0;
    };
    let rig = world
        .rigs
        .get(&instance.asset_key())
        .filter(|rig| !rig.bones.is_empty() && rig.bones.len() < 256);
    let batches =
        face_split::model_batches(surfaces, instance.scale, cache, (world, id), rig.is_none());
    let ctx = ModelBatchBuild {
        cache,
        world,
        id,
        instance,
        rig,
        transform,
        modulation: entity_modulation(world, id),
        fx_entry: world
            .entities
            .get(id)
            .and_then(hl2_simulation::render_fx::RenderFxEntry::from_entity),
    };
    let mut skeleton: Option<crate::gpu_skinning::Skeleton> = None;
    let mut shared_levels = lod::SharedLevels::for_map(&cache.faces);
    let mut draws = 0;
    for batch in batches {
        spawn_model_batch(
            commands,
            (meshes, materials, inverse_binds),
            (&mut skeleton, &mut shared_levels),
            &ctx,
            batch,
        );
        draws += 1;
    }
    draws
}
/// Source render color/alpha of an entity (`rendercolor`, `renderamt` when `rendermode != 0`).
pub(super) fn entity_modulation(world: &modkit_core::World, id: usize) -> Vec4 {
    let Some(e) = world.entities.get(id) else {
        return Vec4::ONE;
    };
    let color = e
        .get("rendercolor")
        .and_then(modkit_core::parse_vec3)
        .map_or(Vec3::ONE, |c| {
            Vec3::from_array(c.to_array()).clamp(Vec3::ZERO, Vec3::splat(255.)) / 255.
        });
    let mode = e
        .get("rendermode")
        .and_then(|m| m.trim().parse::<i32>().ok())
        .unwrap_or(0);
    let alpha = match mode {
        0 => 1.,
        6 | 10 => 0.,
        _ => e
            .get("renderamt")
            .and_then(|a| a.trim().parse::<f32>().ok())
            .map_or(1., |a| (a / 255.).clamp(0., 1.)),
    };
    color.extend(alpha)
}
pub(crate) fn mesh_from_surface(surface: &Surface, definition: &MaterialData) -> Mesh {
    let mut batch = Batch::default();
    batch.append(surface, Mat4::IDENTITY, Some(definition));
    batch.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::primitives::{Aabb, MeshAabb};
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    use std::collections::BTreeMap;
    use std::sync::Arc;
    fn partition_fixture() -> Batch {
        let positions = vec![
            [-2048., 0., 0.],
            [-2030., 1., 0.],
            [-2035., 0., 2.],
            [2050., 0., 0.],
            [2060., 1., 0.],
            [2055., 0., 2.],
        ];
        Batch {
            decal_layer: None,
            cell: None,
            flex: Vec::new(),
            uvs: (0..6).map(|i| [i as f32 * 0.1, -i as f32]).collect(),
            light_uvs: (0..6).map(|i| [0.3, i as f32 * 0.2]).collect(),
            colors: (0..6).map(|i| [i as f32, 0.25, 0.5, 1.]).collect(),
            normals: (0..6).map(|i| glam::Vec3::new(0., 0., i as f32)).collect(),
            tangents: Vec::new(),
            model: false,
            skin: positions
                .iter()
                .map(|p| (glam::Vec3::from_array(*p), None))
                .collect(),
            positions,
            // Reversed winding, shared vertices and a degenerate triangle must survive.
            indices: vec![0, 1, 2, 3, 5, 4, 0, 3, 4, 1, 2, 2],
        }
    }
    fn triangle_payload(batch: &Batch) -> Vec<Vec<u32>> {
        batch
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|triangle| {
                triangle
                    .iter()
                    .flat_map(|&i| {
                        let i = i as usize;
                        batch.positions[i]
                            .into_iter()
                            .chain(batch.uvs[i])
                            .chain(batch.light_uvs[i])
                            .chain(batch.colors[i])
                            .map(f32::to_bits)
                    })
                    .collect()
            })
            .collect()
    }
    #[test]
    fn spatial_partition_preserves_triangle_attributes_and_spanning_bounds() {
        let mut expected = triangle_payload(&partition_fixture());
        let chunks = partition_fixture().spatial_chunks();
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks.iter().map(|b| b.indices.len()).sum::<usize>(), 12);
        let mut actual: Vec<_> = chunks.iter().flat_map(triangle_payload).collect();
        expected.sort();
        actual.sort();
        assert_eq!(actual, expected);
        // Bounds come from whole triangles; the central group spans over four cells.
        assert!(
            chunks
                .into_iter()
                .any(|b| b.mesh().get_aabb().unwrap().half_extents.x > 2000.)
        );
    }
    #[test]
    fn spatial_partition_keeps_original_for_invalid_data_or_excessive_chunks() {
        let mut invalid = partition_fixture();
        invalid.indices[0] = u32::MAX;
        assert_eq!(invalid.spatial_chunks().len(), 1);
        let mut invalid = partition_fixture();
        invalid.uvs.pop();
        assert_eq!(invalid.spatial_chunks().len(), 1);
        let mut invalid = partition_fixture();
        invalid.indices.push(99);
        let unchanged = invalid.spatial_chunks();
        assert_eq!(unchanged.len(), 1);
        assert_eq!(unchanged[0].indices.last(), Some(&99));
        let mut invalid = partition_fixture();
        invalid.positions[0][0] = f32::NAN;
        assert_eq!(invalid.spatial_chunks().len(), 1);
        let mut broad = Batch::default();
        for cell in 0..65 {
            for vertex in 0..3 {
                broad
                    .positions
                    .push([cell as f32 * 2048., vertex as f32, 0.]);
                broad.uvs.push([0.; 2]);
                broad.light_uvs.push([0.; 2]);
                broad.colors.push([1.; 4]);
                broad.skin.push((glam::Vec3::ZERO, None));
                broad.indices.push(broad.indices.len() as u32);
            }
        }
        let unchanged = broad.spatial_chunks();
        assert_eq!(unchanged.len(), 1);
        assert_eq!(unchanged[0].indices.len(), 195);
    }
    #[test]
    fn animation_keys_keep_live_samples_and_stop_reuploading_constant_poses() {
        use modkit_core::animation::Clip;
        let mut clip = Clip {
            layer: Default::default(),
            fps: 30.,
            looping: false,
            frames: vec![vec![]; 31],
            events: vec![],
        };
        assert_ne!(sample_key(&clip, 0.2), sample_key(&clip, 0.3));
        assert_eq!(sample_key(&clip, 1.), sample_key(&clip, 50.));
        clip.looping = true;
        assert_ne!(sample_key(&clip, 1.), sample_key(&clip, 50.));
        clip.frames.truncate(1);
        assert_eq!(sample_key(&clip, 0.), sample_key(&clip, 50.));
    }
    #[test]
    fn entity_pose_conversion_preserves_scaled_local_points_at_arbitrary_angles() {
        let origin = glam::Vec3::new(10., -300., 45.);
        let rotation = hl2_simulation::physics::angles(glam::Vec3::new(17., 90., -12.));
        let local = glam::Vec3::new(40., 4., 16.) * 1.3;
        let converted = entity_transform(origin, rotation)
            .transform_point(source_to_bevy(Vec3::from_array(local.to_array())));
        let expected = source_to_bevy(Vec3::from_array((origin + rotation * local).to_array()));
        assert!(converted.distance(expected) < 0.0001);
    }
    #[test]
    fn animation_system_updates_mesh_bounds_pose_and_scripted_visibility() {
        use bevy::ecs::system::RunSystemOnce;
        use modkit_core::animation::{Bone, Clip, Pose, Rig, Weights};
        let key = "synthetic#0".to_owned();
        let world = modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "prop_dynamic".into()),
                    ("DefaultAnim".into(), "move".into()),
                    ("origin".into(), "100 50 10".into()),
                    ("angles".into(), "0 90 0".into()),
                ],
            }],
            rigs: BTreeMap::from([(
                key.clone(),
                Rig {
                    bones: vec![Bone {
                        name: "root".into(),
                        parent: None,
                        bind: Pose {
                            position: glam::Vec3::ZERO,
                            rotation: glam::Quat::IDENTITY,
                        },
                        inverse_bind: glam::Mat4::IDENTITY,
                    }],
                    clips: BTreeMap::from([(
                        "move".into(),
                        Clip {
                            layer: Default::default(),
                            fps: 1.,
                            looping: false,
                            events: vec![],
                            frames: vec![
                                vec![Pose {
                                    position: glam::Vec3::ZERO,
                                    rotation: glam::Quat::IDENTITY,
                                }],
                                vec![Pose {
                                    position: glam::Vec3::Z * 8.,
                                    rotation: glam::Quat::IDENTITY,
                                }],
                            ],
                        },
                    )]),
                    warnings: vec![],
                    sequences: vec![],
                    ..default()
                },
            )]),
            ..default()
        };
        let mut game = crate::gameplay::Gameplay::synthetic(world);
        game.scene.time = 0.5;
        let sim = crate::simulation::Simulation::new(
            &game.world,
            glam::Vec3::Z * 128.,
            0.,
            0.,
            false,
            vec![],
        );
        let mut meshes = Assets::<Mesh>::default();
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[1., 0., 0.]]);
        let handle = meshes.add(mesh);
        let mut app = App::new();
        app.insert_resource(game)
            .insert_resource(sim)
            .insert_resource(meshes)
            .init_resource::<actor_poses::ActorPoses>();
        let entity = app
            .world_mut()
            .spawn((
                crate::campaign::MapOwned,
                SourceEntity(0),
                Transform::IDENTITY,
                Visibility::Inherited,
                AnimatedMesh {
                    sampled: None,
                    gpu: None,
                    entity: Some(0),
                    weapon: None,
                    key,
                    scale: 2.,
                    vertices: Arc::new(lod::Vertices {
                        normals: Vec::new(),
                        tangents: Vec::new(),
                        flex: Vec::new(),
                        bind: vec![(
                            glam::Vec3::X,
                            Some(Weights {
                                bones: [0; 3],
                                weights: [1., 0., 0.],
                            }),
                        )],
                    }),
                    deformed: None,
                    morph: None,
                    flex_state: Default::default(),
                },
                Mesh3d(handle.clone()),
                Aabb::default(),
            ))
            .id();
        app.world_mut().run_system_once(present_entities).unwrap();
        let meshes = app.world().resource::<Assets<Mesh>>();
        let mesh = meshes.get(&handle).unwrap();
        assert_eq!(
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap(),
            &[[2., 8., 0.]]
        );
        assert!(
            Vec3::from(app.world().get::<Aabb>(entity).unwrap().center)
                .distance(Vec3::new(2., 8., 0.))
                < 0.0001
        );
        let point = app
            .world()
            .get::<Transform>(entity)
            .unwrap()
            .transform_point(Vec3::new(2., 8., 0.));
        assert!(point.distance(source_to_bevy(Vec3::new(100., 52., 18.))) < 0.0001);
        app.world_mut()
            .resource_mut::<crate::gameplay::Gameplay>()
            .scene
            .states[0]
            .visible = false;
        app.world_mut().run_system_once(present_entities).unwrap();
        assert_eq!(
            *app.world().get::<Visibility>(entity).unwrap(),
            Visibility::Hidden
        );
    }

    #[test]
    fn present_entities_skips_pvs_culled_sampled_draw_while_posing_unsampled_one() {
        use bevy::ecs::system::RunSystemOnce;
        use modkit_core::animation::{Bone, Clip, Pose, Rig, Weights};
        let key = "culled.mdl#0".to_owned();
        let mut world = modkit_core::World {
            entities: vec![
                modkit_core::Entity {
                    properties: vec![("classname".into(), "prop_dynamic".into())],
                },
                modkit_core::Entity {
                    properties: vec![("classname".into(), "prop_dynamic".into())],
                },
            ],
            ..default()
        };
        let clip = Clip {
            layer: Default::default(),
            fps: 10.,
            looping: false,
            events: vec![],
            frames: vec![
                vec![Pose {
                    position: glam::Vec3::ZERO,
                    rotation: glam::Quat::IDENTITY,
                }],
                vec![Pose {
                    position: glam::Vec3::Z * 4.,
                    rotation: glam::Quat::IDENTITY,
                }],
            ],
        };
        world.rigs.insert(
            key.clone(),
            Rig {
                bones: vec![Bone {
                    name: "root".into(),
                    parent: None,
                    bind: Pose {
                        position: glam::Vec3::ZERO,
                        rotation: glam::Quat::IDENTITY,
                    },
                    inverse_bind: glam::Mat4::IDENTITY,
                }],
                clips: std::collections::BTreeMap::from([("move".into(), clip)]),
                ..default()
            },
        );
        let mut game = crate::gameplay::Gameplay::synthetic(world);
        for id in [0, 1] {
            game.scene.states[id].visible = true;
            game.scene.states[id].animation = "move".into();
            game.scene.states[id].origin = glam::Vec3::new(-10., 0., 0.);
        }
        game.scene.time = 0.0;
        let sim = crate::simulation::Simulation::new(
            &game.world,
            glam::Vec3::X * 100.,
            0.,
            0.,
            false,
            vec![],
        );
        let mut meshes = Assets::<Mesh>::default();
        let make_mesh = |meshes: &mut Assets<Mesh>| {
            let mut m = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
            );
            m.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[1., 0., 0.]]);
            meshes.add(m)
        };
        let mesh_a = make_mesh(&mut meshes);
        let mesh_b = make_mesh(&mut meshes);
        let make_anim = |id| AnimatedMesh {
            sampled: None,
            gpu: None,
            entity: Some(id),
            weapon: None,
            key: key.clone(),
            scale: 1.,
            vertices: Arc::new(lod::Vertices {
                normals: Vec::new(),
                tangents: Vec::new(),
                flex: Vec::new(),
                bind: vec![(
                    glam::Vec3::X,
                    Some(Weights {
                        bones: [0; 3],
                        weights: [1., 0., 0.],
                    }),
                )],
            }),
            deformed: None,
            morph: None,
            flex_state: Default::default(),
        };

        let mut app = App::new();
        app.insert_resource(game)
            .insert_resource(sim)
            .insert_resource(meshes)
            .insert_resource(crate::visibility::SourceVisibility::new(
                Ok(crate::visibility::test_index(0)),
                false,
            ))
            .init_resource::<actor_poses::ActorPoses>();
        app.world_mut().spawn((
            bevy::prelude::Camera::default(),
            bevy::prelude::GlobalTransform::from_translation(Vec3::X * 100.),
            bevy::camera::visibility::RenderLayers::layer(0),
        ));
        let sampled_culled = app
            .world_mut()
            .spawn((
                crate::campaign::MapOwned,
                SourceEntity(0),
                Transform::from_translation(-glam::Vec3::X * 10.),
                bevy::prelude::GlobalTransform::from_translation(-glam::Vec3::X * 10.),
                Visibility::Inherited,
                crate::visibility::PvsDraw::default(),
                make_anim(0),
                Mesh3d(mesh_a),
                Aabb {
                    center: default(),
                    half_extents: glam::Vec3::ONE.into(),
                },
            ))
            .id();
        app.world_mut()
            .run_system_once(crate::visibility::present)
            .unwrap();
        app.world_mut().run_system_once(present_entities).unwrap();
        let first_sample = app
            .world()
            .get::<AnimatedMesh>(sampled_culled)
            .unwrap()
            .sampled
            .clone();
        assert!(first_sample.is_some());

        // Spawn a second culled entity that hasn't been sampled yet, and advance animation time.
        let mut pvs_culled = crate::visibility::PvsDraw::default();
        pvs_culled.culled = true;
        let unsampled_culled = app
            .world_mut()
            .spawn((
                crate::campaign::MapOwned,
                SourceEntity(1),
                Transform::from_translation(-glam::Vec3::X * 10.),
                bevy::prelude::GlobalTransform::from_translation(-glam::Vec3::X * 10.),
                Visibility::Inherited,
                pvs_culled,
                make_anim(1),
                Mesh3d(mesh_b),
                Aabb {
                    center: default(),
                    half_extents: glam::Vec3::ONE.into(),
                },
            ))
            .id();
        app.world_mut()
            .resource_mut::<crate::gameplay::Gameplay>()
            .scene
            .time = 0.2;
        app.world_mut()
            .run_system_once(crate::visibility::present)
            .unwrap();
        app.world_mut().run_system_once(present_entities).unwrap();

        // Already-sampled culled draw skips re-posing; unsampled draw poses once cleanly.
        assert_eq!(
            app.world()
                .get::<AnimatedMesh>(sampled_culled)
                .unwrap()
                .sampled,
            first_sample
        );
        assert!(
            app.world()
                .get::<AnimatedMesh>(unsampled_culled)
                .unwrap()
                .sampled
                .is_some()
        );
    }
    #[test]
    fn alpha_test_takes_precedence_over_translucency_and_additive_over_both() {
        let mut material = MaterialData {
            alpha_cutoff: Some(0.5),
            translucent: true,
            ..default()
        };
        assert_eq!(alpha_mode(&material), AlphaMode::Mask(0.5));
        material.additive = true;
        assert_eq!(alpha_mode(&material), AlphaMode::Add);
        // DecalModulate and Modulate multiply the frame.
        material.modulate = crate::assets::Modulate::Decal;
        assert_eq!(alpha_mode(&material), AlphaMode::Multiply);
        material.modulate = crate::assets::Modulate::Multiply;
        assert_eq!(alpha_mode(&material), AlphaMode::Multiply);
        material.modulate = crate::assets::Modulate::Mod2x;
        assert_eq!(alpha_mode(&material), AlphaMode::Multiply);
    }

    #[test]
    fn image_constructor_accepts_f16_hdr_pixels_without_panicking() {
        let hdr_data = vec![0u8; 16 * 16 * 8]; // 16x16, 8 bytes per pixel (4 * f16)
        let image = Image::new(
            Extent3d {
                width: 16,
                height: 16,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            hdr_data,
            TextureFormat::Rgba16Float,
            RenderAssetUsages::RENDER_WORLD,
        );
        assert_eq!(image.texture_descriptor.format, TextureFormat::Rgba16Float);
    }

    #[test]
    fn helper_creates_rgba8unorm_image_without_panicking() {
        let ldr_data = vec![255u8; 16 * 16 * 4]; // 16x16, 4 bytes per pixel (Rgba8Unorm)
        let img = image(16, 16, ldr_data, false);
        assert_eq!(img.texture_descriptor.format, TextureFormat::Rgba8Unorm);
    }

    #[test]
    #[should_panic(expected = "Pixel data, size and format have to match")]
    fn image_constructor_panics_if_ldr_pixels_are_provided_for_hdr() {
        let ldr_data = vec![0u8; 16 * 16 * 4]; // 4 bytes per pixel, invalid for Rgba16Float
        Image::new(
            Extent3d {
                width: 16,
                height: 16,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            ldr_data,
            TextureFormat::Rgba16Float,
            RenderAssetUsages::RENDER_WORLD,
        );
    }

    #[test]
    #[should_panic(expected = "Pixel data, size and format have to match")]
    fn helper_panics_if_hdr_pixels_are_provided_for_rgba8unorm() {
        let hdr_data = vec![0u8; 16 * 16 * 8]; // 8 bytes per pixel, invalid for Rgba8Unorm
        // This is exactly the scenario that caused the original crash!
        image(16, 16, hdr_data, false);
    }
}
