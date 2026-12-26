//! Worldspawn detail atlas and static batches for upright grass and weeds. The sprites that
//! switchable lights reach (`style_count`) are lit as if those lights were on.
use anyhow::Context;
use bevy::{
    asset::{Asset, Assets, Handle, RenderAssetUsages},
    camera::{primitives::Aabb, visibility::VisibilityRange},
    ecs::{entity::Entity, schedule::IntoScheduleConfigs, system::Commands},
    image::Image,
    light::NotShadowCaster,
    math::{Vec2, Vec3, Vec4},
    mesh::{Indices, Mesh, Mesh3d, PrimitiveTopology, VertexAttributeValues},
    pbr::{Material, MeshMaterial3d},
    prelude::{
        Added, AlphaMode, Component, DetectChangesMut, Local, Query, Res, ResMut, Visibility, With,
    },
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

    /// Keeps the meshes where `clear_bare_ground` reads them, for a map that extensions may change.
    pub(crate) fn follow_edits(&mut self) {
        for batch in &mut self.batches {
            batch.mesh.asset_usage = RenderAssetUsages::default();
        }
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
        let indices = quads(&self.positions, centre, &[]);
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

/// The triangles of the sprites, four vertices each at their origin less `centre`, that grow
/// outside the `bare` boxes (Source units).
fn quads(positions: &[[f32; 3]], centre: Vec3, bare: &[[glam::Vec3; 2]]) -> Vec<u32> {
    let grows = |at: &[f32; 3]| {
        let at = crate::coords::bevy_to_source(Vec3::from_array(*at) + centre);
        let at = glam::Vec3::from_array(at.to_array());
        let inside = |[min, max]: &[glam::Vec3; 2]| at.cmpge(*min).all() && at.cmple(*max).all();
        !bare.iter().any(inside)
    };
    let sprites = positions.iter().step_by(4).enumerate();
    sprites
        .filter(|(_, at)| grows(at))
        .flat_map(|(quad, _)| {
            let n = quad as u32 * 4;
            [n, n + 1, n + 2, n, n + 2, n + 3]
        })
        .collect()
}

/// A leaf's sprites in the world.
#[derive(Component)]
pub(crate) struct DetailBatch;

/// Keeps the sprites in step with the map's ground.
pub(crate) fn plugin(app: &mut bevy::app::App) {
    app.add_systems(
        bevy::app::PostUpdate,
        clear_bare_ground
            .after(crate::world_swap::poll)
            .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
    );
}

/// Takes out the sprites on ground a map edit changed, and puts back those of an edit undone.
/// It only compares the boxes while they stay the same.
fn clear_bare_ground(
    game: Option<Res<crate::gameplay::Gameplay>>,
    batches: Query<(Entity, &Mesh3d, &Transform, &mut Visibility), With<DetailBatch>>,
    new: Query<(), Added<DetailBatch>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut last: Local<Vec<[glam::Vec3; 2]>>,
    mut commands: Commands,
) {
    let Some(game) = game else {
        return;
    };
    let bare = &game.world.bare;
    if *last == *bare && (bare.is_empty() || new.is_empty()) {
        return;
    }
    last.clone_from(bare);
    for (batch, mesh, place, mut visible) in batches {
        let Some(VertexAttributeValues::Float32x3(positions)) = meshes
            .get(&mesh.0)
            .and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
        else {
            continue;
        };
        let left = quads(positions, place.translation, bare);
        // A mesh without triangles is not drawn at all, wherever it is seen from.
        if left.is_empty() {
            visible.set_if_neq(Visibility::Hidden);
            commands
                .entity(batch)
                .remove::<crate::visibility::PvsDraw>();
        } else {
            visible.set_if_neq(Visibility::Inherited);
            commands
                .entity(batch)
                .insert_if_new(crate::visibility::PvsDraw::default());
        }
        let shown = meshes.get(&mesh.0).and_then(Mesh::indices);
        if left.is_empty() || matches!(shown, Some(Indices::U32(shown)) if *shown == left) {
            continue;
        }
        if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
            mesh.insert_indices(Indices::U32(left));
        }
    }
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
                DetailBatch,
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
    fn grass_goes_from_bare_ground_and_comes_back() {
        // Source (10, 20, 0) and (40, 20, 0), four vertices each, less the batch's centre.
        let centre = Vec3::new(25., 0., -20.);
        let sprite = |x: f32| [[x - 25., 0., 0.]; 4];
        let positions = [sprite(10.), sprite(40.)].concat();
        assert_eq!(
            quads(&positions, centre, &[]),
            [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]
        );
        let around = |x: f32| {
            [
                glam::Vec3::new(x, 19., -1.),
                glam::Vec3::new(x + 2., 21., 1.),
            ]
        };
        assert_eq!(quads(&positions, centre, &[around(9.)]), [4, 5, 6, 4, 6, 7]);
        assert!(quads(&positions, centre, &[around(9.), around(39.)]).is_empty());
        let below = [glam::Vec3::splat(-100.), glam::Vec3::new(100., 100., -2.)];
        assert_eq!(quads(&positions, centre, &[below]).len(), 12);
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

    #[test]
    fn a_switchable_light_in_reach_brightens_a_sprite() {
        let style = source_assets::details::DetailStyle {
            lighting: [64, 0, 0, 0],
            style: 32,
        };
        let details = DetailProps {
            styles_ldr: vec![style],
            ..Default::default()
        };
        let mut instance = DetailInstance {
            origin: glam::Vec3::ZERO,
            angles: glam::Vec3::ZERO,
            index: 0,
            leaf: 0,
            lighting: [64, 64, 64, 0],
            style_first: 0,
            style_count: 0,
            sway: 0,
            shape_angle: 0,
            shape_size: 0,
            orientation: 0,
            kind: 1,
            scale: 1.,
        };
        let own = sprite_color(&details, &instance);
        instance.style_count = 1;
        let lit = sprite_color(&details, &instance);
        assert!(
            (lit[0] / own[0] - 2.).abs() < 0.05 && lit[1..] == own[1..],
            "{own:?} {lit:?}"
        );
    }
}
