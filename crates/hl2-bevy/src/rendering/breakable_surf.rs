//! The intact BSP face remains in the ordinary brush draw until the first crack.
//! Broken panes never return, so a count change identifies every mesh revision.
use super::{Batch, DrawTriangles, SourceEntity, SourceMaterial};
use crate::gameplay::Gameplay;
use bevy::prelude::{
    Assets, Component, Handle, Mat4, Mesh, Mesh3d, MeshMaterial3d, Query, Res, ResMut,
};
use hl2_simulation::breakable_surf::grid::Grid;
use modkit_core::{Surface, Vertex};

#[derive(Component)]
pub(crate) struct Glass {
    face: [Vertex; 3],
    cracked: Option<Handle<SourceMaterial>>,
    broken: Option<usize>,
    edges: bool,
}

impl Glass {
    pub(super) fn new(
        surface: &Surface,
        cracked: Option<Handle<SourceMaterial>>,
        edges: bool,
    ) -> Option<Self> {
        let [a, b, c, ..] = surface.indices.as_slice() else {
            return None;
        };
        Some(Self {
            face: [a, b, c].map(|i| surface.vertices[*i as usize].clone()),
            edges: edges && cracked.is_some(),
            cracked,
            broken: None,
        })
    }
}

// The brush UVs and lightmap coordinates are affine on the plane. Evaluate them
// in the original triangle basis, including outside that triangle on the quad.
fn vertex(face: &[Vertex; 3], position: glam::Vec3) -> Vertex {
    let [a, b, c] = face;
    let ab = b.position - a.position;
    let ac = c.position - a.position;
    let delta = position - a.position;
    let normal = ab.cross(ac);
    let inv = normal / normal.length_squared().max(f32::EPSILON);
    let s = delta.cross(ac).dot(inv);
    let t = ab.cross(delta).dot(inv);
    Vertex {
        position,
        uv: a.uv + (b.uv - a.uv) * s + (c.uv - a.uv) * t,
        light_uv: a.light_uv + (b.light_uv - a.light_uv) * s + (c.light_uv - a.light_uv) * t,
        ..a.clone()
    }
}

fn strips(grid: &Grid, face: &[Vertex; 3], origin: glam::Vec3) -> Surface {
    let mut surface = Surface {
        background: false,
        material: String::new(),
        lightmap: None,
        vertices: Vec::new(),
        indices: Vec::new(),
        flex_source: None,
    };
    for x in 0..grid.wide as i32 {
        let mut y = 0;
        while y < grid.high as i32 {
            if grid.is_broken(x, y) {
                y += 1;
                continue;
            }
            let start = y;
            while y < grid.high as i32 && !grid.is_broken(x, y) {
                y += 1;
            }
            let base = surface.vertices.len() as u32;
            let corners = [(x, start), (x, y), (x + 1, y), (x + 1, start)];
            surface
                .vertices
                .extend(corners.map(|(w, h)| vertex(face, grid.pane_origin(w, h) - origin)));
            surface.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }
    surface
}

// The edge texture rises from v=1. Rotate its corners clockwise around each
// hole and keep the original brush and lightmap UVs across the broken border.
fn append_edges(surface: &mut Surface, grid: &Grid, face: &[Vertex; 3], origin: glam::Vec3) {
    let uv = [[0, 0], [255, 0], [255, 255], [0, 255]];
    for x in 0..grid.wide as i32 {
        for y in 0..grid.high as i32 {
            let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            for (side, column) in grid.edge_columns(x, y).into_iter().enumerate() {
                let Some(column) = column else { continue };
                let row = (x as usize * 7 + y as usize * 5 + side) % 3;
                let base = surface.vertices.len() as u32;
                for (i, (w, h)) in corners.into_iter().enumerate() {
                    let mut v = vertex(face, grid.pane_origin(w, h) - origin);
                    let [u, t] = uv[(i + side) % 4];
                    v.color = [u, t, (4 * row + column) as u8, 255];
                    surface.vertices.push(v);
                }
                surface.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
            }
        }
    }
}

pub(crate) fn present(
    game: Res<Gameplay>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut draws: Query<(
        &SourceEntity,
        &mut Glass,
        &mut Mesh3d,
        &mut MeshMaterial3d<SourceMaterial>,
        &mut DrawTriangles,
    )>,
) {
    if !game.scene.breakable_surfs.any_cracked() {
        return;
    }
    for (id, mut glass, mut mesh, mut material, mut triangles) in &mut draws {
        let Some(grid) = game
            .scene
            .breakable_surfs
            .get(id.0)
            .and_then(|w| w.grid.as_ref())
        else {
            continue;
        };
        let broken = grid.broken_count();
        if glass.broken == Some(broken) {
            continue;
        }
        glass.broken = Some(broken);
        if broken == grid.panes() && !glass.edges {
            mesh.0 = Handle::default();
            triangles.0 = 0;
            continue;
        }
        if let Some(handle) = glass.cracked.take() {
            material.0 = handle;
        }
        let origin = game.world.entities[id.0].origin();
        let mut surface = strips(grid, &glass.face, origin);
        if glass.edges {
            for v in &mut surface.vertices {
                v.color = [255; 4];
            }
            append_edges(&mut surface, grid, &glass.face, origin);
        }
        triangles.0 = surface.indices.len() / 3;
        let mut batch = Batch::default();
        batch.append(&surface, Mat4::IDENTITY, None);
        mesh.0 = meshes.add(batch.mesh());
    }
}
