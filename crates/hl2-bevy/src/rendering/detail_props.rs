//! Grass and weeds: the map's detail sprites (Source SDK `game/client/detailobjectsystem.cpp`), one
//! mesh a leaf, that stand upright and turn to whoever looks. From @OrbitalMan's PR #5; the sprites
//! that switchable lights reach (`style_count`) are lit here as if those lights were on. Not drawn:
//! the cattail models of the canals.
use anyhow::Context;
use bevy::{
    app::App,
    asset::{Asset, Assets, Handle, RenderAssetUsages},
    camera::{primitives::Aabb, visibility::VisibilityRange},
    ecs::system::Commands,
    image::Image,
    light::NotShadowCaster,
    material::AlphaMode,
    math::{Vec2, Vec3, Vec4},
    mesh::{Indices, Mesh, Mesh3d, PrimitiveTopology},
    pbr::{Material, MaterialPlugin, MeshMaterial3d},
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    transform::components::Transform,
};
use source_assets::{
    details::{DetailInstance, DetailProps, DetailSprite},
    vpk::Vfs,
    vtf,
};
use std::collections::BTreeMap;

pub(crate) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<DetailMaterial>::default());
}

/// The default distance where detail starts fading is 800 units; it ends at 1200.
const DETAIL_DIST: f32 = 1200.;
const DETAIL_FADE: f32 = 400.;

#[derive(Default)]
pub(crate) struct PreparedDetails {
    atlas: Vec<vtf::Image>,
    batches: Vec<Batch>,
    report: DetailReport,
}

#[derive(Default, serde::Serialize)]
pub(crate) struct DetailReport {
    sprites: usize,
    leaves: usize,
    unsupported: usize,
    error: Option<String>,
}

impl PreparedDetails {
    pub(crate) fn load(
        vfs: &Vfs,
        bsp: &mut source_assets::bsp::Bsp,
        world: &modkit_core::World,
        picmip: i32,
    ) -> Self {
        let details = match bsp.take_detail_props() {
            Ok(details) => details,
            Err(error) => return Self::with_error(error),
        };
        let mut prepared = Self::default();
        let mut leaves = BTreeMap::<u16, Leaf>::new();
        for (index, instance) in details.instances.iter().enumerate() {
            if let Some(sprite) = upright_sprite(&details, instance) {
                let color = sprite_color(&details, instance);
                let leaf = leaves.entry(instance.leaf).or_default();
                leaf.add(sprite, instance, color, index % 2 == 0);
                prepared.report.sprites += 1;
            } else {
                prepared.report.unsupported += 1;
            }
        }
        if leaves.is_empty() {
            return prepared;
        }
        let material = world
            .entities
            .iter()
            .find(|entity| entity.class() == "worldspawn")
            .and_then(|entity| entity.get("detailmaterial"))
            .filter(|name| !name.is_empty())
            .unwrap_or("detail/detailsprites");
        match read_atlas(vfs, material, picmip) {
            Ok(atlas) => prepared.atlas = atlas,
            Err(error) => {
                prepared.report.error = Some(format!("{material}: {error:#}"));
                prepared.report.sprites = 0;
                return prepared;
            }
        }
        prepared.report.leaves = leaves.len();
        prepared.batches = leaves.into_values().map(Leaf::into_batch).collect();
        prepared
    }

    fn with_error(error: String) -> Self {
        Self {
            report: DetailReport {
                error: Some(error),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    pub(crate) fn report(&self) -> &DetailReport {
        &self.report
    }
}

fn upright_sprite<'a>(
    details: &'a DetailProps,
    instance: &DetailInstance,
) -> Option<&'a DetailSprite> {
    // `cl_detail_max_sway` is 0, so a sprite that may sway stands still like the others.
    let upright = instance.kind == 1 && instance.orientation == 2 && instance.scale > 0.;
    let sprite = details.sprites.get(usize::from(instance.index));
    sprite.filter(|_| upright)
}

fn read_atlas(vfs: &Vfs, material: &str, picmip: i32) -> anyhow::Result<Vec<vtf::Image>> {
    let base = vfs
        .base_texture(material)?
        .context("detail material has no base texture")?;
    let bytes = vfs
        .read(&format!("materials/{}.vtf", base.trim_end_matches(".vtf")))?
        .context("detail atlas texture missing")?;
    vtf::decode_frame_mips_picmip(&bytes, 1024, picmip, 16 * 1024 * 1024)?
        .into_iter()
        .next()
        .context("detail atlas has no frames")
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(crate) struct DetailMaterial {
    #[texture(0)]
    #[sampler(1)]
    texture: Handle<Image>,
    /// (maximum distance squared, fade start distance squared, unused, unused).
    #[uniform(2)]
    fade: Vec4,
}
impl Material for DetailMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/detail.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/detail.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

/// The light on a sprite: the map's own and that of every switchable light in reach, taken as on.
fn sprite_color(details: &DetailProps, instance: &DetailInstance) -> [f32; 3] {
    let styles = match details.styles_hdr.is_empty() {
        true => &details.styles_ldr,
        false => &details.styles_hdr,
    };
    let own = styles.iter().skip(instance.style_first as usize);
    let lights = own.take(instance.style_count.into()).map(|s| s.lighting);
    drawn_color(lights.fold(linear_light(instance.lighting), |sum, light| {
        sum + linear_light(light)
    }))
}
/// TexLightToLinear: three bytes and their shared exponent.
fn linear_light(rgbexp: [u8; 4]) -> glam::Vec3 {
    let scale = 2f32.powi(i32::from(rgbexp[3] as i8)) / 255.;
    glam::Vec3::from_array([0, 1, 2].map(|i| f32::from(rgbexp[i]) * scale))
}
/// The engine's LinearToGamma and byte quantization, then the vertex shader's GammaToLinear: the
/// linear color a sprite is drawn with.
fn drawn_color(linear: glam::Vec3) -> [f32; 3] {
    linear.to_array().map(|linear| {
        let gamma = linear.max(0.).powf(1. / 2.2).min(1.);
        ((gamma * 255.).round() / 255.).powf(2.2)
    })
}
/// Fade alpha for a squared distance (linear in squared distance, quantized to a byte);
/// the reference for the vertex shader's per-view fade.
#[cfg(test)]
fn fade_alpha(distance_squared: f32) -> f32 {
    let max = DETAIL_DIST * DETAIL_DIST;
    let start = (DETAIL_DIST - DETAIL_FADE).powi(2).min(max - 1.);
    (((max - distance_squared) / (max - start)).clamp(0., 1.) * 255.).floor() / 255.
}
/// Corner offsets (right, up) and UVs in native order: bottom-right, top-right, top-left,
/// bottom-left. `mirrored` swaps U (alternates per authored record, the first mirrored).
fn sprite_corners(sprite: &DetailSprite, scale: f32, mirrored: bool) -> [(Vec2, Vec2); 4] {
    let width = scale * (sprite.lr.x - sprite.ul.x);
    let height = scale * (sprite.ul.y - sprite.lr.y);
    let (mut u0, mut u1) = (sprite.tex_ul.x, sprite.tex_lr.x);
    if mirrored {
        std::mem::swap(&mut u0, &mut u1);
    }
    let (v_top, v_bottom) = (sprite.tex_ul.y, sprite.tex_lr.y);
    let bottom = scale * sprite.lr.y;
    let centre = scale * (sprite.ul.x + sprite.lr.x) * 0.5;
    let (l, r) = (centre - width * 0.5, centre + width * 0.5);
    [
        (Vec2::new(r, bottom), Vec2::new(u1, v_bottom)),
        (Vec2::new(r, bottom + height), Vec2::new(u1, v_top)),
        (Vec2::new(l, bottom + height), Vec2::new(u0, v_top)),
        (Vec2::new(l, bottom), Vec2::new(u0, v_bottom)),
    ]
}

#[derive(Default)]
struct Leaf {
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    offsets: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    extent: Option<(Vec3, Vec3)>,
}

impl Leaf {
    fn add(
        &mut self,
        sprite: &DetailSprite,
        instance: &DetailInstance,
        [r, g, b]: [f32; 3],
        mirror: bool,
    ) {
        let origin = crate::coords::source_to_bevy(Vec3::from_array(instance.origin.to_array()));
        let corners = sprite_corners(sprite, instance.scale, mirror);
        let mut radius: f32 = 0.;
        let mut low: f32 = 0.;
        let mut high: f32 = 0.;
        for (offset, uv) in corners {
            self.positions.push(origin.to_array());
            self.uvs.push(uv.to_array());
            self.offsets.push(offset.to_array());
            self.colors.push([r, g, b, 1.]);
            radius = radius.max(offset.x.abs());
            low = low.min(offset.y);
            high = high.max(offset.y);
        }
        let min = origin + Vec3::new(-radius, low, -radius);
        let max = origin + Vec3::new(radius, high, radius);
        let extent = self.extent.get_or_insert((min, max));
        *extent = (extent.0.min(min), extent.1.max(max));
    }

    fn into_batch(mut self) -> Batch {
        let (min, max) = self.extent.expect("leaf has at least one sprite");
        let centre = min.midpoint(max);
        for position in &mut self.positions {
            *position = (Vec3::from_array(*position) - centre).to_array();
        }
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );
        let indices = quads(self.positions.len() / 4);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, self.offsets);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(indices));
        Batch {
            mesh,
            centre,
            bounds: Aabb::from_min_max(min - centre, max - centre),
            cutoff: DETAIL_DIST + (max - centre).length() + 1.,
        }
    }
}

/// The triangles of the sprites, four vertices each.
fn quads(sprites: usize) -> Vec<u32> {
    (0..sprites as u32)
        .map(|sprite| sprite * 4)
        .flat_map(|n| [n, n + 1, n + 2, n, n + 2, n + 3])
        .collect()
}

struct Batch {
    mesh: Mesh,
    centre: Vec3,
    bounds: Aabb,
    cutoff: f32,
}

pub(crate) fn install(
    prepared: PreparedDetails,
    filtering: hl2_ui::config::Filtering,
    commands: &mut Commands,
) {
    if prepared.batches.is_empty() {
        return;
    }
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        let image = super::material::mip_image_filtered(&prepared.atlas, filtering);
        let texture = world.resource_mut::<Assets<Image>>().add(image);
        let material = world
            .resource_mut::<Assets<DetailMaterial>>()
            .add(DetailMaterial {
                texture,
                fade: Vec4::new(
                    DETAIL_DIST.powi(2),
                    (DETAIL_DIST - DETAIL_FADE).powi(2),
                    0.,
                    0.,
                ),
            });
        for batch in prepared.batches {
            let mesh = world.resource_mut::<Assets<Mesh>>().add(batch.mesh);
            world.spawn((
                crate::campaign::MapOwned,
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(batch.centre),
                batch.bounds,
                VisibilityRange::abrupt(0., batch.cutoff),
                NotShadowCaster,
                crate::visibility::PvsDraw::default(),
            ));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sprite() -> DetailSprite {
        DetailSprite {
            ul: glam::Vec2::new(-9., 21.),
            lr: glam::Vec2::new(9., 0.),
            tex_ul: glam::Vec2::new(0.25, 0.5),
            tex_lr: glam::Vec2::new(0.5, 0.75),
        }
    }

    #[test]
    fn fade_is_linear_in_squared_distance() {
        assert_eq!(fade_alpha(800. * 800.), 1.);
        assert_eq!(fade_alpha(1200. * 1200.), 0.);
        // At 1000 units: (1200^2 - 1000^2) / (1200^2 - 800^2) = 0.55, byte-quantized.
        assert!((fade_alpha(1000. * 1000.) - 0.55).abs() < 1. / 255.);
        assert_eq!(fade_alpha(0.), 1.);
    }

    #[test]
    fn corners_are_bottom_anchored_and_alternate_u() {
        let c = sprite_corners(&sprite(), 0.5, false);
        // Bottom-right, top-right, top-left, bottom-left around the origin.
        assert_eq!(c[0].0, Vec2::new(4.5, 0.));
        assert_eq!(c[1].0, Vec2::new(4.5, 10.5));
        assert_eq!(c[2].0, Vec2::new(-4.5, 10.5));
        assert_eq!(c[3].0, Vec2::new(-4.5, 0.));
        assert_eq!(c[0].1, Vec2::new(0.5, 0.75));
        assert_eq!(c[2].1, Vec2::new(0.25, 0.5));
        let m = sprite_corners(&sprite(), 0.5, true);
        assert_eq!(m[0].1, Vec2::new(0.25, 0.75));
        assert_eq!(m[2].1, Vec2::new(0.5, 0.5));
    }

    #[test]
    fn fast_lighting_round_trips_through_gamma_bytes() {
        // 128 * 2^0 / 255 is about 0.502 linear; the byte round trip keeps it within 1%.
        let light = |rgbexp| drawn_color(linear_light(rgbexp));
        let c = light([128, 0, 255, 0]);
        assert!((c[0] - 128. / 255.).abs() < 0.01);
        assert_eq!(c[1], 0.);
        assert_eq!(c[2], 1.);
        // Overbright light clamps at the gamma byte.
        assert_eq!(light([255, 255, 255, 2])[0], 1.);
        // A negative exponent darkens.
        assert!(light([200, 200, 200, (-2i8) as u8])[0] < 0.2);
    }
}
