use super::rotation;
use crate::vpk::Vfs;
use anyhow::{Context, Result};
use glam::{Mat3, Vec2, Vec3};
use modkit_core::{lighting::PropLamps, ModelInstance, Surface, Vertex, World};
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

/// Flatten a VHV's strip-group records into owned gamma-space RGBA colors.
fn baked_color_table(lighting: &crate::vhv::VertexLighting<'_>) -> Vec<Vec<[u8; 4]>> {
    lighting
        .meshes
        .iter()
        .map(|mesh| mesh.colors().map(|[r, g, b]| [r, g, b, 255]).collect())
        .collect()
}

/// Look up one baked vertex color. `source` is the (VHV record ordinal,
/// strip-group vertex index) pair recorded by the geometry reader. Anything
/// missing falls back to the probe light cache.
fn baked_color(table: Option<&[Vec<[u8; 4]>]>, source: Option<(u32, u16)>) -> Option<[u8; 4]> {
    let (ordinal, index) = source?;
    let table = table?;
    let mesh = table.get(usize::try_from(ordinal).ok()?)?;
    mesh.get(usize::from(index)).copied()
}

/// The per-model geometry and VHV lookup context for one static prop.
pub(super) struct StaticPropGeometry<'a> {
    pub illumination: modkit_core::lighting::ModelIllumination,
    pub checksum: u32,
    pub vfs: &'a Vfs,
    pub root: &'a [Surface],
    /// The lamps of the map's static props so far.
    pub lamps: &'a mut PropLamps,
    pub light: Option<&'a crate::bsp::prop_light::PropLight<'a>>,
}

/// The map's surfaces with its static props in them, the cube map of each, and the props' lamps.
pub(super) fn store(world: &mut World, batches: BTreeMap<PropBatchKey, Surface>, lamps: PropLamps) {
    world.prop_lamps = lamps;
    world.surface_cubemap_probes.clear();
    world.surfaces = Vec::with_capacity(batches.len());
    for ((_, _, _, cubemap), surface) in batches {
        let surface_index = world.surfaces.len();
        if let Some(origin) = cubemap.and_then(|c| world.cubemap_origins.get(c).copied()) {
            world.surface_cubemap_probes.insert(surface_index, origin);
        }
        world.surfaces.push(surface);
    }
    if !world.removed_static_props.is_empty() {
        drop_removed(world);
    }
}

pub(super) fn append_static_prop_surfaces(
    world: &World,
    index: usize,
    instance: &ModelInstance,
    geometry: StaticPropGeometry<'_>,
    batches: &mut BTreeMap<PropBatchKey, Surface>,
) {
    let StaticPropGeometry {
        illumination,
        checksum,
        vfs,
        root,
        lamps,
        light: sampler,
    } = geometry;
    let rotate = rotation(instance.angles);
    let probe = prop_probe_origin(world, index, rotate, illumination.position);
    let cubemap = nearest_cubemap(&world.cubemap_origins, probe);
    // The pak-mounted VFS holds one VHV per BSP static-prop ordinal. Both
    // locals live for this call so the parsed records can borrow the bytes.
    let vhv_bytes = vfs.read(&format!("sp_{index}.vhv")).ok().flatten();
    let baked = vhv_bytes
        .as_deref()
        .and_then(|data| crate::vhv::parse(data).ok())
        .filter(|lighting| lighting.checksum == checksum);
    // A valid VHV already includes the reflected light. Styled lamps are drawn separately.
    let mut light_uv = Vec2::ZERO;
    let light = world.lighting.as_deref().map(|data| {
        let ambient = sampler
            .filter(|_| baked.is_none())
            .and_then(|s| s.ambient(data, probe));
        let reach = data.reach_with_ambient(probe, ambient);
        light_uv = lamps.list(&reach);
        let mut state = reach.steady().clone();
        if illumination.ambient_boost() {
            data.boost(&mut state, probe);
        }
        state
    });
    let baked_colors = baked.as_ref().map(baked_color_table);
    for surface in root {
        let material = match instance.look.is_empty() {
            true => surface.material.clone(),
            false => modkit_core::look::carry(&instance.look, &surface.material),
        };
        let out = batches
            .entry((
                material.clone(),
                surface.lightmap,
                instance.background,
                cubemap,
            ))
            .or_insert_with(|| Surface {
                flex_source: None,
                background: instance.background,
                material,
                lightmap: surface.lightmap,
                vertices: Vec::new(),
                indices: Vec::new(),
            });
        let base = out.vertices.len() as u32;
        out.vertices
            .extend(surface.vertices.iter().enumerate().map(|(vi, v)| {
                let position = instance.origin + rotate * (v.position * instance.scale);
                let normal = (rotate * v.normal).normalize_or_zero();
                let source = surface
                    .flex_source
                    .as_ref()
                    .and_then(|flex| flex.baked_vertices.get(vi).copied());
                let color = baked_color(baked_colors.as_deref(), source).unwrap_or_else(|| {
                    light
                        .as_ref()
                        .map_or(v.color, |state| lit_color(state, position, normal))
                });
                Vertex {
                    position,
                    normal,
                    color,
                    light_uv,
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

/// Takes the removed static props out, once the rest have been matched with their baked
/// lighting by number.
pub(super) fn drop_removed(world: &mut modkit_core::World) {
    let removed = std::mem::take(&mut world.removed_static_props);
    let mut index = 0;
    world.model_instances.retain(|_| {
        index += 1;
        !removed.contains(&(index - 1))
    });
    let origins = std::mem::take(&mut world.static_prop_lighting_origins);
    world.static_prop_lighting_origins = (origins.into_iter())
        .filter(|(index, _)| !removed.contains(index))
        .map(|(index, origin)| (index - removed.range(..index).count(), origin))
        .collect();
}

#[cfg(test)]
mod tests {
    use super::{baked_color, baked_color_table};

    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn owned_station03_window_probe() {
        let vfs = crate::vpk::Vfs::mount(&crate::install::discover().unwrap()).unwrap();
        let bytes = vfs.read("maps/d1_trainstation_03.bsp").unwrap().unwrap();
        let bsp = crate::bsp::Bsp::parse_with(&bytes, true).unwrap();
        let data = bsp.model_lighting_with(true).unwrap();
        let prop = &bsp.static_props[39];
        let levels =
            super::super::geometry::read_model_levels(&vfs, &prop.model, prop.skin, prop.body, 0)
                .unwrap();
        let rotation = super::rotation(prop.angles);
        let point = prop.origin + rotation * (levels.illumination.position * prop.scale);
        let leaf = data.reach(point);
        let sampler = crate::bsp::prop_light::PropLight::new(&bsp);
        let cube = sampler.ambient(&data, point).unwrap();
        let prop_light = data.reach_with_ambient(point, Some(cube));
        let sun = data
            .lights
            .iter()
            .find(|l| l.kind == modkit_core::lighting::EmitType::Sky)
            .unwrap();
        assert!(!data.sees_sky(point, -sun.normal));
        let window = prop_light.steady().ambient;
        eprintln!("static {window:?}, leaf {:?}", leaf.steady().ambient);
        assert!(window[0].x > leaf.steady().ambient[0].x);
        assert!(window[4].x > window[2].x);
    }

    #[test]
    fn baked_color_looks_up_strip_group_records() {
        let table = vec![vec![[1, 2, 3, 255], [4, 5, 6, 255]], vec![[7, 8, 9, 255]]];
        assert_eq!(
            baked_color(Some(&table), Some((0, 0))),
            Some([1, 2, 3, 255])
        );
        assert_eq!(
            baked_color(Some(&table), Some((0, 1))),
            Some([4, 5, 6, 255])
        );
        assert_eq!(
            baked_color(Some(&table), Some((1, 0))),
            Some([7, 8, 9, 255])
        );
    }

    #[test]
    fn baked_color_falls_back_on_missing_or_out_of_range_sources() {
        let table = vec![vec![[1, 2, 3, 255]]];
        for source in [None, Some((u32::MAX, 0)), Some((1, 0)), Some((0, 1))] {
            assert_eq!(baked_color(Some(&table), source), None);
            assert_eq!(baked_color(None, source), None);
        }
    }

    #[test]
    fn baked_color_table_flattens_vhv_records_in_file_order() {
        // The synthetic file in vhv.rs holds records with 1, 2 and 0 colors.
        let data = crate::vhv::tests::synthetic_file();
        let lighting = crate::vhv::parse(&data).unwrap();
        assert_eq!(
            baked_color_table(&lighting),
            vec![
                vec![[3, 2, 1, 255]],
                vec![[6, 5, 4, 255], [9, 8, 7, 255]],
                vec![],
            ]
        );
    }

    #[test]
    #[ignore = "requires owned Half-Life 2 installation"]
    fn owned_background_static_prop_baked_colors_reach_batch_vertices() {
        use crate::{bsp::Bsp, install, vpk::Vfs};
        use modkit_core::World;
        use std::collections::BTreeMap;

        let install = install::discover().unwrap();
        let mut vfs = Vfs::mount_game(&install, "episodic").unwrap();
        let map = vfs.read("maps/ep1_background01.bsp").unwrap().unwrap();
        let bsp = Bsp::parse(&map).unwrap();
        vfs.mount_pak(bsp.lump(40)).unwrap();

        let mut checked = 0usize;
        for (index, prop) in bsp.static_props.iter().enumerate().take(6) {
            let data = vfs.read(&format!("sp_{index}.vhv")).unwrap().unwrap();
            let lighting = crate::vhv::parse(&data).unwrap();
            let levels = super::super::geometry::read_model_levels(
                &vfs,
                &prop.model,
                prop.skin,
                prop.body,
                0,
            )
            .unwrap();
            assert_eq!(lighting.checksum, levels.checksum, "sp_{index}");

            let mut expected: BTreeMap<String, Vec<[u8; 4]>> = BTreeMap::new();
            for surface in &levels.root {
                let flex = surface.flex_source.as_ref().unwrap();
                let colors = flex.baked_vertices.iter().map(|&(ordinal, group)| {
                    let lookup = || {
                        let mesh = lighting.meshes.get(usize::try_from(ordinal).ok()?)?;
                        let [r, g, b] = mesh.colors().nth(usize::from(group))?;
                        Some([r, g, b, 255])
                    };
                    lookup().unwrap_or([180, 180, 180, 255])
                });
                expected
                    .entry(surface.material.clone())
                    .or_default()
                    .extend(colors);
            }

            let world = World {
                model_instances: vec![prop.clone()],
                static_prop_lighting_origins: [(index, prop.origin)].into_iter().collect(),
                ..Default::default()
            };
            let mut batches = BTreeMap::new();
            super::append_static_prop_surfaces(
                &world,
                index,
                prop,
                super::StaticPropGeometry {
                    illumination: levels.illumination,
                    checksum: levels.checksum,
                    vfs: &vfs,
                    root: &levels.root,
                    lamps: &mut Default::default(),
                    light: None,
                },
                &mut batches,
            );
            assert!(!batches.is_empty(), "sp_{index}");
            for batch in batches.values() {
                assert_eq!(
                    batch.vertices.iter().map(|v| v.color).collect::<Vec<_>>(),
                    expected[&batch.material],
                    "sp_{index} {}",
                    batch.material,
                );
            }
            checked += 1;
        }
        assert!(checked > 0);
    }

    /// With one prop taken out, every other one keeps its place, light and all.
    #[test]
    #[ignore = "requires owned Half-Life 2 installation"]
    fn owned_props_keep_their_light_when_one_is_removed() {
        use crate::{bsp::Bsp, install, vpk::Vfs};
        let install = install::discover().unwrap();
        let mut vfs = Vfs::mount_game(&install, "episodic").unwrap();
        let map = vfs.read("maps/ep1_background01.bsp").unwrap().unwrap();
        let bsp = Bsp::parse(&map).unwrap();
        vfs.mount_pak(bsp.lump(40)).unwrap();
        let load = |removed: Option<usize>| {
            let mut world = modkit_core::World {
                model_instances: bsp.static_props.clone(),
                removed_static_props: removed.into_iter().collect(),
                ..Default::default()
            };
            super::super::append_models_lod(&mut world, &vfs, 0);
            let mut vertices: Vec<_> = (world.surfaces.iter())
                .flat_map(|s| s.vertices.iter().map(|v| (s.material.clone(), v)))
                .map(|(m, v)| (m, v.position.to_array().map(f32::to_bits), v.color))
                .collect();
            vertices.sort();
            (world, vertices)
        };
        let (_, all) = load(None);
        let (world, rest) = load(Some(3));
        assert_eq!(world.model_instances.len(), bsp.static_props.len() - 1);
        assert!(world.removed_static_props.is_empty());
        assert_eq!(world.model_instances[3].origin, bsp.static_props[4].origin);
        assert!(!rest.is_empty() && rest.len() < all.len());
        let mut all = all.iter();
        assert!(rest.iter().all(|v| all.any(|a| a == v)));
    }

    #[test]
    fn lighting_origins_follow_their_props() {
        use glam::Vec3;
        let mut world = modkit_core::World {
            static_prop_lighting_origins: [(0, Vec3::X), (2, Vec3::Y), (5, Vec3::Z)].into(),
            removed_static_props: [1, 2].into(),
            ..Default::default()
        };
        super::drop_removed(&mut world);
        let left = [(0, Vec3::X), (3, Vec3::Z)].into();
        assert_eq!(world.static_prop_lighting_origins, left);
    }

    #[test]
    fn a_looked_static_prop_is_batched_apart_from_its_twin() {
        let root = [modkit_core::Surface {
            background: false,
            material: "a/b".into(),
            lightmap: None,
            vertices: Vec::new(),
            indices: Vec::new(),
            flex_source: None,
        }];
        let prop = |look: &str| modkit_core::ModelInstance {
            model: "m.mdl".into(),
            scale: 1.,
            look: look.into(),
            ..Default::default()
        };
        let world = modkit_core::World {
            model_instances: vec![prop(""), prop("?glow=1")],
            ..Default::default()
        };
        let mut batches = Default::default();
        for (index, instance) in world.model_instances.iter().enumerate() {
            let geometry = super::StaticPropGeometry {
                illumination: Default::default(),
                checksum: 0,
                vfs: &crate::vpk::Vfs::default(),
                root: &root,
                lamps: &mut Default::default(),
                light: None,
            };
            super::append_static_prop_surfaces(&world, index, instance, geometry, &mut batches);
        }
        let names: Vec<_> = batches.values().map(|s| s.material.as_str()).collect();
        assert_eq!(names, ["a/b", "a/b?glow=1"]);
    }

    /// The light in a prop's vertices is there whatever happens to the lamps; these it names.
    #[test]
    fn a_props_vertices_hold_its_steady_light_and_name_its_lamps() {
        use glam::{Vec2, Vec3};
        use modkit_core::lighting::{EmitType, LightLeaf, LightingData, WorldLight};
        let light = |style: i32| WorldLight {
            origin: Vec3::Z * 100.,
            intensity: Vec3::splat(2500.),
            normal: Vec3::ZERO,
            kind: EmitType::Point,
            style,
            stopdot: 0.,
            stopdot2: 0.,
            exponent: 0.,
            radius: 0.,
            attenuation: [0., 0., 1.],
            flags: 0,
        };
        let open = LightLeaf {
            contents: 0,
            flags: 0,
            mins: Vec3::splat(-500.),
            maxs: Vec3::splat(500.),
            ambient_count: 0,
            ambient_first: 0,
            sky_faces: Vec::new(),
            brushes: Vec::new(),
        };
        let vertex = modkit_core::Vertex {
            position: Vec3::ZERO,
            uv: Vec2::ZERO,
            color: [0; 4],
            light_uv: Vec2::ZERO,
            skin: None,
            normal: Vec3::Z,
        };
        let root = [modkit_core::Surface {
            background: false,
            material: "a/b".into(),
            lightmap: None,
            vertices: vec![vertex],
            indices: vec![0, 0, 0],
            flex_source: None,
        }];
        let shown = |lights: Vec<WorldLight>| {
            let world = modkit_core::World {
                model_instances: vec![modkit_core::ModelInstance {
                    model: "m.mdl".into(),
                    scale: 1.,
                    ..Default::default()
                }],
                lighting: Some(std::sync::Arc::new(LightingData {
                    root: -1,
                    leaves: vec![open.clone()],
                    lights,
                    ..Default::default()
                })),
                ..Default::default()
            };
            let (mut batches, mut lamps) = Default::default();
            let geometry = super::StaticPropGeometry {
                illumination: Default::default(),
                checksum: 0,
                vfs: &crate::vpk::Vfs::default(),
                root: &root,
                lamps: &mut lamps,
                light: None,
            };
            let instance = &world.model_instances[0];
            super::append_static_prop_surfaces(&world, 0, instance, geometry, &mut batches);
            let vertex = batches.values().next().unwrap().vertices[0].clone();
            (vertex.color, vertex.light_uv, lamps.lamps)
        };
        let (steady, none, _) = shown(vec![light(0)]);
        assert_eq!(
            (steady[0], none),
            (136, Vec2::ZERO),
            "a quarter, as a gamma value"
        );
        let (color, list, lamps) = shown(vec![light(0), light(36)]);
        assert_eq!((color, list, lamps), (steady, Vec2::new(0., 1.), vec![1]));
    }
}
