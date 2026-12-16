//! Read owned Source assets before constructing the Bevy app; no system performs file I/O.
mod blend;
pub(crate) mod cubemaps;
mod decal_order;
pub(crate) mod detail;
pub(crate) mod envmap_select;
pub(crate) mod faces;
pub mod flipbook;
pub(crate) mod glass_edges;
pub(crate) mod loading;
mod loading_auxiliary;
mod loading_materials;
pub(crate) mod modulate;
pub use modulate::Modulate;
pub(crate) mod names;
pub(crate) mod phong;
pub(crate) mod refract;
pub(crate) mod reuse;
pub(crate) mod self_illum;
pub(crate) use decal_order::DecalLayer;
mod static_decals;
pub(crate) mod texture_scroll;
pub(crate) mod work;
#[cfg(test)]
use names::rendered_material_names;
pub(crate) use names::visible_entity;
use static_decals::add_static_decals;
mod vmt_vars;
pub(crate) mod water;
use anyhow::{Context, Result, bail};
use modkit_core::World;
use source_assets::{
    bsp::Bsp,
    keyvalues::{self, Entry, Value},
    models,
    sky::UvTransform,
    vpk::{self, Vfs},
    vtf::{self, GpuImage, Image},
};
use std::{collections::BTreeMap, path::Path, sync::Arc};
use vmt_vars::{direct_properties, material_properties};

pub(super) const MAX_TEXTURE_DIMENSION: usize = 2048;
pub(super) const MAX_TEXTURE_BYTES: usize = 64 * 1024 * 1024;
pub(super) const MAX_DECODED_BYTES: usize = 512 * 1024 * 1024;
pub(super) const MAX_MATERIALS: usize = 16384;
/// Animation frames, each with its authored mip chain (largest first).
pub type TextureFrames = Arc<Vec<Arc<Vec<Image>>>>;

#[derive(Clone, Debug)]
pub struct TwoTexture {
    pub base_frames: TextureFrames,
    pub second_frames: TextureFrames,
    pub second_path: String,
    pub frames: source_assets::proximity_material::Frames,
    pub scroll: source_assets::monitor_material::Animation,
}

pub struct LoadedMap {
    /// Installation folder of the game the map was loaded for (`hl2`, `lostcoast`, ...).
    pub game: String,
    pub world: Arc<World>,
    /// Sort data for the trailing, individually batched world surfaces.
    pub(crate) decal_layers: Vec<DecalLayer>,
    pub gameplay: crate::gameplay::Gameplay,
    pub hud: Option<hl2_ui::hud::WeaponHud>,
    pub canvas: source_ui::canvas::Canvas,
    pub physics: Option<hl2_simulation::physics::Physics>,
    pub audio: crate::audio::PreparedAudio,
    pub(crate) pending_audio: Option<work::Work<crate::audio::PreparedAudio>>,
    pub sky: Option<source_assets::sky::Skybox>,
    pub effects: crate::effects::PreparedEffects,
    pub(crate) water: water::PreparedWater,
    pub(crate) volume_fog: Vec<Option<water::Water>>,
    pub(crate) details: crate::rendering::detail_props::PreparedDetails,
    pub(crate) ropes: crate::rendering::ropes::PreparedRopes,
    pub gaze: BTreeMap<String, source_assets::eyes::Gaze>,
    /// Facial flex data per NPC model asset key, read at setup.
    pub flexes: BTreeMap<String, Arc<source_assets::flexes::FaceModel>>,
    pub eyes: BTreeMap<(String, String), source_assets::eyes::Eyeball>,
    pub bsp: Bsp,
    pub revision: u32,
    pub materials: BTreeMap<String, MaterialData>,
    /// The map's cubemap samples, which models reflect.
    pub cubemaps: Vec<cubemaps::Sample>,
    /// The flashlight's projected texture.
    pub flashlight_cookie: Option<Arc<Image>>,
    /// The world triangles projected shadows land on.
    pub shadow_receivers: Arc<hl2_simulation::shadows::receivers::Receivers>,
    pub texture_errors: Vec<String>,
    pub models: serde_json::Value,
    /// The map's mounted content (its pak included) for runtime model loads.
    pub vfs: Arc<Vfs>,
    pub load_timings: BTreeMap<String, f64>,
    /// Draw geometry the map loader worker built (O49); `None` when the install builds it.
    pub(crate) geometry: Option<crate::rendering::MapGeometry>,
}

pub fn map_metadata(loaded: &LoadedMap) -> serde_json::Value {
    let unique: BTreeMap<_, _> = loaded
        .materials
        .values()
        .filter_map(|m| {
            m.base_path
                .as_ref()
                .zip(m.base.as_ref())
                .map(|(k, i)| (k.clone(), i.data.len()))
        })
        .collect();
    serde_json::json!({"loading_ms":loaded.load_timings,"detail_props":loaded.details.report(),"ropes":loaded.ropes.report(),"decal_index":loaded.gameplay.impacts.decal_index_report(),"map":loaded.world.name,"bsp_revision":loaded.revision,"models":loaded.models,"texture_errors":loaded.texture_errors,"asset_warnings":loaded.world.warnings,
        "spawn_sky_visibility":format!("{:?}",loaded.bsp.sky_visibility(loaded.world.spawn().0)),
        "textures":{"source_materials":loaded.materials.len(),"unique_base_textures":unique.len(),"decoded_base_bytes":unique.values().sum::<usize>(),"decoded_base_budget":512*1024*1024,
            "owned_eye_dx8_fallbacks":loaded.materials.iter().filter(|(_,m)|m.eye_fallback).map(|(n,_)|n).collect::<Vec<_>>()}})
}

#[derive(Clone, Debug)]
pub struct MaterialData {
    pub crack_material: Option<String>,
    pub water: Option<water::Water>,
    /// `WindowImposter`: drawn as its cubemap along the view ray, with no base texture.
    pub window_imposter: bool,
    /// `Refract` without a tint texture: drawn from the frame behind it.
    pub refract: Option<refract::Refract>,
    pub base: Option<Arc<GpuImage>>,
    /// Normalized VTF key shared by both decoded textures and GPU image handles.
    pub base_path: Option<String>,
    pub iris: Option<Arc<GpuImage>>,
    pub iris_path: Option<String>,
    pub eye_fallback: bool,
    pub alpha_cutoff: Option<f32>,
    pub translucent: bool,
    pub additive: bool,
    /// `DecalModulate` (mod2x) or `Modulate` (1x multiply or `$mod2x 1`): multiplies the frame,
    /// unlit and without exposure.
    pub modulate: Modulate,
    /// `$writez` on `Modulate`: forces depth writes even with multiply blending.
    pub write_z: bool,
    pub two_sided: bool,
    pub opacity: f32,
    pub tint: [f32; 3],
    pub unlit: bool,
    pub no_fog: bool,
    pub camera: bool,
    pub camera_overlay: Option<Arc<GpuImage>>,
    pub camera_overlay_path: Option<String>,
    pub camera_vertex_color: bool,
    pub camera_animation: source_assets::monitor_material::Animation,
    pub camera_color2: [f32; 3],
    /// VertexLitGeneric $halflambert.
    pub half_lambert: bool,
    /// Affine rows applied to the BSP/model base UVs before repeat sampling.
    pub uv_transform: [[f32; 3]; 2],
    /// A TextureScroll on `$basetexturetransform`: texture units a second the shader adds.
    pub base_scroll: [f32; 2],
    /// An AnimatedTexture on `$basetexture` of a generic shader (`flipbook`).
    pub flipbook: Option<flipbook::Flipbook>,
    /// LightmappedGeneric $envmap cubemap (HDR mode prefers the .hdr.vtf variant).
    pub envmap: Option<Arc<source_assets::vtf::Cube>>,
    pub envmap_path: Option<String>,
    pub envmap_tint: [f32; 3],
    pub envmap_contrast: [f32; 3],
    pub envmap_saturation: [f32; 3],
    pub fresnel_reflection: f32,
    /// `$envmap env_cubemap` on a VertexLitGeneric material: it reflects a sample near the model.
    pub model_envmap: bool,
    /// $basealphaenvmapmask: the envmap is masked by 1 - base alpha.
    pub base_alpha_envmap_mask: bool,
    /// $envmapmask texture (RGB mask), or the $bumpmap: its normals perturb the reflection
    /// (`envmap_bump`) and, with $normalmapalphaenvmapmask, its alpha masks it
    /// (`envmap_mask_alpha`).
    pub envmap_mask: Option<Arc<GpuImage>>,
    pub envmap_mask_path: Option<String>,
    pub envmap_mask_alpha: bool,
    pub envmap_bump: bool,
    pub diffuse_bump: bool,
    pub ssbump: bool,
    /// $selfillum and its VertexLitGeneric modes (`self_illum`).
    pub self_illum: Option<self_illum::SelfIllum>,
    /// The extra texture: `$selfillummask` on models, `$blendmodulatetexture` on
    /// WorldVertexTransition (`blend::aux_key`).
    pub aux: Option<Arc<GpuImage>>,
    pub aux_path: Option<String>,
    pub terrain_ssbump: bool,
    pub bump2: Option<(String, Arc<GpuImage>)>,
    pub two_texture: Option<TwoTexture>,
    /// WorldVertexTransition `$basetexture2`, blended in by vertex alpha (`blend`).
    pub base2: Option<(String, Arc<GpuImage>)>,
    /// `$detail` texture layer and blend mode/scale/factor/tint.
    pub detail: Option<detail::DetailData>,
    /// VertexLitGeneric `$phong` specular constants and exponent texture (`phong`).
    pub phong: Option<phong::PhongData>,
}

impl Default for MaterialData {
    fn default() -> Self {
        Self {
            water: None,
            crack_material: None,
            window_imposter: false,
            refract: None,
            base: None,
            base_path: None,
            iris: None,
            iris_path: None,
            eye_fallback: false,
            alpha_cutoff: None,
            translucent: false,
            additive: false,
            modulate: Modulate::None,
            write_z: false,
            two_sided: false,
            opacity: 1.,
            tint: [1.; 3],
            unlit: false,
            no_fog: false,
            camera: false,
            camera_overlay: None,
            camera_overlay_path: None,
            camera_vertex_color: false,
            camera_animation: Default::default(),
            camera_color2: [1.; 3],
            half_lambert: false,
            uv_transform: UvTransform::default().rows(),
            base_scroll: [0.; 2],
            flipbook: None,
            envmap: None,
            envmap_path: None,
            envmap_tint: [1.; 3],
            envmap_contrast: [0.; 3],
            envmap_saturation: [1.; 3],
            fresnel_reflection: 1.,
            model_envmap: false,
            base_alpha_envmap_mask: false,
            envmap_mask: None,
            envmap_mask_path: None,
            envmap_mask_alpha: false,
            envmap_bump: false,
            diffuse_bump: false,
            ssbump: false,
            self_illum: None,
            aux: None,
            aux_path: None,
            terrain_ssbump: false,
            bump2: None,
            two_texture: None,
            base2: None,
            detail: None,
            phong: None,
        }
    }
}

/// Build the thrown frag's Rapier body from w_grenade.phy (default); `--frag-swept-box`
/// keeps the legacy fitted swept box for comparisons.
pub static FRAG_RIGID_BODY: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);
#[allow(dead_code)]
pub fn load(root: &Path, game: &str, map: &str) -> Result<LoadedMap> {
    load_with_canvas(root, game, map, source_ui::canvas::Canvas::default(), true)
}
/// Loads `maps/<map>.bsp` through the search path of `game`, the installation folder of the
/// game the map belongs to (`hl2`, `episodic`, `ep2`, `lostcoast`).
#[allow(dead_code)]
pub fn load_with_canvas(
    root: &Path,
    game: &str,
    map: &str,
    canvas: source_ui::canvas::Canvas,
    new_game: bool,
) -> Result<LoadedMap> {
    let config = hl2_ui::config::Config::load_or_default();
    load_with_config(root, game, map, canvas, new_game, &config)
}
/// Loads `maps/<map>.bsp` with the specified configuration (honoring model and texture detail).
pub fn load_with_config(
    root: &Path,
    game: &str,
    map: &str,
    canvas: source_ui::canvas::Canvas,
    new_game: bool,
    config: &hl2_ui::config::Config,
) -> Result<LoadedMap> {
    let progress = hl2_ui::gameui::loading::ProgressReport::default();
    load_with_progress(root, game, map, canvas, new_game, config, &progress)
}
/// [`load_with_config`] reporting its stages to `progress` (a console's loading dialog).
pub use loading::load_with_progress;

/// A model loaded after the map (late precache, DESIGN 14r part B): its world tables
/// (`world`: one prop_physics instance through the map's model loader: mesh, rig,
/// .phy solid/pieces, propdata, breaks, illumination), the materials not already
/// loaded, and its studio hull.
pub struct PreparedModel {
    pub world: World,
    pub materials: BTreeMap<String, MaterialData>,
    pub hull: (glam::Vec3, glam::Vec3),
    /// Its breakable gibs/chunks by render key (the map preloads these per prop).
    pub gibs: BTreeMap<String, Vec<modkit_core::Surface>>,
}
/// Load a model on a worker thread with explicit video configuration and block-compression support.
pub fn prepare_model_with_options(
    vfs: &Vfs,
    model: &str,
    class: &str,
    known: &std::collections::BTreeSet<String>,
    config: &hl2_ui::config::Config,
    allow_bc: bool,
) -> Result<PreparedModel> {
    let root_lod = config.video.root_lod();
    let picmip = config.video.picmip();
    let hdr = config.video.hdr.is_hdr();
    let mut world = World {
        entities: vec![modkit_core::Entity {
            properties: vec![
                ("classname".into(), class.into()),
                ("model".into(), model.into()),
            ],
        }],
        ..Default::default()
    };
    let report = models::append_models_lod(&mut world, vfs, root_lod);
    if world.model_assets.is_empty() {
        bail!("{model}: {}", report.errors.join("; "));
    }
    let _ = models::append_break_physics(&mut world, vfs);
    let rig_failures = models::append_rigs(&mut world, vfs, &[]);
    world.warnings.extend(rig_failures);
    let hull = models::read_hull(vfs, model)?;
    let mut gibs = BTreeMap::new();
    for (path, skin) in crate::effects::gib_models(&world) {
        match crate::effects::read_effect_model_lod(vfs, &path, skin, root_lod) {
            Ok(surfaces) => {
                gibs.insert(hl2_simulation::gibs::render_key(&path, skin), surfaces);
            }
            Err(e) => world.warnings.push(format!("{path}: {e:#}")),
        }
    }
    let mut materials = BTreeMap::new();
    let (mut cache, mut frames, mut decoded, mut errors) =
        (BTreeMap::new(), BTreeMap::new(), 0usize, Vec::new());
    let names: std::collections::BTreeSet<String> = world
        .model_assets
        .values()
        .chain(gibs.values())
        .flatten()
        .map(|s| s.material.clone())
        .filter(|m| !known.contains(m))
        .collect();
    for name in names {
        let material = load_material(
            vfs,
            &name,
            &mut cache,
            &mut frames,
            &mut decoded,
            &mut errors,
            (picmip, hdr, allow_bc),
        );
        materials.insert(name, material);
    }
    world.warnings.extend(errors);
    Ok(PreparedModel {
        world,
        materials,
        hull,
        gibs,
    })
}

/// BSP surfedges retain clockwise triangles, but vmdl's Strip::indices already
/// reverses model triangles to CCW. Normalize BSP render copies before static
/// props are merged, keeping original collision copies and model data intact.
fn normalize_bsp_render_winding(world: &mut World) {
    for surface in world.surfaces.iter_mut().chain(
        world
            .brush_models
            .iter_mut()
            .flat_map(|model| &mut model.surfaces),
    ) {
        for triangle in surface.indices.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
    }
}

/// Initial static visibility only. Runtime I/O and animated render effects are separate.
pub(super) struct Definition {
    pub(super) shader: String,
    pub(super) properties: BTreeMap<String, String>,
    pub(super) proxies: Vec<Entry>,
}

/// The 2D sky; an LDR frame (below `mat_hdr_level` 2) keeps only the plain faces.
fn load_sky(
    vfs: &Vfs,
    world: &World,
    hdr: bool,
    errors: &mut Vec<String>,
) -> Option<source_assets::sky::Skybox> {
    match source_assets::sky::load_with_hdr(vfs, &world.entities, 512, hdr) {
        Ok(sky) => sky,
        Err(e) => {
            errors.push(format!("2D sky assets: {e:#}"));
            None
        }
    }
}

pub(super) fn asset_path(name: &str, extension: &str) -> Result<String> {
    if name.is_empty() || name.len() > 1024 {
        bail!("material asset name must contain 1..1024 bytes");
    }
    let name = vpk::normalize(name)?;
    let name = name
        .trim_start_matches("materials/")
        .trim_end_matches(extension);
    Ok(format!("materials/{name}{extension}"))
}

// Reuse the bounded KeyValues decoder, preserving direct material parameters and
// Patch insert/replace semantics. DX-level blocks are evaluated for level 95; the authored
// Eyes_dx8 fallback is selected for EyeRefract; other shader fallbacks/proxies remain
// unsupported.
pub(super) fn definition(vfs: &Vfs, name: &str, depth: usize, hdr: bool) -> Result<Definition> {
    if depth > 8 {
        bail!("VMT include cycle/depth limit");
    }
    let path = asset_path(name, ".vmt")?;
    let data = vfs
        .read(&path)?
        .with_context(|| format!("VMT absent: {path}"))?;
    if data.len() > 1024 * 1024 {
        bail!("VMT exceeds 1 MiB limit: {path}");
    }
    let entries = keyvalues::parse(&keyvalues::decode_text(&data)?)?;
    if entries.len() != 1 || !matches!(entries[0].value, Value::Block(_)) {
        bail!("VMT must contain one material block: {path}");
    }
    let root = &entries[0];
    if root.key.eq_ignore_ascii_case("eyerefract")
        && let Some(fallback) = root.get("Eyes_dx8")
    {
        let mut properties = direct_properties(root.children(), hdr);
        properties.extend(direct_properties(fallback.children(), hdr));
        return Ok(Definition {
            shader: "eyes_dx8".into(),
            proxies: Vec::new(),
            properties,
        });
    }
    if !root.key.eq_ignore_ascii_case("patch") {
        let mut properties = material_properties(root.children(), hdr);
        // Terrain materials can name the DX9 transition shader or its
        // LightmappedGeneric base for the paired bump and reflection keys.
        let blocks: &[&str] = if root.key.eq_ignore_ascii_case("WorldVertexTransition") {
            &["LightmappedGeneric_DX9", "WorldVertexTransition_DX9"]
        } else if root.key.eq_ignore_ascii_case("water") {
            &["Water_DX90"]
        } else {
            &[]
        };
        for dx9 in blocks.iter().filter_map(|name| root.get(name)) {
            properties.extend(direct_properties(dx9.children(), hdr));
        }
        return Ok(Definition {
            shader: root.key.clone(),
            properties,
            proxies: root
                .get("Proxies")
                .map_or(vec![], |p| p.children().to_vec()),
        });
    }
    let include = root
        .get("include")
        .and_then(Entry::text)
        .context("VMT Patch has no include")?;
    let mut inherited = definition(vfs, include, depth + 1, hdr)?;
    for operation in ["insert", "replace"] {
        if let Some(block) = root.get(operation) {
            if !matches!(block.value, Value::Block(_)) {
                bail!("VMT Patch {operation} must be a block");
            }
            for (key, value) in direct_properties(block.children(), hdr) {
                if inherited.properties.contains_key(&key) == (operation == "replace") {
                    inherited.properties.insert(key, value);
                }
            }
        }
    }
    Ok(inherited)
}

pub(super) fn scalar(
    properties: &BTreeMap<String, String>,
    key: &str,
    default: f32,
) -> Result<f32> {
    let Some(value) = properties.get(key) else {
        return Ok(default);
    };
    let number: f32 = value
        .parse()
        .with_context(|| format!("invalid VMT {key}"))?;
    if !number.is_finite() {
        bail!("nonfinite VMT {key}");
    }
    Ok(number)
}

pub(super) fn metadata(definition: &Definition) -> Result<MaterialData> {
    let p = &definition.properties;
    let (modulate, write_z) = modulate::parse(definition)?;
    let mut material = MaterialData {
        crack_material: p.get("$crackmaterial").map(|s| s.to_ascii_lowercase()),
        translucent: scalar(p, "$translucent", 0.)?.trunc() != 0.,
        additive: scalar(p, "$additive", 0.)?.trunc() != 0.,
        two_sided: scalar(p, "$nocull", 0.)?.trunc() != 0.,
        half_lambert: scalar(p, "$halflambert", 0.)?.trunc() != 0.,
        opacity: scalar(p, "$alpha", 1.)?.clamp(0., 1.),
        unlit: definition.shader.eq_ignore_ascii_case("unlitgeneric") || modulate.is_shader(),
        no_fog: scalar(p, "$nofog", 0.)?.trunc() != 0.,
        eye_fallback: definition.shader.eq_ignore_ascii_case("eyes_dx8"),
        modulate,
        write_z,
        ..Default::default()
    };
    if scalar(p, "$alphatest", 0.)?.trunc() != 0. {
        let reference = scalar(p, "$alphatestreference", 0.5)?;
        material.alpha_cutoff = Some(if reference > 0. { reference } else { 0.5 });
    }
    if let Some(color) = p.get("$color") {
        let bytes = color.trim().starts_with('{');
        let values = color
            .trim()
            .trim_matches(['[', ']', '{', '}'])
            .split_whitespace()
            .map(str::parse::<f32>)
            .collect::<std::result::Result<Vec<_>, _>>()
            .context("invalid VMT $color")?;
        if values.len() != 3 || values.iter().any(|v| !v.is_finite()) {
            bail!("VMT $color must contain three finite channels");
        }
        material.tint = std::array::from_fn(|i| values[i] / if bytes { 255. } else { 1. });
    }
    if let Some(transform) = p.get("$basetexturetransform") {
        material.uv_transform = UvTransform::parse(transform)?.rows();
    }
    texture_scroll::apply_base_scroll(definition, &mut material);
    material.flipbook = flipbook::candidate(definition);
    Ok(material)
}

/// Envmap parameters with SDK lightmappedgeneric_dx9_helper.cpp defaults. Contrast and
/// saturation are float3 in the shader (one value fills all channels); the tint is used as
/// authored (not gamma-converted).
pub(super) fn envmap_parameters(
    definition: &Definition,
    material: &mut MaterialData,
) -> Result<()> {
    let p = &definition.properties;
    let vector = |key: &str, default: f32| -> Result<[f32; 3]> {
        p.get(key).map_or(Ok([default; 3]), |v| {
            vector3(v).with_context(|| format!("invalid VMT {key}"))
        })
    };
    material.diffuse_bump = blend::diffuse_bump(definition)?;
    material.ssbump = material.diffuse_bump && scalar(p, "$ssbump", 0.)? != 0.;
    material.terrain_ssbump = blend::dual_normal(definition) && scalar(p, "$ssbump", 0.)? != 0.;
    material.envmap_tint = vector("$envmaptint", 1.)?;
    material.envmap_contrast = vector("$envmapcontrast", 0.)?;
    material.envmap_saturation = vector("$envmapsaturation", 1.)?;
    material.fresnel_reflection = scalar(p, "$fresnelreflection", 1.)?;
    material.base_alpha_envmap_mask = scalar(p, "$basealphaenvmapmask", 0.)?.trunc() != 0.;
    Ok(())
}

/// A VMT vector: `[r g b]` floats, `{r g b}` bytes, or one scalar for all channels.
pub(super) fn vector3(value: &str) -> Result<[f32; 3]> {
    let value = value.trim();
    let bytes = value.starts_with('{');
    let values = value
        .trim_matches(['[', ']', '{', '}'])
        .split_whitespace()
        .map(str::parse::<f32>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let values = match values[..] {
        [v] => [v; 3],
        [r, g, b] => [r, g, b],
        _ => bail!("expected one or three channels"),
    };
    if values.iter().any(|v| !v.is_finite()) {
        bail!("nonfinite channel");
    }
    Ok(values.map(|v| v / if bytes { 255. } else { 1. }))
}

/// How a texture shapes a LightmappedGeneric envmap (SDK lightmappedgeneric_dx9_helper.cpp).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EnvmapMask {
    /// The texture's alpha masks the envmap ($normalmapalphaenvmapmask).
    pub(super) alpha: bool,
    /// The texture is the $bumpmap; its normals perturb the reflection.
    pub(super) bump: bool,
}

/// A $bumpmap undefines $envmapmask; its normals then shape the reflection (except $ssbump,
/// which is decoded only on terrain pairs) and only $normalmapalphaenvmapmask masks by its alpha.
pub(super) fn envmap_mask(definition: &Definition) -> Option<(&str, EnvmapMask)> {
    if let Some(mask) = refract::envmap_mask(definition) {
        return Some(mask);
    }
    let p = &definition.properties;
    let flag = |key: &str| scalar(p, key, 0.).is_ok_and(|v| v.trunc() != 0.);
    match p.get("$bumpmap") {
        Some(bump) => {
            let mask = EnvmapMask {
                alpha: flag("$normalmapalphaenvmapmask"),
                bump: !flag("$ssbump") || blend::dual_normal(definition),
            };
            (mask.alpha || mask.bump).then_some((bump.as_str(), mask))
        }
        // Some terrain VMTs only name the upper layer's bump.
        None if blend::dual_normal(definition) => Some((
            "dev/flat_normal",
            EnvmapMask {
                alpha: false,
                bump: true,
            },
        )),
        None => p.get("$envmapmask").map(|mask| {
            (
                mask.as_str(),
                EnvmapMask {
                    alpha: false,
                    bump: false,
                },
            )
        }),
    }
}

/// The $envmap cubemap of a LightmappedGeneric material. `env_cubemap` (resolved by the
/// engine at runtime for entities) is not supported yet; map compiles bake world faces into
/// patch VMTs naming a sample. HDR mode loads the .hdr.vtf variant when present.
fn load_envmap(
    vfs: &Vfs,
    definition: &Definition,
    decoded_bytes: &mut usize,
    (picmip, hdr): (i32, bool),
) -> Result<Option<(String, source_assets::vtf::Cube)>> {
    let Some((plain, preferred, fallback)) = envmap_select::envmap_candidates(definition, hdr)?
    else {
        return Ok(None);
    };
    let (path, cube) =
        loading_materials::decode_envmap_cube(vfs, &plain, &preferred, &fallback, picmip)?;
    let total = decoded_bytes
        .checked_add(cube.bytes())
        .context("decoded VTF byte count overflow")?;
    if total > MAX_DECODED_BYTES {
        bail!("map decoded texture budget exceeds 512 MiB");
    }
    *decoded_bytes = total;
    Ok(Some((path, cube)))
}

/// A material's reflection: its parameters, its cubemap when it names one, and its mask.
fn reflection(
    vfs: &Vfs,
    definition: &Definition,
    material: &mut MaterialData,
    cache: &mut BTreeMap<String, Arc<GpuImage>>,
    decoded_bytes: &mut usize,
    (picmip, hdr, allow_bc): (i32, bool, bool),
) -> Result<()> {
    let envmap = envmap_parameters(definition, material)
        .and_then(|()| load_envmap(vfs, definition, decoded_bytes, (picmip, hdr)));
    let from_sample = envmap_select::reflects_sample(definition);
    let envmap = envmap.and_then(|cube| {
        if cube.is_none()
            && !from_sample
            && !blend::dual_normal(definition)
            && !material.diffuse_bump
        {
            return Ok(None);
        }
        let mask = envmap_mask(definition)
            .or_else(|| blend::diffuse_bump_texture(definition, material))
            .map(|(texture, kind)| -> Result<_> {
                let path = asset_path(texture, ".vtf")?;
                let image =
                    cached_texture(cache, decoded_bytes, &path, (picmip, allow_bc), || {
                        vfs.read(&path)?
                            .with_context(|| format!("envmap mask absent: {path}"))
                    })?;
                Ok((path, image, kind))
            })
            .transpose()?;
        Ok(Some((cube, mask)))
    });
    match envmap {
        Ok(Some((cube, mask))) => {
            if let Some((path, cube)) = cube {
                material.envmap_path = Some(path);
                material.envmap = Some(Arc::new(cube));
            }
            material.model_envmap = from_sample;
            if let Some((path, image, kind)) = mask {
                material.envmap_mask_path = Some(path);
                material.envmap_mask = Some(image);
                material.envmap_mask_alpha = kind.alpha;
                material.envmap_bump = kind.bump;
            }
            // SDK ShaderInit: an opaque base texture clears BASEALPHAENVMAPMASK.
            if !material.base.as_ref().is_some_and(|base| base.translucent) {
                material.base_alpha_envmap_mask = false;
            }
        }
        Ok(None) => {}
        Err(error) => return Err(error),
    }
    Ok(())
}

fn load_extra_maps(
    vfs: &Vfs,
    definition: &Definition,
    name: &str,
    material: &mut MaterialData,
    (cache, decoded_bytes, errors): (
        &mut BTreeMap<String, Arc<GpuImage>>,
        &mut usize,
        &mut Vec<String>,
    ),
    (picmip, allow_bc): (i32, bool),
) {
    let textures = (&mut *cache, &mut *decoded_bytes);
    if let Err(e) = blend::load_second_base(vfs, definition, material, textures, (picmip, allow_bc))
    {
        errors.push(format!("{name}: $basetexture2: {e:#}"));
    }
    let textures = (&mut *cache, &mut *decoded_bytes);
    if let Err(e) = blend::load_aux(vfs, definition, material, textures, (picmip, allow_bc)) {
        errors.push(format!("{name}: aux texture: {e:#}"));
    }
    detail::load_into(
        vfs,
        definition,
        name,
        material,
        (cache, decoded_bytes, errors),
        (picmip, allow_bc),
    );
}

pub(crate) fn load_material(
    vfs: &Vfs,
    name: &str,
    cache: &mut BTreeMap<String, Arc<GpuImage>>,
    frame_cache: &mut BTreeMap<String, TextureFrames>,
    decoded_bytes: &mut usize,
    errors: &mut Vec<String>,
    (picmip, hdr, allow_bc): (i32, bool, bool),
) -> MaterialData {
    let definition = match definition(vfs, name, 0, hdr) {
        Ok(definition) => definition,
        Err(error) => {
            errors.push(format!("{name}: {error:#}"));
            return MaterialData::default();
        }
    };
    let mut material = match metadata(&definition) {
        Ok(material) => material,
        Err(error) => {
            errors.push(format!("{name}: {error:#}"));
            MaterialData::default()
        }
    };
    if definition
        .properties
        .get("$basetexture")
        .is_some_and(|base| base.eq_ignore_ascii_case("_rt_camera"))
    {
        material.camera = true;
        material.unlit = true;
        material.base_path = Some("_rt_camera".into());
        material.camera_vertex_color =
            scalar(&definition.properties, "$vertexcolor", 0.).unwrap_or(0.) != 0.;
        material.camera_animation =
            source_assets::monitor_material::Animation::parse_with_properties(
                &definition.proxies,
                &definition.properties,
            );
        if let Some(color) = definition.properties.get("$color2") {
            let color = color
                .trim()
                .trim_matches(['[', ']'])
                .split_whitespace()
                .map(str::parse::<f32>)
                .collect::<std::result::Result<Vec<_>, _>>();
            match color {
                Ok(color) if color.len() == 3 && color.iter().all(|v| v.is_finite()) => {
                    material.camera_color2.copy_from_slice(&color)
                }
                _ => errors.push(format!("{name}: invalid monitor $color2")),
            }
        }
        if let Some(second) = definition.properties.get("$texture2") {
            let texture = (|| -> Result<_> {
                let path = asset_path(second, ".vtf")?;
                let image =
                    cached_texture(cache, decoded_bytes, &path, (picmip, allow_bc), || {
                        vfs.read(&path)?.context("owned monitor overlay absent")
                    })?;
                Ok((path, image))
            })();
            match texture {
                Ok((path, image)) => {
                    material.camera_overlay_path = Some(path);
                    material.camera_overlay = Some(image);
                }
                Err(e) => errors.push(format!("{name}: monitor overlay: {e:#}")),
            }
        }
        return material;
    }
    if definition.shader.eq_ignore_ascii_case("UnlitTwoTexture") {
        load_two_texture_material(
            vfs,
            &definition,
            name,
            &mut material,
            (frame_cache, decoded_bytes, errors, picmip),
        );
        return material;
    }
    let image = (|| -> Result<(String, Arc<GpuImage>)> {
        let base = definition
            .properties
            .get(refract::base_for(&definition, &mut material))
            .or_else(|| definition.properties.get("$refracttinttexture"))
            .context("VMT has no supported base texture")?;
        let path = asset_path(base, ".vtf")?;
        let image = cached_texture(cache, decoded_bytes, &path, (picmip, allow_bc), || {
            vfs.read(&path)?
                .with_context(|| format!("VTF absent: {path}"))
        })?;
        Ok((path, image))
    })();
    let (quality, sink) = ((picmip, allow_bc), (&mut *decoded_bytes, &mut *errors));
    flipbook::apply_base(vfs, (name, &mut material), image, quality, sink);
    load_extra_maps(
        vfs,
        &definition,
        name,
        &mut material,
        (cache, decoded_bytes, errors),
        (picmip, allow_bc),
    );
    match self_illum::parse(&definition, material.base.as_deref()) {
        Ok(tint) => material.self_illum = tint,
        Err(error) => errors.push(format!("{name}: selfillum: {error:#}")),
    }
    if let Err(error) = reflection(
        vfs,
        &definition,
        &mut material,
        cache,
        decoded_bytes,
        (picmip, hdr, allow_bc),
    ) {
        // Without its mask an envmap would be far too strong, so it is dropped entirely.
        errors.push(format!("{name}: envmap: {error:#}"));
    }
    if let Some(key) = refract::second_key(&definition, &material) {
        let textures = (&mut *cache, &mut *decoded_bytes);
        match blend::named_texture(vfs, &definition, key, textures, (picmip, allow_bc)) {
            Ok(Some((path, image))) => {
                (material.iris_path, material.iris) = (Some(path), Some(image))
            }
            Ok(None) => errors.push(format!("{name}: iris: VMT missing {key}")),
            Err(e) => errors.push(format!("{name}: iris: {e:#}")),
        }
    }
    material
}

fn load_two_texture_material(
    vfs: &Vfs,
    definition: &Definition,
    name: &str,
    material: &mut MaterialData,
    (frame_cache, decoded_bytes, errors, picmip): (
        &mut BTreeMap<String, TextureFrames>,
        &mut usize,
        &mut Vec<String>,
        i32,
    ),
) {
    let textures = (|| -> Result<_> {
        let frames = source_assets::proximity_material::Frames::parse(
            &definition.proxies,
            &definition.properties,
        )?;
        let mut load = |key: &str| -> Result<(String, TextureFrames)> {
            let path = asset_path(
                definition
                    .properties
                    .get(key)
                    .context("two-texture material texture absent")?,
                ".vtf",
            )?;
            let cache_key = format!(
                "{path}#{}",
                if frames.active() { "frames" } else { "single" }
            );
            if let Some(images) = frame_cache.get(&cache_key) {
                return Ok((path, images.clone()));
            }
            let data = vfs.read(&path)?.context("two-texture VTF absent")?;
            if data.len() > MAX_TEXTURE_BYTES {
                bail!("encoded VTF exceeds 64 MiB");
            }
            // Source samples the authored mips with distance; the shield frames'
            // smaller mips are part of their far look.
            let mut images = vtf::decode_frame_mips_picmip(
                &data,
                MAX_TEXTURE_DIMENSION,
                picmip,
                MAX_DECODED_BYTES.saturating_sub(*decoded_bytes),
            )?;
            if !frames.active() {
                images.truncate(1);
            }
            let bytes = images.iter().flatten().map(|i| i.rgba.len()).sum::<usize>();
            if bytes > MAX_DECODED_BYTES.saturating_sub(*decoded_bytes) {
                bail!("map decoded texture budget exceeds 512 MiB");
            }
            *decoded_bytes += bytes;
            let images = Arc::new(images.into_iter().map(Arc::new).collect::<Vec<_>>());
            frame_cache.insert(cache_key, images.clone());
            Ok((path, images))
        };
        let (base_path, base_frames) = load("$basetexture")?;
        let (second_path, second_frames) = load("$texture2")?;
        let scroll = source_assets::monitor_material::Animation::parse_with_properties(
            &definition.proxies,
            &definition.properties,
        );
        Ok((
            base_path,
            TwoTexture {
                base_frames,
                second_frames,
                second_path,
                frames,
                scroll,
            },
        ))
    })();
    match textures {
        Ok((path, textures)) => loading_materials::apply_two_texture(material, path, textures),
        Err(error) => errors.push(format!("{name}: two-texture: {error:#}")),
    }
}

fn cached_texture(
    cache: &mut BTreeMap<String, Arc<GpuImage>>,
    decoded_bytes: &mut usize,
    path: &str,
    (picmip, allow_bc): (i32, bool),
    read: impl FnOnce() -> Result<Vec<u8>>,
) -> Result<Arc<GpuImage>> {
    if let Some(image) = cache.get(path) {
        return Ok(Arc::clone(image));
    }
    let data = read()?;
    let image = loading_materials::decode_2d_vtf(path, &data, picmip, allow_bc)?;
    let total = decoded_bytes
        .checked_add(image.data.len())
        .context("decoded VTF byte count overflow")?;
    if total > MAX_DECODED_BYTES {
        bail!("map decoded texture budget exceeds 512 MiB");
    }
    *decoded_bytes = total;
    let image = Arc::new(image);
    cache.insert(path.to_owned(), Arc::clone(&image));
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn envmap_mask_follows_sdk_bump_rules() {
        let definition = |pairs: &[(&str, &str)]| Definition {
            shader: "LightmappedGeneric".into(),
            properties: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            proxies: Vec::new(),
        };
        // $bumpmap undefines $envmapmask; only $normalmapalphaenvmapmask masks then.
        let kind = |alpha, bump| EnvmapMask { alpha, bump };
        let d = definition(&[("$bumpmap", "b"), ("$envmapmask", "m")]);
        assert_eq!(envmap_mask(&d), Some(("b", kind(false, true))));
        let d = definition(&[("$bumpmap", "b"), ("$ssbump", "1")]);
        assert_eq!(envmap_mask(&d), None);
        let d = definition(&[("$bumpmap", "b"), ("$normalmapalphaenvmapmask", "1")]);
        assert_eq!(envmap_mask(&d), Some(("b", kind(true, true))));
        let d = definition(&[("$envmapmask", "m")]);
        assert_eq!(envmap_mask(&d), Some(("m", kind(false, false))));
        assert_eq!(envmap_mask(&definition(&[])), None);
        let mut m = MaterialData::default();
        let d = definition(&[("$envmapsaturation", "[1 1 1]"), ("$envmapcontrast", ".5")]);
        envmap_parameters(&d, &mut m).unwrap();
        assert_eq!(
            (m.envmap_saturation, m.envmap_contrast),
            ([1.; 3], [0.5; 3])
        );
        assert!(envmap_parameters(&definition(&[("$envmaptint", "[1 2]")]), &mut m).is_err());
    }

    #[test]
    fn bsp_normalization_faces_up_and_preserves_model_and_collision_copies() {
        let mut surface = modkit_core::Surface {
            flex_source: None,
            background: false,
            material: "synthetic".into(),
            lightmap: None,
            vertices: [[0., 0., 0.], [0., 1., 0.], [1., 0., 0.]]
                .into_iter()
                .map(|position| modkit_core::Vertex {
                    normal: Default::default(),
                    position: position.into(),
                    uv: Default::default(),
                    color: [255; 4],
                    light_uv: Default::default(),
                    skin: None,
                })
                .collect(),
            indices: vec![0, 1, 2],
        };
        let collision = surface.clone();
        surface.indices = vec![0, 2, 1];
        let model = surface;
        let mut world = World {
            surfaces: vec![collision.clone()],
            terrain: vec![collision.clone()],
            model_assets: BTreeMap::from([("synthetic-model".into(), vec![model.clone()])]),
            ..Default::default()
        };
        normalize_bsp_render_winding(&mut world);
        let triangle = &world.surfaces[0];
        let positions: Vec<_> = triangle
            .indices
            .iter()
            .map(|&i| triangle.vertices[i as usize].position)
            .collect();
        assert!(
            (positions[1] - positions[0])
                .cross(positions[2] - positions[0])
                .z
                > 0.
        );
        assert_eq!(world.terrain[0].indices, collision.indices);
        assert_eq!(
            world.model_assets["synthetic-model"][0].indices,
            model.indices
        );
    }

    fn tiny_vtf() -> Vec<u8> {
        let mut bytes = vec![0; 80];
        bytes[..4].copy_from_slice(b"VTF\0");
        bytes[4..8].copy_from_slice(&7u32.to_le_bytes());
        bytes[8..12].copy_from_slice(&2u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&80u32.to_le_bytes());
        bytes[16..18].copy_from_slice(&1u16.to_le_bytes());
        bytes[18..20].copy_from_slice(&1u16.to_le_bytes());
        bytes[24..26].copy_from_slice(&1u16.to_le_bytes());
        bytes[56] = 1;
        bytes[57..61].copy_from_slice(&u32::MAX.to_le_bytes());
        bytes[63..65].copy_from_slice(&1u16.to_le_bytes());
        bytes.extend([2, 4, 8, 16]);
        bytes
    }

    #[test]
    fn texture_aliases_share_pixels_and_still_reuse_when_budget_is_full() {
        let mut cache = BTreeMap::new();
        let mut used = MAX_DECODED_BYTES - 4;
        let first_key = asset_path("Materials\\Shared.VTF", ".vtf").unwrap();
        let alias_key = asset_path("shared", ".vtf").unwrap();
        assert_eq!(first_key, alias_key);
        let first = cached_texture(&mut cache, &mut used, &first_key, (0, false), || {
            Ok(tiny_vtf())
        })
        .unwrap();
        assert_eq!(first.data, [2, 4, 8, 16]);
        assert_eq!(used, MAX_DECODED_BYTES);
        let alias = cached_texture(&mut cache, &mut used, &alias_key, (0, false), || {
            panic!("an alias must not read or decode its existing texture again")
        })
        .unwrap();
        assert!(Arc::ptr_eq(&first, &alias));
        assert_eq!(used, MAX_DECODED_BYTES);
        assert!(
            cached_texture(
                &mut cache,
                &mut used,
                "materials/new.vtf",
                (0, false),
                || { Ok(tiny_vtf()) }
            )
            .is_err()
        );
        assert_eq!(used, MAX_DECODED_BYTES);
        assert_eq!(
            cache.len(),
            1,
            "an over-budget texture must not be retained"
        );
    }

    #[test]
    fn selection_keeps_toggleable_hidden_entities_but_excludes_sky_and_collision_copies() {
        use modkit_core::{BrushModel, Entity, ModelInstance, Surface, Vertex};
        let surface = |name: &str, background: bool| Surface {
            flex_source: None,
            material: name.into(),
            background,
            vertices: [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]
                .into_iter()
                .map(|position| Vertex {
                    normal: Default::default(),
                    position: position.into(),
                    uv: Default::default(),
                    light_uv: Default::default(),
                    color: [255; 4],
                    skin: None,
                })
                .collect(),
            indices: vec![0, 1, 2],
            lightmap: None,
        };
        let entity = |class: &str, model: &str, hidden: bool| Entity {
            properties: vec![
                ("classname".into(), class.into()),
                ("model".into(), model.into()),
                ("rendermode".into(), if hidden { "10" } else { "0" }.into()),
            ],
        };
        let instance = |model: &str, entity: Option<usize>, background: bool| ModelInstance {
            model: model.into(),
            entity,
            background,
            origin: Default::default(),
            angles: Default::default(),
            scale: 1.,
            skin: 0,
            body: 0,
            kind: "prop_dynamic".into(),
            solid: false,
            solid_mode: None,
        };
        let world = World {
            surfaces: vec![
                surface("world", false),
                surface("static-baked", false),
                surface("sky", true),
            ],
            terrain: vec![surface("collision-only", false)],
            entities: vec![
                entity("func_detail", "*1", false),
                entity("trigger_once", "*2", false),
                entity("func_areaportal", "*3", false),
                entity("func_brush", "*4", true),
                entity("func_brush", "*5", false),
                entity("prop_dynamic", "visible.mdl", false),
                entity("prop_dynamic", "hidden.mdl", true),
                entity("prop_dynamic", "background.mdl", false),
                entity("npc_manhack", "manhack.mdl", false),
            ],
            background_entities: vec![4, 7],
            brush_models: (1..=6)
                .map(|id| BrushModel {
                    id,
                    surfaces: vec![surface(&format!("brush-{id}"), false)],
                    ..Default::default()
                })
                .collect(),
            model_instances: vec![
                instance("visible.mdl", Some(5), false),
                instance("hidden.mdl", Some(6), false),
                instance("background.mdl", Some(7), true),
                instance("static.mdl", None, false),
                instance("manhack.mdl", Some(8), false),
            ],
            model_assets: [
                "visible",
                "hidden",
                "background",
                "static",
                "unused",
                "manhack",
            ]
            .into_iter()
            .map(|name| {
                (
                    format!("{name}.mdl#0"),
                    vec![surface(&format!("model-{name}"), false)],
                )
            })
            // SpinBlades' blur body (BladeBlur on): drawn only after a runtime swap.
            .chain([("manhack.mdl#0@2".into(), vec![surface("model-blur", false)])])
            .collect(),
            model_body_parts: [("manhack.mdl".into(), vec![(1, 1), (2, 1), (2, 2)])].into(),
            ..Default::default()
        };
        assert_eq!(
            rendered_material_names(&world),
            BTreeSet::from([
                "world".into(),
                "static-baked".into(),
                "sky".into(),
                "brush-5".into(),
                "model-background".into(),
                "brush-1".into(),
                "brush-4".into(),
                "model-hidden".into(),
                "model-visible".into(),
                "model-manhack".into(),
                "model-blur".into(),
            ])
        );
    }

    #[test]
    fn synthetic_vmt_keeps_cutout_tint_opacity_and_affine_uv_parameters() {
        let entries = keyvalues::parse(
            r#""VertexLitGeneric" {
            "$alpha" "0.4" "$nocull" "1" "$color" "{128 64 255}"
            "$basetexturetransform" "center 0 0 scale 2 3 translate 0.1 -0.2"
            "$translucent" "1" "$alphatest" "1" "$alphatestreference" "0.3"
        }"#,
        )
        .unwrap();
        let definition = Definition {
            shader: entries[0].key.clone(),
            properties: direct_properties(entries[0].children(), true),
            proxies: Vec::new(),
        };
        let material = metadata(&definition).unwrap();
        assert!(material.translucent && material.two_sided);
        assert_eq!(material.alpha_cutoff, Some(0.3));
        assert_eq!(material.opacity, 0.4);
        assert_eq!(material.tint, [128. / 255., 64. / 255., 1.]);
        assert_eq!(material.uv_transform, [[2., 0., 0.1], [0., 3., -0.2]]);
    }
    #[test]
    fn material_rejects_nonfinite_parameters_and_escaping_asset_paths() {
        let definition = Definition {
            shader: "UnlitGeneric".into(),
            properties: BTreeMap::from([("$alpha".into(), "NaN".into())]),
            proxies: Vec::new(),
        };
        assert!(metadata(&definition).is_err());
        assert!(asset_path("../../outside", ".vmt").is_err());
    }
}
#[cfg(test)]
/// Replays native frag throws (private oracle ent_text samples on d1_trainstation_02,
/// sessions 11 and 13) through the shipped frag body. The native spin is random, so each
/// case runs seven spins and the best fit must stay within the bound.
mod owned_frag_replay {
    use glam::Vec3;
    use hl2_simulation::{
        entities::Scene,
        gameplay::{FragThrow, frag_launch},
        physics::Physics,
        projectiles::{ProjectileKind, ProjectileSpawn, Projectiles},
    };
    fn forward(pitch: f32, yaw: f32) -> Vec3 {
        let (p, y) = (pitch.to_radians(), yaw.to_radians());
        Vec3::new(p.cos() * y.cos(), p.cos() * y.sin(), -p.sin())
    }
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn detail_settings_affect_loaded_map_geometry_and_texture_budgets() {
        let root = source_assets::install::discover().unwrap();
        let mut cfg_high = hl2_ui::config::Config::default();
        cfg_high.video.advanced.model_detail = hl2_ui::config::ModelDetail::High;
        cfg_high.video.advanced.texture_detail = hl2_ui::config::TextureDetail::High;

        let mut cfg_low = hl2_ui::config::Config::default();
        cfg_low.video.advanced.model_detail = hl2_ui::config::ModelDetail::Low;
        cfg_low.video.advanced.texture_detail = hl2_ui::config::TextureDetail::Low;

        let loaded_high = super::load_with_config(
            &root,
            "hl2",
            "d1_trainstation_02",
            source_ui::canvas::Canvas::default(),
            true,
            &cfg_high,
        )
        .unwrap();

        let loaded_low = super::load_with_config(
            &root,
            "hl2",
            "d1_trainstation_02",
            source_ui::canvas::Canvas::default(),
            true,
            &cfg_low,
        )
        .unwrap();

        let high_indices: usize = loaded_high
            .world
            .surfaces
            .iter()
            .map(|s| s.indices.len())
            .sum::<usize>()
            + loaded_high
                .world
                .model_assets
                .values()
                .flatten()
                .map(|s| s.indices.len())
                .sum::<usize>();

        let low_indices: usize = loaded_low
            .world
            .surfaces
            .iter()
            .map(|s| s.indices.len())
            .sum::<usize>()
            + loaded_low
                .world
                .model_assets
                .values()
                .flatten()
                .map(|s| s.indices.len())
                .sum::<usize>();

        eprintln!("d1_trainstation_02 indices: high={high_indices}, low={low_indices}");
        assert!(
            high_indices > low_indices,
            "low model detail should have fewer indices: high={high_indices}, low={low_indices}"
        );

        let high_tex_bytes: usize = loaded_high
            .materials
            .values()
            .filter_map(|m| m.base.as_ref())
            .map(|img| img.data.len())
            .sum();

        let low_tex_bytes: usize = loaded_low
            .materials
            .values()
            .filter_map(|m| m.base.as_ref())
            .map(|img| img.data.len())
            .sum();

        eprintln!(
            "d1_trainstation_02 base texture bytes: high={high_tex_bytes}, low={low_tex_bytes}"
        );
        assert!(
            high_tex_bytes > low_tex_bytes,
            "low texture detail should have fewer bytes: high={high_tex_bytes}, low={low_tex_bytes}"
        );
    }

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn antialiasing_and_filtering_affect_fidelity_settings_and_samplers() {
        use bevy::prelude::Msaa;
        let root = source_assets::install::discover().unwrap();
        let _loaded = super::load(&root, "hl2", "d1_trainstation_02").unwrap();

        for (filtering, expected_aniso, expected_linear_mipmap) in [
            (hl2_ui::config::Filtering::Bilinear, 1, false),
            (hl2_ui::config::Filtering::Trilinear, 1, true),
            (hl2_ui::config::Filtering::Anisotropic2, 2, true),
            (hl2_ui::config::Filtering::Anisotropic4, 4, true),
            (hl2_ui::config::Filtering::Anisotropic8, 8, true),
            (hl2_ui::config::Filtering::Anisotropic16, 16, true),
        ] {
            let desc = crate::rendering::sampler_descriptor(true, filtering);
            assert_eq!(desc.anisotropy_clamp, expected_aniso);
            assert_eq!(
                desc.mipmap_filter == bevy::image::ImageFilterMode::Linear,
                expected_linear_mipmap
            );
        }

        for (aa, expected_samples, expected_msaa) in [
            (hl2_ui::config::Antialiasing::None, 1, Msaa::Off),
            (hl2_ui::config::Antialiasing::X2, 2, Msaa::Sample2),
            (hl2_ui::config::Antialiasing::X4, 4, Msaa::Sample4),
            (hl2_ui::config::Antialiasing::X8, 8, Msaa::Sample8),
        ] {
            assert_eq!(aa.samples(), expected_samples);
            assert_eq!(crate::video::msaa_for(aa), expected_msaa);
            assert_eq!(
                crate::video::msaa_for_hardware(aa, 4),
                if expected_samples > 4 {
                    Msaa::Sample4
                } else {
                    expected_msaa
                }
            );
        }
    }
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_trainstation_phong_materials_parse() {
        let root = source_assets::install::discover().unwrap();
        let loaded = super::load(&root, "hl2", "d1_trainstation_02").unwrap();
        let phong = |name: &str| {
            loaded
                .materials
                .get(name)
                .and_then(|m| m.phong.as_ref())
                .unwrap_or_else(|| panic!("{name} has no phong data"))
        };
        let names: Vec<&String> = loaded
            .materials
            .iter()
            .filter(|(_, m)| m.phong.is_some())
            .map(|(name, _)| name)
            .collect();
        assert_eq!(
            names,
            [
                "models/Weapons/V_hand/v_hand_sheet",
                "models/Weapons/V_smg1/v_smg1_sheet",
                "models/breen/breen_sheet",
                "models/combine_strider/striderdecalsheet",
            ]
        );
        let hand = phong("models/Weapons/V_hand/v_hand_sheet");
        assert_eq!(hand.exponent, 25.);
        assert_eq!(hand.boost, 1.);
        assert_eq!(hand.fresnel_ranges, [0.4, 0.4, 1.2]);
        assert!(hand.exponent_texture_path.is_none());
        let smg = phong("models/Weapons/V_smg1/v_smg1_sheet");
        assert_eq!(smg.exponent, 45.);
        assert_eq!(smg.boost, 2.);
        assert_eq!(smg.fresnel_ranges, [7.6, 4., -6.]);
        let strider = phong("models/combine_strider/striderdecalsheet");
        assert_eq!(strider.exponent, -1.);
        assert_eq!(strider.boost, 5.);
        assert_eq!(
            strider.exponent_texture_path.as_deref(),
            Some("materials/models/combine_strider/striderphong.vtf")
        );
        assert!(
            strider.exponent_texture.is_some(),
            "exponent texture decoded"
        );
    }

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_canals06_crate_maker_spawns_its_template() {
        use glam::{Quat, Vec3};
        use hl2_simulation::entities::entity_maker;
        use hl2_simulation::physics::Physics;
        let root = source_assets::install::discover().unwrap();
        let mut loaded = super::load(&root, "hl2", "d1_canals_06").unwrap();
        let world = loaded.world.clone();
        let maker_id = world
            .entities
            .iter()
            .position(|e| {
                e.get("targetname")
                    .is_some_and(|t| t.eq_ignore_ascii_case("eem_crate"))
            })
            .expect("station 05 crate maker");
        let template_id = world
            .entities
            .iter()
            .position(|e| {
                e.get("targetname")
                    .is_some_and(|t| t.eq_ignore_ascii_case("pt_crate"))
            })
            .expect("crate template");
        let template = &world.entities[template_id];
        let mut children = Vec::new();
        for slot in 1..=16 {
            let Some(name) = template
                .get(&format!("Template{slot:02}"))
                .filter(|n| !n.is_empty())
            else {
                continue;
            };
            children.extend(
                world
                    .entities
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.get("targetname") == Some(name))
                    .map(|(id, _)| id),
            );
        }
        assert!(!children.is_empty(), "crate template has children");
        let physics = Physics::new(&world);
        let scene = &mut loaded.gameplay.scene;
        assert!(
            scene.send_named("eem_crate", "ForceSpawn", "", 0.),
            "maker found by name"
        );
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        entity_maker::tick(&world, scene, &physics, None, 0.015);
        let requests = &scene.entity_makers.requests;
        assert_eq!(requests.len(), children.len(), "{requests:?}");
        let angles = |id: usize| {
            hl2_simulation::physics::angles(
                modkit_core::parse_vec3(world.entities[id].get("angles").unwrap_or("0 0 0"))
                    .unwrap_or(Vec3::ZERO),
            )
        };
        let delta = angles(maker_id) * angles(template_id).inverse();
        for (request, &child) in requests.iter().zip(&children) {
            assert_eq!(request.source, child);
            let expected = world.entities[maker_id].origin()
                + delta * (world.entities[child].origin() - world.entities[template_id].origin());
            assert!(
                (request.origin - expected).length() < 0.01,
                "copy of {child} at {:?}, expected {expected:?}",
                request.origin
            );
            let expected_q: Quat = delta * angles(child);
            let (yaw, pitch, roll) = expected_q.to_euler(glam::EulerRot::ZYX);
            assert!((request.angles.y - yaw.to_degrees()).abs() < 0.01);
            assert!((request.angles.x - pitch.to_degrees()).abs() < 0.01);
            assert!((request.angles.z - roll.to_degrees()).abs() < 0.01);
        }
        assert_eq!(scene.entity_makers.diagnostics.spawned, 1);
    }

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_canals05_canisters_open_and_release() {
        use glam::Vec3;
        use hl2_simulation::headcrab_canisters;
        use hl2_simulation::physics::Physics;
        let root = source_assets::install::discover().unwrap();
        let mut loaded = super::load(&root, "hl2", "d1_canals_05").unwrap();
        let world = loaded.world.clone();
        let mut physics = Physics::new(&world);
        let by_name = |name: &str| {
            world
                .entities
                .iter()
                .position(|e| {
                    e.get("targetname")
                        .is_some_and(|t| t.eq_ignore_ascii_case(name))
                })
                .unwrap_or_else(|| panic!("{name} in d1_canals_05"))
        };
        let mut run = |scene: &mut hl2_simulation::entities::Scene, ticks: usize| {
            for _ in 0..ticks {
                scene.tick(&world, Vec3::splat(9999.), 0.015);
                headcrab_canisters::tick(&world, scene, &mut physics, Vec3::splat(9999.), 0.015);
            }
        };
        run(&mut loaded.gameplay.scene, 5);
        // Every canister carries the world model (hidden until launched or pre-landed).
        let canisters: Vec<usize> = world
            .entities
            .iter()
            .enumerate()
            .filter(|(_, e)| e.class() == "env_headcrabcanister")
            .map(|(id, _)| id)
            .collect();
        assert!(canisters.len() >= 10, "{} canisters", canisters.len());
        for &id in &canisters {
            let model = world
                .model_instances
                .iter()
                .find(|i| i.entity == Some(id))
                .map(|i| i.model.as_str());
            assert_eq!(
                model,
                Some("models/props_combine/headcrabcannister01a.mdl"),
                "canister {id} model"
            );
        }
        let scene = &loaded.gameplay.scene;
        assert!(
            scene.canisters.requests.is_empty(),
            "gated canisters hold their crabs"
        );
        // The broken model is precached with its open sequences, and pre-landed
        // canisters have queued the swap to it.
        let broken_rig = world
            .rigs
            .get("models/props_combine/headcrabcannister01b.mdl#0")
            .expect("broken canister rig precached");
        assert!(
            broken_rig.clips.contains_key("open"),
            "{:?}",
            broken_rig.clips.keys().collect::<Vec<_>>()
        );
        assert!(broken_rig.clips.contains_key("idle_open"));
        // The miniature skybox model is precached too for the pre-entry flight.
        assert!(
            world
                .rigs
                .contains_key("models/props_combine/headcrabcannister01a_skybox.mdl#0"),
            "skybox canister rig precached"
        );
        assert!(
            world
                .model_assets
                .contains_key("models/props_combine/headcrabcannister01a_skybox.mdl#0"),
            "skybox canister surfaces precached"
        );
        assert_eq!(
            scene
                .model_swaps
                .get(&by_name("cannister_shanty_3"))
                .map(String::as_str),
            Some("models/props_combine/headcrabcannister01b.mdl")
        );
        // cannister_shanty_3 is START_IMPACTED + WAIT_FOR_INPUT_TO_SPAWN_HEADCRABS.
        let shanty3 = by_name("cannister_shanty_3");
        assert!(scene.states[shanty3].visible, "pre-landed canister shows");
        let scene = &mut loaded.gameplay.scene;
        scene.send_named("cannister_shanty_3", "SpawnHeadcrabs", "", 0.);
        run(scene, 5);
        let requests = &scene.canisters.requests;
        assert_eq!(requests.len(), 1, "{requests:?}");
        assert_eq!(requests[0].class, "npc_headcrab");
        assert_eq!(requests[0].canister, shanty3);
        // cannister_shanty_1 (WAIT_FOR_INPUT_TO_OPEN | WAIT_FOR_INPUT_TO_SPAWN_HEADCRABS)
        // flies on FireCanister, then needs Open and SpawnHeadcrabs inputs in order.
        let shanty1 = by_name("cannister_shanty_1");
        let flight: f32 = world.entities[shanty1]
            .get("FlightTime")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(5.);
        scene.send_named("cannister_shanty_1", "FireCanister", "", 0.);
        run(scene, ((flight + 2.0) / 0.015) as usize);
        assert!(scene.states[shanty1].visible, "launched canister shows");
        scene.send_named("cannister_shanty_1", "OpenCanister", "", 0.);
        run(scene, 260);
        let before = scene.canisters.requests.len();
        scene.send_named("cannister_shanty_1", "SpawnHeadcrabs", "", 0.);
        run(scene, 10);
        assert!(
            scene.canisters.requests.len() > before,
            "crabs released after open + spawn inputs: {:?}",
            scene.canisters.requests
        );
        assert!(scene.canisters.diagnostics.launched >= 1);
        assert!(scene.canisters.diagnostics.detonated >= 1);
        // shanty_1's flight starts in the miniature skybox and converts to the
        // world course before landing (SDK InitInSkybox -> SkyboxThink).
        assert_eq!(scene.canisters.diagnostics.skybox_launches, 1);
        assert_eq!(scene.canisters.diagnostics.skybox_conversions, 1);
        assert_eq!(
            scene.model_swaps.get(&shanty1).map(String::as_str),
            Some("models/props_combine/headcrabcannister01b.mdl"),
            "landing queues the broken-model swap"
        );
        // Landed canisters gain static collision (SDK VPhysicsInitStatic): the drained
        // bodies raycast-hit their own entity.
        let landed = scene.canisters.take_landed_bodies();
        assert!(landed.contains(&shanty3), "{landed:?}");
        assert!(scene.canisters.take_landed_bodies().is_empty());
        for &id in &landed {
            if let Some(mut instance) = world
                .model_instances
                .iter()
                .find(|i| i.entity == Some(id))
                .cloned()
            {
                instance.model = source_assets::models::BROKEN_CANISTER_MODEL.into();
                instance.solid = true;
                instance.origin = scene.states[id].origin;
                instance.angles = headcrab_canisters::quat_to_angles(scene.states[id].rotation);
                physics.add_spawned_instance(&world, &instance);
            }
        }
        let spot = scene.states[shanty3].origin;
        assert!(
            physics.entity_closest_point(shanty3, spot).is_some(),
            "landed canister has queryable collision"
        );
    }

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_frag_throws_follow_native_samples() {
        let root = source_assets::install::discover().unwrap();
        let loaded = super::load(&root, "hl2", "d1_trainstation_02").unwrap();
        let world = loaded.world.clone();
        let lob = vec![
            (0.195, [-3060.6, -2042.3, 98.5]),
            (0.36, [-3014.4, -2059.3, 67.6]),
            (0.537, [-2982.2, -2066.6, 68.9]),
            (0.688, [-2958.1, -2068.5, 69.7]),
            (0.897, [-2926.1, -2068.6, 61.4]),
            (1.059, [-2901.4, -2068.5, 38.0]),
            (1.207, [-2881.3, -2065.5, 27.2]),
            (1.355, [-2859.0, -2060.9, 13.5]),
            (1.524, [-2845.1, -2059.5, 2.1]),
            (2.257, [-2842.8, -2071.9, 2.1]),
        ];
        let roll = vec![
            (0.209, [-3013.6, -2050.9, 66.5]),
            (0.346, [-2940.1, -2077.7, 67.2]),
            (0.517, [-2855.0, -2108.8, 53.5]),
            (0.697, [-2767.8, -2140.6, 21.5]),
            (0.837, [-2713.0, -2158.1, 3.5]),
            (0.969, [-2669.9, -2167.8, -0.7]),
            (1.113, [-2630.4, -2175.8, -1.3]),
            (1.299, [-2591.9, -2182.9, -1.6]),
            (1.458, [-2564.1, -2188.8, -1.1]),
            (1.601, [-2546.6, -2196.0, -1.3]),
            (1.746, [-2532.2, -2206.3, -1.8]),
            (1.893, [-2519.6, -2216.4, -1.7]),
            (2.091, [-2504.1, -2227.2, -1.8]),
            (2.253, [-2495.4, -2235.8, -1.7]),
        ];
        let high = vec![
            (0.199, [-2954.4, -2080.9, 231.4]),
            (0.374, [-2807.1, -2134.6, 315.8]),
            (0.524, [-2695.9, -2175.1, 365.2]),
            (0.678, [-2593.6, -2212.2, 397.7]),
            (0.847, [-2489.1, -2250.2, 416.1]),
            (1.027, [-2382.3, -2289.2, 416.8]),
            (1.166, [-2298.1, -2319.8, 402.9]),
            (1.335, [-2210.7, -2351.5, 373.4]),
        ];
        let plaza = vec![
            (0.961, [-2287.2, -1852.6, 143.0]),
            (1.443, [-2060.8, -1796.1, 29.4]),
            (1.927, [-2074.0, -1769.5, 26.1]),
            (2.425, [-2087.1, -1751.8, 18.1]),
            (2.887, [-2098.9, -1747.5, 18.1]),
        ];
        let wall = vec![
            (0.661, [-3157.6, -2002.0, 163.5]),
            (1.639, [-3134.0, -1999.3, 66.2]),
            (2.085, [-3123.3, -1992.8, 66.1]),
        ];
        let only = std::env::var("FRAG_REPLAY_ONLY").unwrap_or_default();
        let cases = [
            // (name, kind, eye z, pitch, yaw, native spawn delay, samples, best RMS bound)
            ("lob", FragThrow::Lob, 128., 25., -20., 0.092, lob, 35.),
            ("roll", FragThrow::Roll, 92., 25., -20., 0.092, roll, 30.),
            ("high", FragThrow::Throw, 128., -30., -20., 0.045, high, 8.),
            (
                "plaza",
                FragThrow::Throw,
                128.,
                -10.,
                12.,
                0.045,
                plaza,
                25.,
            ),
            ("wall", FragThrow::Throw, 128., 0., 180., 0.045, wall, 55.),
        ];
        let verbose = std::env::var("FRAG_REPLAY_VERBOSE").is_ok();
        let mut total = 0.;
        for (name, kind, eyez, pitch, yaw, delay, samples, bound) in cases {
            if !only.is_empty() && !only.contains(name) {
                continue;
            }
            let mut rms_all = vec![];
            for spin in [-0.9f32, -0.5, -0.2, 0., 0.3, 0.6, 0.95] {
                let mut scene = Scene::new(&world);
                let mut physics = Physics::new(&world);
                physics.tick(0.015);
                let (ex, ey) = if name == "wall" {
                    (-3000., -1998.)
                } else {
                    (-3104., -2018.)
                };
                let eye = Vec3::new(ex, ey, eyez);
                let feet = Vec3::new(ex, ey, 64.);
                let (position, velocity, angular, angles) = frag_launch(
                    &physics,
                    kind,
                    eye,
                    forward(pitch, yaw),
                    Vec3::ZERO,
                    feet,
                    Some(Vec3::Z),
                    spin,
                );
                let mut projectiles = Projectiles::default();
                projectiles.spawn(
                    ProjectileSpawn {
                        angles: Some(angles),
                        angular_velocity: angular,
                        ..ProjectileSpawn::basic(
                            ProjectileKind::FragGrenade,
                            position,
                            velocity,
                            0.,
                            hl2_simulation::projectiles::Ballistics {
                                damage: 125.,
                                radius: 250.,
                                mass: 0.,
                                lifetime: 3.2,
                            },
                        )
                    },
                    &mut scene,
                );
                let mut track = vec![(0f32, position)];
                for tick in 1..200 {
                    scene.time = f64::from(tick) * 0.015;
                    projectiles.tick(
                        &world,
                        &mut scene,
                        &mut physics,
                        Vec3::splat(9999.),
                        false,
                        0.015,
                    );
                    physics.tick(0.015);
                    scene.sounds.clear();
                    if let Some(f) = projectiles.active.first() {
                        track.push((tick as f32 * 0.015, f.position));
                    }
                }
                let at = |t: f32| -> Vec3 {
                    let i = track
                        .iter()
                        .position(|(tt, _)| *tt >= t)
                        .unwrap_or(track.len() - 1)
                        .max(1);
                    let (t0, p0) = track[i - 1];
                    let (t1, p1) = track[i];
                    p0.lerp(p1, ((t - t0) / (t1 - t0).max(1e-6)).clamp(0., 1.))
                };
                let mut sq = 0.;
                for (t, p) in &samples {
                    let ours = at(*t as f32 - delay as f32 + 0.015);
                    let d = ours.distance(Vec3::from_array(*p));
                    if verbose {
                        println!(
                            "  {name} spin {spin} t {t} ours {:.1} {:.1} {:.1} native {:?} d {:.1}",
                            ours.x, ours.y, ours.z, p, d
                        );
                    }
                    sq += d * d;
                }
                let rms = (sq / samples.len() as f32).sqrt();
                let end = at(samples.last().unwrap().0 as f32 - delay as f32)
                    .distance(Vec3::from_array(samples.last().unwrap().1));
                rms_all.push(rms);
                println!("{name} spin {spin:5.2} rms {rms:6.1} end {end:6.1}");
            }
            let mean = rms_all.iter().sum::<f32>() / rms_all.len() as f32;
            total += mean;
            let best = rms_all.iter().cloned().fold(f32::MAX, f32::min);
            println!("{name} MEAN rms {mean:.1} best {best:.1}");
            assert!(best < bound, "{name}: best RMS {best} >= {bound}");
        }
        println!("TOTAL {total:.1}");
    }
}
#[cfg(test)]
/// Route planning cost on d1_trainstation_02 (performance report: a cop chasing an
/// unreachable player): routes from the can cop's post to every graph node. Timing is
/// machine dependent; the bound is loose.
mod owned_route_cost {
    use glam::Vec3;
    use hl2_simulation::{
        npc::{ActorPose, GoalKey, GoalState, MoveRequest, MoveStyle},
        physics::Physics,
    };
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_tiny_hull_falls_to_the_hall_floor() {
        use hl2_simulation::npc_probe::{NpcCollisionWorld, Query};
        let root = source_assets::install::discover().unwrap();
        let loaded = super::load(&root, "hl2", "d1_trainstation_02").unwrap();
        let world = loaded.world.clone();
        let mut physics = Physics::new(&world);
        physics.tick(0.015);
        let hull = hl2_simulation::ai_hull::HullType::Tiny.bounds();
        for z in [104.03f32, 103., 102.34, 100., 90., 80., 70.] {
            let start = Vec3::new(-3356., -2300., z);
            let hit = physics.npc_trace_hull(start, start - Vec3::Z * 50., hull, Query::default());
            println!(
                "z {z}: fraction {} start_solid {} entity {:?}",
                hit.trace.fraction, hit.trace.start_solid, hit.entity
            );
        }
    }
    /// A zombie torso (HULL_TINY) plans the same hall routes as a whole zombie (HULL_HUMAN).
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_tiny_hull_routes_like_the_human_hull() {
        let root = source_assets::install::discover().unwrap();
        let mut loaded = super::loading::load_with_extra_npcs(
            &root,
            "hl2",
            "d1_trainstation_02",
            ["npc_zombie".into()].into(),
        )
        .unwrap();
        let world = loaded.world.clone();
        let mut physics = Physics::new(&world);
        physics.tick(0.015);
        let template = |label: &str| {
            hl2_simulation::ai::spawn::templates(&world, label)
                .first()
                .copied()
                .unwrap()
        };
        let npcs = &mut loaded.gameplay.npcs;
        let from = Vec3::new(-3356., -2241., 64.);
        let mut cases = Vec::new();
        for dx in [-300., -150., 0., 150., 300.] {
            for dy in [-300., -150., 150., 300.] {
                cases.push(Vec3::new(from.x + dx, from.y + dy, 64.));
            }
        }
        let mut differ = 0;
        for (i, to) in cases.iter().enumerate() {
            let mut states = Vec::new();
            for (j, label) in ["npc_zombie", "npc_zombie_torso"].into_iter().enumerate() {
                let actor = template(label);
                let key = GoalKey {
                    scene: usize::MAX,
                    event: 1000 + i * 2 + j,
                    actor,
                };
                let state = npcs.request(
                    key,
                    MoveRequest {
                        target_entity: actor,
                        target_feet: *to,
                        style: MoveStyle::Run,
                        event_distance: 0.,
                        force_short: false,
                    },
                    ActorPose {
                        entity: actor,
                        feet: from,
                        yaw_degrees: 270.,
                        scripted_by: None,
                    },
                    &physics,
                    &[],
                );
                states.push(matches!(state, GoalState::Blocked(_)));
                npcs.cancel(key);
                npcs.forget(key);
            }
            println!(
                "to {to:?}: human blocked {} tiny blocked {}",
                states[0], states[1]
            );
            differ += usize::from(states[0] != states[1]);
        }
        // Session 37: both hulls reach (or miss) the same 20 hall targets.
        assert_eq!(differ, 0);
    }
    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_failed_routes_cost() {
        let root = source_assets::install::discover().unwrap();
        let mut loaded = super::load(&root, "hl2", "d1_trainstation_02").unwrap();
        let world = loaded.world.clone();
        let mut physics = Physics::new(&world);
        physics.tick(0.015);
        let cop = world
            .entities
            .iter()
            .position(|e| e.get("targetname") == Some("cupcop"))
            .unwrap();
        let feet = Vec3::new(-3751., -921., 64.03);
        let npcs = &mut loaded.gameplay.npcs;
        let targets: Vec<Vec3> = npcs
            .graph()
            .unwrap()
            .nodes
            .iter()
            .map(|n| n.origin)
            .collect();
        let (mut ok, mut failed, mut worst) = (0, 0, (0u64, 0u64, Vec3::ZERO));
        for (i, target) in targets.iter().enumerate() {
            let before = npcs.path_stats();
            let key = GoalKey {
                scene: usize::MAX,
                event: i,
                actor: cop,
            };
            let state = npcs.request(
                key,
                MoveRequest {
                    target_entity: cop,
                    target_feet: *target,
                    style: MoveStyle::Run,
                    event_distance: 0.,
                    force_short: false,
                },
                ActorPose {
                    entity: cop,
                    feet,
                    yaw_degrees: 0.,
                    scripted_by: None,
                },
                &physics,
                &[],
            );
            let after = npcs.path_stats();
            npcs.cancel(key);
            npcs.forget(key);
            if matches!(state, GoalState::Blocked(_)) {
                failed += 1;
                let cost = (
                    after.micros - before.micros,
                    after.link_probes - before.link_probes,
                );
                if cost.0 > worst.0 {
                    worst = (cost.0, cost.1, *target);
                }
            } else {
                ok += 1;
            }
        }
        let stats = npcs.path_stats();
        println!(
            "nodes {} ok {ok} failed {failed} total {:.1} ms probes {}; worst failure {:.1} ms {} probes to {:?}",
            targets.len(),
            stats.micros as f64 / 1000.,
            stats.link_probes,
            worst.0 as f64 / 1000.,
            worst.1,
            worst.2
        );
        // Session 31: graph-only link usability (was 1002 link sweeps and ~1.9 s for
        // one failed route); a fresh controller has no stale links to recheck.
        assert_eq!(stats.link_probes, 0);
        assert!(worst.0 < 250_000, "worst failed route {} us", worst.0);
    }

    #[test]
    fn metadata_parses_nofog_material_flag() {
        let mut def = super::Definition {
            shader: "LightmappedGeneric".into(),
            properties: std::collections::BTreeMap::new(),
            proxies: Vec::new(),
        };
        assert!(!super::metadata(&def).unwrap().no_fog);
        def.properties.insert("$nofog".into(), "1".into());
        assert!(super::metadata(&def).unwrap().no_fog);
    }
}
