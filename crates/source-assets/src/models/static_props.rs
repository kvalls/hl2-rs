use super::rotation;
use crate::vpk::Vfs;
use anyhow::{Context, Result};
use glam::{Mat3, Vec3};
use modkit_core::{ModelInstance, Surface, Vertex, World};
use std::collections::BTreeMap;

pub(super) type PropBatchKey = (String, Option<usize>, bool, Option<usize>);

pub(super) fn nearest_cubemap(origins: &[Vec3], point: Vec3) -> Option<usize> {
    origins
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            a.distance_squared(point)
                .total_cmp(&b.distance_squared(point))
        })
        .map(|(index, _)| index)
}

pub(super) fn append_static_prop_surfaces(
    world: &World,
    index: usize,
    instance: &ModelInstance,
    illumination: modkit_core::lighting::ModelIllumination,
    root: &[Surface],
    batches: &mut BTreeMap<PropBatchKey, Surface>,
) {
    let rotate = rotation(instance.angles);
    let probe = prop_probe_origin(world, index, rotate, illumination.position);
    let cubemap = nearest_cubemap(&world.cubemap_origins, probe);
    // Static props without baked vertex lighting use the light cache at their
    // illumination origin; evaluate it once per vertex here.
    let light = world.lighting.as_deref().map(|data| {
        let mut state = data.state_at(probe);
        if illumination.ambient_boost() {
            data.boost(&mut state, probe);
        }
        state
    });
    for surface in root {
        let out = batches
            .entry((
                surface.material.clone(),
                surface.lightmap,
                instance.background,
                cubemap,
            ))
            .or_insert_with(|| Surface {
                flex_source: None,
                background: instance.background,
                material: surface.material.clone(),
                lightmap: surface.lightmap,
                vertices: Vec::new(),
                indices: Vec::new(),
            });
        let base = out.vertices.len() as u32;
        out.vertices.extend(surface.vertices.iter().map(|v| {
            let position = instance.origin + rotate * (v.position * instance.scale);
            let normal = (rotate * v.normal).normalize_or_zero();
            Vertex {
                position,
                normal,
                color: light
                    .as_ref()
                    .map_or(v.color, |state| lit_color(state, position, normal)),
                ..v.clone()
            }
        }));
        out.indices.extend(surface.indices.iter().map(|i| base + i));
    }
}

pub(super) fn prop_probe_origin(
    world: &World,
    index: usize,
    rotate: Mat3,
    illumination: Vec3,
) -> Vec3 {
    world
        .static_prop_lighting_origins
        .get(&index)
        .copied()
        .unwrap_or_else(|| {
            let prop = &world.model_instances[index];
            prop.origin + rotate * (illumination * prop.scale)
        })
}

/// Linear vertex lighting as a gamma-encoded byte color (the world shader
/// multiplies gamma-space texels, then linearizes).
pub fn lit_color(
    state: &modkit_core::lighting::LightState,
    position: Vec3,
    normal: Vec3,
) -> [u8; 4] {
    let light = if normal == Vec3::ZERO {
        state.ambient.iter().copied().sum::<Vec3>() / 6.
    } else {
        state.vertex_light(position, normal, false)
    };
    let byte = |c: f32| (c.max(0.).powf(1. / 2.2) * 255.).round().min(255.) as u8;
    [byte(light.x), byte(light.y), byte(light.z), 255]
}

/// studiohdr_t illumposition (offset 92) and flags (offset 152).
pub fn read_illumination(
    vfs: &Vfs,
    model: &str,
) -> Result<modkit_core::lighting::ModelIllumination> {
    let mdl = vfs.read(model)?.context("model missing")?;
    super::geometry::studio_illumination(&mdl)
}
