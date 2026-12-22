//! Studio tangent frames and the CPU skinning path for meshes without GPU joints.
use super::{AnimatedMesh, source_to_bevy};
use bevy::prelude::{Mesh, Vec3};

impl super::Batch {
    pub(super) fn append_tangents(
        &mut self,
        surface: &modkit_core::Surface,
        rotation: bevy::prelude::Mat3,
        material: Option<&super::MaterialData>,
    ) {
        let Some(source) = surface.flex_source.as_ref() else {
            return;
        };
        if material.is_some_and(|m| !m.envmap_bump && !m.diffuse_bump)
            || source.tangents.is_empty()
            || source.vertex_ids.len() != surface.vertices.len()
        {
            return;
        }
        let rotation = glam::Mat3::from_cols_array(&rotation.to_cols_array());
        self.tangents.resize(self.positions.len(), [0.; 4]);
        self.tangents.extend(source.vertex_ids.iter().map(|&id| {
            let Some(&[x, y, z, w]) = source.tangents.get(usize::from(id)) else {
                return [0.; 4];
            };
            let t = (rotation * glam::Vec3::new(x, y, z)).normalize_or_zero();
            if t == glam::Vec3::ZERO || w.abs() != 1. {
                return [0.; 4];
            }
            t.extend(w).to_array()
        }));
    }
}

pub(super) fn install_tangents(mesh: &mut Mesh, mut tangents: Vec<[f32; 4]>) {
    for t in &mut tangents {
        let [x, y, z, w] = *t;
        *t = source_to_bevy(Vec3::new(x, y, z)).extend(w).to_array();
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
}

/// The CPU skinning path: a mesh's positions and normals in this pose.
pub(super) fn skin_on_cpu(mesh: &mut Mesh, animation: &AnimatedMesh, matrices: &[glam::Mat4]) {
    let bind = &animation.vertices.bind;
    let deformed = animation.deformed.as_deref();
    let positions: Vec<_> = bind
        .iter()
        .enumerate()
        .map(|(i, (pos, weights))| {
            let base = deformed.and_then(|d| d.get(i).copied()).unwrap_or(*pos);
            let p = weights
                .as_ref()
                .map_or(base, |w| modkit_core::animation::skin(base, w, matrices));
            source_to_bevy(Vec3::from_array((p * animation.scale).to_array())).to_array()
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    if animation.vertices.normals.len() == bind.len() {
        let normals: Vec<_> = bind
            .iter()
            .zip(&animation.vertices.normals)
            .map(|((_, weights), normal)| {
                let n = weights.as_ref().map_or(*normal, |w| {
                    skin_normal(*normal, w, matrices).normalize_or_zero()
                });
                source_to_bevy(Vec3::from_array(n.to_array())).to_array()
            })
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    }
    let tangents = &animation.vertices.tangents;
    if !tangents.is_empty() && tangents.len() == bind.len() {
        let posed = bind
            .iter()
            .zip(tangents)
            .map(|((_, weights), &[x, y, z, w])| {
                let t = glam::Vec3::new(x, y, z);
                weights
                    .as_ref()
                    .map_or(t, |weights| {
                        skin_normal(t, weights, matrices).normalize_or_zero()
                    })
                    .extend(w)
                    .to_array()
            })
            .collect();
        install_tangents(mesh, posed);
    }
}
/// Rotate a bind normal by the weighted bone matrices (CPU skinning path).
fn skin_normal(
    normal: glam::Vec3,
    weights: &modkit_core::animation::Weights,
    matrices: &[glam::Mat4],
) -> glam::Vec3 {
    let mut out = glam::Vec3::ZERO;
    let mut total = 0.;
    for (&bone, &weight) in weights.bones.iter().zip(&weights.weights) {
        if weight > 0.
            && let Some(m) = matrices.get(usize::from(bone))
        {
            out += m.transform_vector3(normal) * weight;
            total += weight;
        }
    }
    if total > 0. { out } else { normal }
}

#[test]
fn studio_tangent_keeps_mirrored_sign_through_split_and_pose() {
    let weights = modkit_core::animation::Weights {
        bones: [0; 3],
        weights: [1., 0., 0.],
    };
    let batch = super::Batch {
        positions: vec![[0.; 3]; 3],
        normals: vec![glam::Vec3::Z; 3],
        tangents: vec![[1., 0., 0., 1.], [1., 0., 0., -1.], [0., 1., 0., 1.]],
        uvs: vec![[0.; 2]; 3],
        light_uvs: vec![[0.; 2]; 3],
        colors: vec![[1.; 4]; 3],
        skin: vec![(glam::Vec3::ZERO, Some(weights)); 3],
        ..Default::default()
    };
    let mut split = batch.regroup(vec![vec![1, 2, 0]]).pop().unwrap();
    let animation = AnimatedMesh::from_batch(&mut split, (None, None), (String::new(), 1.), false);
    let mut mesh = split.mesh();
    let pose = glam::Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
    skin_on_cpu(&mut mesh, &animation, &[pose]);
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(t)) =
        mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
    else {
        panic!("missing tangent")
    };
    assert_eq!([t[0][3], t[1][3], t[2][3]], [-1., 1., 1.]);
    assert!((t[0][2] + 1.).abs() < 1e-5 && (t[1][0] + 1.).abs() < 1e-5);
}
