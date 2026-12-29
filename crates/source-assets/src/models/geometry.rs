//! Studio model geometry (MDL + VVD + DX90 VTX): the triangles of one skin and body at each
//! level of detail. Source SDK `public/optimize.h` (VTX LODs and their switch points) and
//! `public/studio.h` (`studiohwdata_t::GetLODForMetric`: a trailing LOD with a negative switch
//! point is the shadow LOD, never drawn for the view).

use super::{body_parts, body_selection, studio_submodels};
use crate::{
    bytes, i32le, u32le,
    vpk::{single_slashes, Vfs},
};
use anyhow::{bail, Context, Result};
use glam::{Vec2, Vec3};
use modkit_core::{look, ModelLod, Surface, Vertex};
use std::collections::BTreeMap;

/// Index of the LOD drawn for `root_lod`: clamped to the authored LODs, excluding a
/// trailing shadow LOD (negative switch point).
pub fn root_lod_index(switch_points: &[f32], root_lod: usize) -> usize {
    root_lod.min(view_lods(switch_points).saturating_sub(1))
}

/// LODs that can be drawn for the view: all but a trailing shadow LOD.
fn view_lods(switch_points: &[f32]) -> usize {
    if switch_points.last().is_some_and(|s| *s < 0.0) {
        switch_points.len().saturating_sub(1)
    } else {
        switch_points.len()
    }
}

/// A model's levels of detail from the root LOD down: the root's surfaces and each coarser
/// level with its switch point, plus MDL header metadata extracted during the same read.
pub struct ModelLevels {
    pub root: Vec<Surface>,
    pub lower: Vec<ModelLod>,
    pub(super) mass: Option<f32>,
    pub(super) sight: Option<modkit_core::model_sight::ModelSight>,
    pub(super) keyvalues: Option<String>,
    pub(super) illumination: modkit_core::lighting::ModelIllumination,
    /// studiohdr_t.checksum, used to match the prop's baked VHV file.
    pub(super) checksum: u32,
}

/// A world's root surfaces and coarser levels per model asset key.
type Tables<'a> = (
    &'a mut BTreeMap<String, Vec<Surface>>,
    &'a mut BTreeMap<String, Vec<ModelLod>>,
);

impl ModelLevels {
    /// Keeps the root surfaces of an instance's model and, for an entity, its coarser levels (static
    /// props are baked into the world and keep the root LOD).
    pub fn store(&self, instance: &modkit_core::ModelInstance, (assets, lods): Tables) {
        let key = instance.asset_key();
        if instance.entity.is_some() && !self.lower.is_empty() {
            lods.entry(key.clone()).or_insert_with(|| {
                let mut lower = self.lower.clone();
                let surfaces = lower.iter_mut().flat_map(|level| &mut level.surfaces);
                look::dress(&instance.look, surfaces);
                lower
            });
        }
        assets.entry(key).or_insert_with(|| {
            let mut root = self.root.clone();
            look::dress(&instance.look, &mut root);
            root
        });
    }
}

/// The model's meshes for a skin and a body value (each body part draws the submodel
/// the body selects; body 0 is every part's first submodel) at a root LOD.
pub fn read_model_variant(
    vfs: &Vfs,
    path: &str,
    skin: usize,
    body: i32,
    root_lod: usize,
) -> Result<Vec<Surface>> {
    let model = Parsed::read(vfs, path, body)?;
    let mut materials = BTreeMap::new();
    model.root_surfaces(vfs, skin, model.root_level(root_lod), &mut materials)
}

/// The model's meshes for a skin and a body value at the root LOD and every coarser one.
pub fn read_model_levels(
    vfs: &Vfs,
    path: &str,
    skin: usize,
    body: i32,
    root_lod: usize,
) -> Result<ModelLevels> {
    let model = Parsed::read(vfs, path, body)?;
    let root_lod = model.root_level(root_lod);
    let mut materials = BTreeMap::new();
    let root = model.root_surfaces(vfs, skin, root_lod, &mut materials)?;
    let switch_points = model.switch_points();
    let first = root_lod_index(&switch_points, root_lod);
    let mut lower = Vec::new();
    let drawable = &switch_points[..view_lods(&switch_points)];
    for (level, &switch_point) in drawable.iter().enumerate().skip(first + 1) {
        lower.push(ModelLod {
            switch_point,
            surfaces: model.surfaces(vfs, skin, level, &mut materials)?,
        });
    }
    Ok(ModelLevels {
        root,
        lower,
        mass: model.mass,
        sight: model.sight,
        keyvalues: model.keyvalues,
        illumination: model.illumination,
        checksum: model.checksum,
    })
}

/// Flat VHV record ordinal of one VTX strip group. VRAD appends a record per
/// strip group in body part -> submodel -> LOD -> mesh -> strip group order
/// (Source SDK `utils/vrad/vradstaticprops.cpp`, `ApplyLightingToStaticProp`).
fn vhv_ordinal(vtx: &vmdl::Vtx, target: (usize, usize, usize, usize, usize)) -> Option<u32> {
    let mut ordinal = 0u32;
    for (body, part) in vtx.body_parts.iter().enumerate() {
        for (submodel, model) in part.models.iter().enumerate() {
            for (lod, level) in model.lods.iter().enumerate() {
                for (mesh, topology) in level.meshes.iter().enumerate() {
                    for (group, _) in topology.strip_groups.iter().enumerate() {
                        if (body, submodel, lod, mesh, group) == target {
                            return Some(ordinal);
                        }
                        ordinal = ordinal.checked_add(1)?;
                    }
                }
            }
        }
    }
    None
}

/// studiohdr_t illumposition (offset 92) and flags (offset 152).
pub(super) fn studio_illumination(mdl: &[u8]) -> Result<modkit_core::lighting::ModelIllumination> {
    if mdl.get(..4) != Some(b"IDST") {
        bail!("not a studio model");
    }
    Ok(modkit_core::lighting::ModelIllumination {
        position: crate::vec3(mdl, 92)?,
        flags: u32le(mdl, 152)?,
    })
}

/// The coarsest root level of a model with a face: Model Detail Low. Coarser levels are authored for
/// faces seen from far away; drawn up close they show gaps through the cheeks and eye sockets.
const FACE_MAX_ROOT_LOD: usize = 2;

/// The files of one model and the submodels a body value selects.
struct Parsed {
    mdl: vmdl::Mdl,
    vvd: vmdl::Vvd,
    vtx: vmdl::Vtx,
    checksum: u32,
    selection: Vec<usize>,
    submodels: Vec<Vec<super::StudioSubmodel>>,
    skin_reference_count: usize,
    mass: Option<f32>,
    sight: Option<modkit_core::model_sight::ModelSight>,
    keyvalues: Option<String>,
    illumination: modkit_core::lighting::ModelIllumination,
}

impl Parsed {
    /// The root level to load for a requested one.
    fn root_level(&self, requested: usize) -> usize {
        let eyes = self.vtx.body_parts.iter().any(|part| {
            part.models.iter().any(|model| {
                model.lods.first().is_some_and(|lod| {
                    lod.meshes
                        .iter()
                        .any(|mesh| mesh.flags.contains(vmdl::vtx::MeshFlags::IS_EYES))
                })
            })
        });
        if eyes {
            requested.min(FACE_MAX_ROOT_LOD)
        } else {
            requested
        }
    }

    fn read(vfs: &Vfs, path: &str, body: i32) -> Result<Self> {
        let stem = path.trim_end_matches(".mdl");
        let mdl_bytes = vfs.read(path)?.context("MDL missing")?;
        let vvd_bytes = vfs.read(&format!("{stem}.vvd"))?.context("VVD missing")?;
        let vtx_bytes = vfs
            .read(&format!("{stem}.dx90.vtx"))?
            .context("DX90 VTX missing")?;
        if bytes(&mdl_bytes, 0, 4)? != b"IDST" || bytes(&vvd_bytes, 0, 4)? != b"IDSV" {
            bail!("model magic mismatch");
        }
        if !(44..=49).contains(&u32le(&mdl_bytes, 4)?)
            || u32le(&vvd_bytes, 4)? != 4
            || u32le(&vtx_bytes, 0)? != 7
        {
            bail!("unsupported MDL/VVD/VTX version");
        }
        let checksum = u32le(&mdl_bytes, 8)?;
        if checksum != u32le(&vvd_bytes, 8)? || checksum != u32le(&vtx_bytes, 16)? {
            bail!("model companion checksum mismatch");
        }
        let mass = super::studio_mass(&mdl_bytes).ok();
        let keyvalues = super::studio_keyvalues(&mdl_bytes).ok().flatten();
        let sight = super::header::sight(&mdl_bytes, keyvalues.as_deref()).ok();
        let illumination = studio_illumination(&mdl_bytes).unwrap_or_default();
        // Geometry loading must not enter vmdl's unimplemented external animation-block path.
        let mut geometry_bytes = mdl_bytes.clone();
        bytes(&geometry_bytes, 180, 4)?;
        geometry_bytes[180..184].copy_from_slice(&0i32.to_le_bytes());
        Ok(Self {
            mdl: vmdl::Mdl::read(&geometry_bytes)?,
            skin_reference_count: usize::try_from(i32le(&mdl_bytes, 220)?)?,
            vvd: vmdl::Vvd::read(&vvd_bytes)?,
            vtx: vmdl::Vtx::read(&vtx_bytes)?,
            checksum,
            selection: if body == 0 {
                Vec::new()
            } else {
                body_selection(&body_parts(&mdl_bytes)?, body)
            },
            submodels: studio_submodels(&mdl_bytes)?,
            mass,
            sight,
            keyvalues,
            illumination,
        })
    }

    /// The switch points of the first selected submodel's LODs (every submodel of a model
    /// shares the header's LOD count and switch points).
    fn switch_points(&self) -> Vec<f32> {
        self.vtx
            .body_parts
            .first()
            .and_then(|part| {
                part.models
                    .get(self.selection.first().copied().unwrap_or(0))
            })
            .map(|m| m.lods.iter().map(|l| l.switch_point).collect())
            .unwrap_or_default()
    }

    /// The material a mesh draws for a skin, resolved once per texture index.
    fn material(
        &self,
        vfs: &Vfs,
        skin: usize,
        mesh_material: i32,
        cache: &mut BTreeMap<usize, String>,
    ) -> Result<String> {
        let material = usize::try_from(mesh_material)?;
        let texture_index = if self.skin_reference_count > 0 {
            let index = skin
                .checked_mul(self.skin_reference_count)
                .and_then(|i| i.checked_add(material))
                .context("skin overflow")?;
            *self
                .mdl
                .skin_table
                .get(index)
                .or_else(|| self.mdl.skin_table.get(material))
                .context("skin material missing")? as usize
        } else {
            material
        };
        if let Some(name) = cache.get(&texture_index) {
            return Ok(name.clone());
        }
        let texture = self
            .mdl
            .textures
            .get(texture_index)
            .context("model texture index outside table")?;
        let candidates = self
            .mdl
            .texture_paths
            .iter()
            .map(|p| single_slashes(format!("{}{}", p.replace('\\', "/"), texture.name)))
            .chain(std::iter::once(texture.name.clone()));
        let mut material_name = texture.name.clone();
        if let Some(resolved) = vfs.resolve_material_name(&texture.name) {
            material_name = resolved;
        }
        for candidate in candidates {
            if vfs.read(&format!("materials/{candidate}.vmt"))?.is_some() {
                material_name = candidate;
                break;
            }
        }
        cache.insert(texture_index, material_name.clone());
        Ok(material_name)
    }

    /// The meshes of the finest level drawn, which every model has. A coarser one may be empty: the
    /// model is gone at that distance (models/props_c17/light_magnifyinglamp02.mdl).
    fn root_surfaces(
        &self,
        vfs: &Vfs,
        skin: usize,
        level: usize,
        materials: &mut BTreeMap<usize, String>,
    ) -> Result<Vec<Surface>> {
        let surfaces = self.surfaces(vfs, skin, level, materials)?;
        if surfaces.is_empty() {
            bail!("model has no default-bodygroup triangles");
        }
        Ok(surfaces)
    }

    /// Every selected submodel's meshes at one LOD (clamped per submodel to its drawable LODs).
    fn surfaces(
        &self,
        vfs: &Vfs,
        skin: usize,
        level: usize,
        materials: &mut BTreeMap<usize, String>,
    ) -> Result<Vec<Surface>> {
        let mut surfaces = Vec::new();
        for (body_index, (part, topology)) in
            self.submodels.iter().zip(&self.vtx.body_parts).enumerate()
        {
            let model_index = self.selection.get(body_index).copied().unwrap_or(0);
            let Some(model) = part.get(model_index) else {
                continue;
            };
            let vtx_model = topology
                .models
                .get(model_index)
                .context("missing VTX model")?;
            let switch_points: Vec<f32> = vtx_model.lods.iter().map(|l| l.switch_point).collect();
            let chosen = root_lod_index(&switch_points, level);
            let (lod_index, lod) = vtx_model
                .lods
                .get(chosen)
                .map(|lod| (chosen, lod))
                .or_else(|| vtx_model.lods.first().map(|lod| (0, lod)))
                .context("missing model LOD")?;
            for (mesh_index, (&(mesh_material, mesh_vertex_offset), topology)) in
                model.meshes.iter().zip(&lod.meshes).enumerate()
            {
                let material = self.material(vfs, skin, mesh_material, materials)?;
                let base = model
                    .vertex_offset
                    .checked_add(mesh_vertex_offset)
                    .context("model vertex overflow")?;
                let surface = self.mesh(
                    material,
                    base,
                    topology,
                    (body_index, model_index, lod_index, mesh_index),
                )?;
                if !surface.indices.is_empty() {
                    surfaces.push(surface);
                }
            }
        }
        Ok(surfaces)
    }

    /// One mesh's triangles at one LOD; `source` is (body part, submodel, LOD, mesh).
    fn mesh(
        &self,
        material: String,
        base: usize,
        topology: &vmdl::vtx::Mesh,
        (bodypart, model, lod, mesh): (usize, usize, usize, usize),
    ) -> Result<Surface> {
        let mut surface = Surface {
            background: false,
            material,
            lightmap: None,
            vertices: Vec::new(),
            indices: Vec::new(),
            flex_source: None,
        };
        let mut vertex_ids = Vec::new();
        let mut baked_vertices = Vec::new();
        for (group_in_mesh, group) in topology.strip_groups.iter().enumerate() {
            // VRAD writes one VHV record per strip group, walking every body
            // part, submodel, LOD and mesh in file order
            // (vradstaticprops.cpp ApplyLightingToStaticProp).
            let ordinal = vhv_ordinal(&self.vtx, (bodypart, model, lod, mesh, group_in_mesh))
                .unwrap_or(u32::MAX);
            for strip in &group.strips {
                let mut indices: Vec<_> = strip.indices().collect();
                // vmdl 0.2 expands two extra triangles for a triangle strip.
                if strip.flags.contains(vmdl::vtx::StripFlags::IS_TRI_STRIP) {
                    indices.truncate(indices.len().saturating_sub(6));
                }
                for triangle in indices.as_chunks::<3>().0 {
                    for &index in triangle {
                        let group_index = *group
                            .indices
                            .get(index)
                            .context("strip index out of range")?
                            as usize;
                        let vertex_id = group
                            .vertices
                            .get(group_index)
                            .context("VTX vertex missing")?
                            .original_mesh_vertex_id
                            as usize;
                        let vertex = self
                            .vvd
                            .vertices
                            .get(base + vertex_id)
                            .context("VVD vertex missing")?;
                        surface.indices.push(surface.vertices.len() as u32);
                        vertex_ids
                            .push(u16::try_from(vertex_id).context("mesh vertex id exceeds u16")?);
                        baked_vertices.push((
                            ordinal,
                            u16::try_from(group_index)
                                .context("strip group vertex id exceeds u16")?,
                        ));
                        surface.vertices.push(Vertex {
                            normal: Vec3::new(vertex.normal.x, vertex.normal.y, vertex.normal.z),
                            position: Vec3::new(
                                vertex.position.x,
                                vertex.position.y,
                                vertex.position.z,
                            ),
                            uv: Vec2::from_array(vertex.texture_coordinates),
                            color: [180, 180, 180, 255],
                            light_uv: Vec2::ZERO,
                            skin: Some({
                                let mut bones = [0; 3];
                                let mut weights = [0.; 3];
                                for (i, w) in vertex.bone_weights.weights().enumerate() {
                                    bones[i] = w.bone_id;
                                    weights[i] = w.weight;
                                }
                                modkit_core::animation::Weights { bones, weights }
                            }),
                        });
                    }
                }
            }
        }
        if !surface.indices.is_empty() {
            surface.flex_source = Some(modkit_core::FlexSource {
                tangents: self
                    .vvd
                    .tangents
                    .get(base..)
                    .and_then(|t| t.get(..=usize::from(*vertex_ids.iter().max()?)))
                    .unwrap_or_default()
                    .to_vec(),
                bodypart,
                model,
                mesh,
                vertex_ids,
                baked_vertices,
            });
        }
        Ok(surface)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_illumination_reads_position_and_flags() {
        let mut mdl = vec![0u8; 200];
        mdl[..4].copy_from_slice(b"IDST");
        mdl[92..96].copy_from_slice(&1.5f32.to_le_bytes());
        mdl[96..100].copy_from_slice(&(-2.25f32).to_le_bytes());
        mdl[100..104].copy_from_slice(&3.0f32.to_le_bytes());
        mdl[152..156].copy_from_slice(
            &modkit_core::lighting::ModelIllumination::AMBIENT_BOOST.to_le_bytes(),
        );

        let illum = studio_illumination(&mdl).unwrap();
        assert_eq!(illum.position, Vec3::new(1.5, -2.25, 3.0));
        assert!(illum.ambient_boost());

        mdl[..4].copy_from_slice(b"BAD!");
        assert!(studio_illumination(&mdl).is_err());
    }

    #[test]
    #[ignore = "requires owned Half-Life 2 installation"]
    fn owned_vhv_ordinals_match_installed_vhv_records() {
        use crate::{bsp::Bsp, install, vpk::Vfs};

        let install = install::discover().unwrap();
        let mut vfs = Vfs::mount_game(&install, "episodic").unwrap();
        let map = vfs.read("maps/ep1_background01.bsp").unwrap().unwrap();
        let bsp = Bsp::parse(&map).unwrap();
        vfs.mount_pak(bsp.lump(40)).unwrap();

        let mut checked = 0usize;
        for (index, prop) in bsp.static_props.iter().enumerate().take(6) {
            let stem = prop.model.trim_end_matches(".mdl");
            let vtx_bytes = vfs.read(&format!("{stem}.dx90.vtx")).unwrap().unwrap();
            let vtx = vmdl::Vtx::read(&vtx_bytes).unwrap();
            let data = vfs.read(&format!("sp_{index}.vhv")).unwrap().unwrap();
            let lighting = crate::vhv::parse(&data).unwrap();

            let mut expected = 0u32;
            for (body, part) in vtx.body_parts.iter().enumerate() {
                for (model, vtx_model) in part.models.iter().enumerate() {
                    for (lod, level) in vtx_model.lods.iter().enumerate() {
                        for (mesh, topology) in level.meshes.iter().enumerate() {
                            for (group, _) in topology.strip_groups.iter().enumerate() {
                                assert_eq!(
                                    vhv_ordinal(&vtx, (body, model, lod, mesh, group)),
                                    Some(expected),
                                    "sp_{index} group {body}/{model}/{lod}/{mesh}/{group}",
                                );
                                expected += 1;
                            }
                        }
                    }
                }
            }
            assert_eq!(
                lighting.meshes.len(),
                expected as usize,
                "sp_{index} VHV record count",
            );
            checked += 1;
        }
        assert!(checked > 0);
    }

    #[test]
    fn a_looked_model_is_stored_dressed_beside_the_plain_one() {
        let surface = Surface {
            background: false,
            material: "a/b".into(),
            lightmap: None,
            vertices: Vec::new(),
            indices: Vec::new(),
            flex_source: None,
        };
        let levels = ModelLevels {
            root: vec![surface.clone()],
            lower: vec![ModelLod {
                switch_point: 1.,
                surfaces: vec![surface],
            }],
            mass: None,
            sight: None,
            keyvalues: None,
            illumination: Default::default(),
            checksum: 0,
        };
        let (mut assets, mut lods) = (BTreeMap::new(), BTreeMap::new());
        for look in ["?glow=1", ""] {
            let instance = modkit_core::ModelInstance {
                model: "m.mdl".into(),
                entity: Some(0),
                look: look.into(),
                ..Default::default()
            };
            levels.store(&instance, (&mut assets, &mut lods));
        }
        for (key, material) in [("m.mdl#0", "a/b"), ("m.mdl#0?glow=1", "a/b?glow=1")] {
            assert_eq!(assets[key][0].material, material);
            assert_eq!(lods[key][0].surfaces[0].material, material);
        }
    }
}
