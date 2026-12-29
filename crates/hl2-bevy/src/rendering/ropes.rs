//! Ropes and cables (`move_rope` / `keyframe_rope`), ported from Source SDK `game/client/c_rope.cpp`
//! and `materialsystem/stdshaders/cable_ps2x.fxc`.
//!
//! Each settled rope builds one shared camera-facing polyline strip mesh (plus a translucent
//! `_back` strip when `<RopeMaterial>_back.vmt` exists for Source's fake anti-aliasing). Distant
//! still ropes cost zero CPU per frame; ropes within `rope_wind_dist` of the active camera or
//! with parented endpoints moving update their vertex positions and tangents in place.

use crate::coords::source_to_bevy;
use anyhow::{Context, Result};
use bevy::{
    asset::{Asset, Assets, Handle, RenderAssetUsages},
    camera::{primitives::Aabb, visibility::RenderLayers},
    image::Image,
    light::NotShadowCaster,
    math::Vec3,
    mesh::{Indices, Mesh, Mesh3d, PrimitiveTopology, VertexAttributeValues},
    pbr::{Material, MaterialPipeline, MaterialPipelineKey, MeshMaterial3d},
    prelude::{AlphaMode, Component, GlobalTransform, Query, Res, ResMut, Transform, With},
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};
use hl2_simulation::ropes::{
    Gusts, REST_THRESHOLD, RopeSim, RopeSpec, STEP, WIND_DIST, extract_ropes, spline, v_step,
};
use source_assets::{vpk::Vfs, vtf};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub(crate) struct RopeParams {
    pub width: f32,
    pub back: f32,
    pub has_normal_map: f32,
    pub has_back: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum RopeAlpha {
    Opaque,
    Mask,
    Blend,
}

impl From<AlphaMode> for RopeAlpha {
    fn from(mode: AlphaMode) -> Self {
        match mode {
            AlphaMode::Blend => Self::Blend,
            AlphaMode::Mask(_) => Self::Mask,
            _ => Self::Opaque,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct RopeMaterialKey {
    alpha: RopeAlpha,
}

impl From<&RopeMaterial> for RopeMaterialKey {
    fn from(m: &RopeMaterial) -> Self {
        Self {
            alpha: m.alpha.into(),
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
#[bind_group_data(RopeMaterialKey)]
pub(crate) struct RopeMaterial {
    #[uniform(0)]
    pub params: RopeParams,
    #[texture(1)]
    #[sampler(2)]
    pub base: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub normal: Handle<Image>,
    pub alpha: AlphaMode,
}

impl Material for RopeMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/rope.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/rope.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.alpha
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> std::result::Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        crate::rendering::shader_variants::tag(descriptor);
        Ok(())
    }
}

#[derive(Default, Clone, serde::Serialize)]
pub(crate) struct RopeReport {
    pub count: usize,
    pub strips: usize,
    pub errors: Vec<String>,
}

struct MaterialStrip {
    base: Vec<vtf::Image>,
    normal: Option<Vec<vtf::Image>>,
    alpha: AlphaMode,
    full_height: f32,
}

struct PreparedMaterial {
    main: MaterialStrip,
    back: Option<MaterialStrip>,
}

#[derive(Default)]
pub(crate) struct PreparedRopes {
    materials: Vec<PreparedMaterial>,
    ropes: Vec<PreparedRope>,
    report: RopeReport,
}

struct PreparedRope {
    spec: RopeSpec,
    v: Vec<f32>,
    material_index: usize,
}

impl PreparedRopes {
    pub(crate) fn load(vfs: &Vfs, world: &modkit_core::World, picmip: i32) -> Self {
        let specs = extract_ropes(world);
        let mut prepared = Self::default();
        if specs.is_empty() {
            return prepared;
        }
        let mut cache: BTreeMap<String, Option<usize>> = BTreeMap::new();
        for spec in specs {
            let mat_idx = match cache.get(&spec.material) {
                Some(idx) => *idx,
                None => {
                    let loaded = match load_rope_material(vfs, &spec.material, picmip) {
                        Ok(m) => {
                            let idx = prepared.materials.len();
                            prepared.materials.push(m);
                            Some(idx)
                        }
                        Err(err) => {
                            prepared
                                .report
                                .errors
                                .push(format!("{}: {err:#}", spec.material));
                            None
                        }
                    };
                    cache.insert(spec.material.clone(), loaded);
                    loaded
                }
            };
            let Some(material_index) = mat_idx else {
                continue;
            };
            let mat = &prepared.materials[material_index];
            let dv = v_step(
                spec.span,
                spec.slack,
                spec.sim.nodes.len(),
                spec.sim.subdiv,
                spec.texture_scale,
                mat.main.full_height,
            );
            let v: Vec<f32> = (0..spec.points.len()).map(|i| dv * i as f32).collect();
            prepared.report.strips += 1 + usize::from(mat.back.is_some());
            prepared.ropes.push(PreparedRope {
                spec,
                v,
                material_index,
            });
        }
        prepared.report.count = prepared.ropes.len();
        prepared
    }

    /// Forget temporary entity numbers, both the link itself and its endpoint parents.
    pub(crate) fn untie(&mut self, from: usize) {
        for rope in &mut self.ropes {
            rope.spec.source = rope.spec.source.filter(|&id| id < from);
            let held = &mut rope.spec.parents;
            held.iter_mut().for_each(|p| *p = p.filter(|&p| p < from));
        }
    }

    pub(crate) fn report(&self) -> &RopeReport {
        &self.report
    }
}

fn read_vtf_mip(vfs: &Vfs, path: &str, picmip: i32) -> Result<(Vec<vtf::Image>, f32)> {
    let norm = path
        .trim()
        .replace('\\', "/")
        .trim_end_matches(".vtf")
        .trim_start_matches("materials/")
        .to_owned();
    let bytes = vfs
        .read(&format!("materials/{norm}.vtf"))?
        .with_context(|| format!("missing rope VTF materials/{norm}.vtf"))?;
    let full_height = u16::from_le_bytes([
        *bytes.get(18).context("truncated VTF height")?,
        *bytes.get(19).context("truncated VTF height")?,
    ]);
    let chain = vtf::decode_frame_mips_picmip(&bytes, 1024, picmip, 16 * 1024 * 1024)?
        .into_iter()
        .next()
        .context("rope VTF has no frames")?;
    Ok((chain, f32::from(full_height.max(1))))
}

fn load_strip(vfs: &Vfs, material: &str, picmip: i32, is_back: bool) -> Result<MaterialStrip> {
    let base_name = vfs
        .base_texture(material)?
        .with_context(|| format!("rope material {material} missing $basetexture"))?;
    let (base, full_height) = read_vtf_mip(vfs, &base_name, picmip)?;
    let normal = vfs
        .material_value(material, "$bumpmap")?
        .and_then(|p| read_vtf_mip(vfs, &p, picmip).ok())
        .map(|(chain, _)| chain);
    let flag = |key: &str| {
        vfs.material_value(material, key)
            .ok()
            .flatten()
            .is_some_and(|v| v.trim() == "1")
    };
    let alpha = if is_back || flag("$translucent") {
        AlphaMode::Blend
    } else if flag("$alphatest") {
        AlphaMode::Mask(0.5)
    } else {
        AlphaMode::Opaque
    };
    Ok(MaterialStrip {
        base,
        normal,
        alpha,
        full_height,
    })
}

fn load_rope_material(vfs: &Vfs, material: &str, picmip: i32) -> Result<PreparedMaterial> {
    let main = load_strip(vfs, material, picmip, false)?;
    let back_name = format!("{material}_back");
    let back = if vfs.read(&format!("materials/{back_name}.vmt"))?.is_some() {
        load_strip(vfs, &back_name, picmip, true).ok()
    } else {
        None
    };
    Ok(PreparedMaterial { main, back })
}

type StripHandles = (Handle<Image>, Handle<Image>, bool, AlphaMode);

fn strip_handles(
    strip: &MaterialStrip,
    images: &mut Assets<Image>,
    fallback: &Handle<Image>,
    filtering: hl2_ui::config::Filtering,
    plain_materials: bool,
) -> StripHandles {
    let base = images.add(super::material::mip_image_with_format(
        &strip.base,
        filtering,
        true,
    ));
    let (normal, has_normal) = match strip.normal.as_ref().filter(|_| !plain_materials) {
        Some(chain) => (
            images.add(super::material::mip_image_with_format(
                chain, filtering, false,
            )),
            true,
        ),
        None => (fallback.clone(), false),
    };
    (base, normal, has_normal, strip.alpha)
}

fn compute_aabb(positions: &[[f32; 3]], width: f32) -> Aabb {
    if positions.is_empty() {
        return Aabb::default();
    }
    let mut lo = bevy::math::Vec3A::splat(f32::INFINITY);
    let mut hi = bevy::math::Vec3A::splat(f32::NEG_INFINITY);
    for p in positions {
        let v = bevy::math::Vec3A::from_array(*p);
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let pad = bevy::math::Vec3A::splat(width.max(4.0));
    Aabb::from_min_max(Vec3::from(lo - pad), Vec3::from(hi + pad))
}

fn build_rope_mesh(
    points: &[glam::Vec3],
    v: &[f32],
    light: &[glam::Vec3],
    width: f32,
) -> (Mesh, Aabb) {
    let n = points.len();
    let bevy_pts: Vec<Vec3> = points
        .iter()
        .map(|p| source_to_bevy(Vec3::from_array(p.to_array())))
        .collect();
    let mut positions = Vec::with_capacity(n * 2);
    let mut directions = Vec::with_capacity(n * 2);
    let mut uvs = Vec::with_capacity(n * 2);
    let mut colors = Vec::with_capacity(n * 2);
    for i in 0..n {
        let before = bevy_pts[i.saturating_sub(1)];
        let after = bevy_pts[(i + 1).min(n - 1)];
        let dir = (after - before).normalize_or(Vec3::X).to_array();
        let l = light.get(i).copied().unwrap_or(glam::Vec3::ONE);
        let pos = bevy_pts[i].to_array();
        let tc_v = v.get(i).copied().unwrap_or(0.0);
        for u in [0.0, 1.0] {
            positions.push(pos);
            directions.push(dir);
            uvs.push([u, tc_v]);
            colors.push([l.x, l.y, l.z, 1.0]);
        }
    }
    let mut indices = Vec::with_capacity(n.saturating_sub(1) * 6);
    for i in 0..n.saturating_sub(1) as u32 {
        let (a, b, c, d) = (i * 2, i * 2 + 1, i * 2 + 2, i * 2 + 3);
        indices.extend([a, c, b, b, c, d]);
    }
    let aabb = compute_aabb(&positions, width);
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, directions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    (mesh, aabb)
}

fn update_rope_mesh(mesh: &mut Mesh, points: &[glam::Vec3], width: f32) -> Option<Aabb> {
    let n = points.len();
    let bevy_pts: Vec<Vec3> = points
        .iter()
        .map(|p| source_to_bevy(Vec3::from_array(p.to_array())))
        .collect();
    let aabb = {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        else {
            return None;
        };
        if positions.len() != n * 2 {
            return None;
        }
        for (i, pt) in bevy_pts.iter().enumerate() {
            let arr = pt.to_array();
            positions[i * 2] = arr;
            positions[i * 2 + 1] = arr;
        }
        compute_aabb(positions, width)
    };
    if let Some(VertexAttributeValues::Float32x3(normals)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
        && normals.len() == n * 2
    {
        for i in 0..n {
            let before = bevy_pts[i.saturating_sub(1)];
            let after = bevy_pts[(i + 1).min(n - 1)];
            let dir = (after - before).normalize_or(Vec3::X).to_array();
            normals[i * 2] = dir;
            normals[i * 2 + 1] = dir;
        }
    }
    Some(aabb)
}

#[derive(Clone, Copy)]
pub(crate) struct RopeEnd {
    entity: usize,
    local: glam::Vec3,
}

#[derive(Component)]
pub(crate) struct RopeMotion {
    source: Option<usize>,
    other_strip: Option<bevy::prelude::Entity>,
    sim: RopeSim,
    gusts: Gusts,
    mesh: Handle<Mesh>,
    width: f32,
    pending: f32,
    resting: bool,
    background: bool,
    ends: [Option<RopeEnd>; 2],
}

pub(crate) fn install(
    prepared: PreparedRopes,
    initial_poses: Vec<(glam::Vec3, glam::Quat)>,
    (filtering, budget): hl2_ui::config::TextureSampling,
    commands: &mut bevy::ecs::system::Commands,
) {
    if prepared.ropes.is_empty() {
        return;
    }
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        let fallback = world.resource_mut::<Assets<Image>>().add(super::image(
            1,
            1,
            vec![128, 128, 255, 255],
            true,
        ));
        let mut uploaded = Vec::with_capacity(prepared.materials.len());
        world.resource_scope(|_world, mut images: bevy::prelude::Mut<Assets<Image>>| {
            for m in &prepared.materials {
                let main = strip_handles(
                    &m.main,
                    &mut images,
                    &fallback,
                    filtering,
                    budget.plain_materials,
                );
                let back = m.back.as_ref().map(|b| {
                    strip_handles(b, &mut images, &fallback, filtering, budget.plain_materials)
                });
                uploaded.push((main, back));
            }
        });
        for (i, rope) in prepared.ropes.into_iter().enumerate() {
            let (mesh_asset, aabb) = build_rope_mesh(
                &rope.spec.points,
                &rope.v,
                &rope.spec.point_light,
                rope.spec.width,
            );
            let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh_asset);
            let (ref main, ref back) = uploaded[rope.material_index];
            let has_back = back.is_some();
            let last_node = rope.spec.sim.nodes.len() - 1;
            let ends = [
                make_end(rope.spec.parents[0], rope.spec.sim.nodes[0], &initial_poses),
                make_end(
                    rope.spec.parents[1],
                    rope.spec.sim.nodes[last_node],
                    &initial_poses,
                ),
            ];
            let mut spawn_strip = |(base, normal, has_normal, alpha): &StripHandles, is_back| {
                let material = world
                    .resource_mut::<Assets<RopeMaterial>>()
                    .add(RopeMaterial {
                        params: RopeParams {
                            width: rope.spec.width,
                            back: f32::from(is_back),
                            has_normal_map: f32::from(*has_normal),
                            has_back: f32::from(has_back),
                        },
                        base: base.clone(),
                        normal: normal.clone(),
                        alpha: *alpha,
                    });
                let mut e = world.spawn((
                    crate::campaign::MapOwned,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material),
                    Transform::IDENTITY,
                    aabb,
                    NotShadowCaster,
                ));
                if rope.spec.background {
                    e.insert((RenderLayers::layer(4), crate::sky::SkyDraw));
                } else {
                    e.insert(RenderLayers::layer(0));
                }
                e.id()
            };
            let rear = back.as_ref().map(|strip| spawn_strip(strip, true));
            let front = spawn_strip(main, false);
            world.entity_mut(rear.unwrap_or(front)).insert(RopeMotion {
                source: rope.spec.source,
                other_strip: rear.map(|_| front),
                sim: rope.spec.sim,
                gusts: Gusts::new(i as u64 + 1),
                mesh,
                width: rope.spec.width,
                pending: 0.0,
                resting: true,
                background: rope.spec.background,
                ends,
            });
        }
    });
}

fn make_end(
    parent: Option<usize>,
    node: glam::Vec3,
    poses: &[(glam::Vec3, glam::Quat)],
) -> Option<RopeEnd> {
    let entity = parent?;
    let (origin, rotation) = *poses.get(entity)?;
    let local = rotation.inverse() * (node - origin);
    Some(RopeEnd { entity, local })
}

fn follow_ends(
    r: &mut RopeMotion,
    game: &crate::gameplay::Gameplay,
    sim: &crate::simulation::Simulation,
    blend: Option<&crate::tick_blend::TickBlend>,
) {
    let last = r.sim.nodes.len() - 1;
    for (slot, node_idx) in [(0, 0), (1, last)] {
        let Some(end) = r.ends[slot] else {
            continue;
        };
        let Some((origin, rotation)) = crate::tick_blend::drawn_pose(game, sim, blend, end.entity)
        else {
            continue;
        };
        let pin = origin + rotation * end.local;
        if (pin - r.sim.nodes[node_idx]).abs().max_element() > 0.1 {
            r.sim.nodes[node_idx] = pin;
            r.resting = false;
        }
    }
}

/// A link dies with its starting keyframe, even when both endpoint parents survive.
fn retire_killed(
    commands: &mut bevy::prelude::Commands,
    scene: &hl2_simulation::entities::Scene,
    source: Option<usize>,
    strip: bevy::prelude::Entity,
    other: Option<bevy::prelude::Entity>,
) -> bool {
    if source
        .and_then(|id| scene.states.get(id))
        .is_none_or(|s| !s.killed)
    {
        return false;
    }
    commands.entity(strip).try_despawn();
    if let Some(id) = other {
        commands.entity(id).try_despawn();
    }
    true
}

pub(crate) fn present_ropes(
    (time, blend, console): (
        Res<bevy::prelude::Time>,
        crate::tick_blend::Blend,
        Option<Res<crate::ui_host::Console>>,
    ),
    (game, sim): (
        Option<Res<crate::gameplay::Gameplay>>,
        Option<Res<crate::simulation::Simulation>>,
    ),
    cameras: Query<&GlobalTransform, With<crate::FlyCamera>>,
    mut ropes: Query<(bevy::prelude::Entity, &mut RopeMotion, &mut Aabb)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: bevy::prelude::Commands,
) {
    if ropes.is_empty() {
        return;
    }
    let Some(eye_bevy) = cameras.iter().next().map(|c| c.translation()) else {
        return;
    };
    let eye = glam::Vec3::new(eye_bevy.x, -eye_bevy.z, eye_bevy.y);
    let wind_dist = console
        .as_deref()
        .map_or(WIND_DIST, |c| c.source.rope_wind_dist);
    let dt = time.delta_secs().min(0.1);
    let game = game.as_deref();
    let sim = sim.as_deref();
    let blend = blend.as_deref();
    for (strip, mut r, mut aabb) in &mut ropes {
        if let Some(game) = game
            && retire_killed(&mut commands, &game.scene, r.source, strip, r.other_strip)
        {
            continue;
        }
        if let (Some(game), Some(sim)) = (game, sim) {
            follow_ends(&mut r, game, sim, blend);
        }
        let windy = !r.background && r.sim.in_wind(eye, wind_dist);
        if !windy && r.resting {
            continue;
        }
        r.pending += dt;
        while r.pending >= STEP {
            r.pending -= STEP;
            let wind = if windy {
                r.gusts.advance(STEP)
            } else {
                glam::Vec3::ZERO
            };
            let gravity = r.sim.gravity;
            let moved = r.sim.step(gravity + wind);
            r.resting = !windy && moved <= REST_THRESHOLD;
            if r.resting {
                r.pending = 0.0;
                break;
            }
        }
        let alpha = if r.resting {
            1.0
        } else {
            (r.pending / STEP).clamp(0.0, 1.0)
        };
        let nodes: Vec<glam::Vec3> = r
            .sim
            .previous
            .iter()
            .zip(&r.sim.nodes)
            .map(|(q, p)| q.lerp(*p, alpha))
            .collect();
        let points: Vec<glam::Vec3> = spline(&nodes, r.sim.subdiv, r.sim.barbed)
            .into_iter()
            .map(|(p, ..)| p)
            .collect();
        let handle = r.mesh.clone();
        if let Some(mut mesh) = meshes.get_mut(&handle)
            && let Some(new_aabb) = update_rope_mesh(&mut mesh, &points, r.width)
        {
            *aabb = new_aabb;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothing_uses_complementary_coverage_on_one_outline() {
        let shader = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/shaders/rope.wesl"
        ));
        let (vertex, fragment) = shader.split_once("@fragment").unwrap();
        let (_, smooth) = vertex.split_once("@if(!MULTISAMPLED)").unwrap();
        // A second width lets the transparent material cross the core in depth.
        assert!(!smooth.contains("params.back"));
        assert!(fragment.contains("covered = !inside;"));
        assert!(fragment.contains("covered = inside;"));
        assert!(fragment.contains("if !covered { discard; }"));
    }

    #[test]
    fn build_and_update_rope_mesh_keeps_strip_topology_and_updates_positions() {
        let pts = vec![
            glam::Vec3::new(0.0, 0.0, 100.0),
            glam::Vec3::new(50.0, 0.0, 80.0),
            glam::Vec3::new(100.0, 0.0, 100.0),
        ];
        let v = vec![0.0, 0.5, 1.0];
        let light = vec![glam::Vec3::ONE; 3];
        let (mut mesh, _) = build_rope_mesh(&pts, &v, &light, 2.0);
        assert_eq!(mesh.count_vertices(), 6);

        let moved = vec![
            glam::Vec3::new(0.0, 0.0, 100.0),
            glam::Vec3::new(50.0, 10.0, 75.0),
            glam::Vec3::new(100.0, 0.0, 100.0),
        ];
        let aabb = update_rope_mesh(&mut mesh, &moved, 2.0).expect("updated");
        assert!(aabb.half_extents.y > 10.0);
        // Both coverage tests need the same unbroken 0..1 cross-section after motion.
        let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("rope UVs");
        };
        assert_eq!(uv.len(), v.len() * 2);
        for (&pair, along) in uv.as_chunks::<2>().0.iter().zip(v) {
            assert_eq!(pair, [[0.0, along], [1.0, along]]);
        }
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        assert_eq!(pos[2], [50.0, 75.0, -10.0]);
        assert_eq!(pos[3], [50.0, 75.0, -10.0]);
    }

    #[test]
    fn kill_retires_both_strips_only_for_the_removed_link() {
        let mut map = modkit_core::World::default();
        map.entities.resize(
            2,
            modkit_core::Entity {
                properties: Vec::new(),
            },
        );
        let mut scene = hl2_simulation::entities::Scene::new(&map);
        scene.states[1].killed = true;
        let mut world = bevy::prelude::World::new();
        for (source, killed) in [(Some(0), false), (Some(1), true), (None, false)] {
            for paired in [false, true] {
                let strip = world.spawn_empty().id();
                let other = paired.then(|| world.spawn_empty().id());
                assert_eq!(
                    retire_killed(&mut world.commands(), &scene, source, strip, other),
                    killed
                );
                world.flush();
                assert_eq!(world.get_entity(strip).is_err(), killed);
                if let Some(id) = other {
                    assert_eq!(world.get_entity(id).is_err(), killed);
                }
            }
        }
    }
}
