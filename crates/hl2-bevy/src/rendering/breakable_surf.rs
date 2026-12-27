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

    /// Whether the draw shows what is left of the pane.
    pub(super) fn is_cracked(&self) -> bool {
        self.broken.is_some()
    }

    /// The material of the cracked pane: kept aside until its first crack, then the draw's.
    pub(super) fn cracked_material<'a>(
        &'a self,
        shown: &'a Handle<SourceMaterial>,
    ) -> Option<&'a Handle<SourceMaterial>> {
        self.cracked.as_ref().or(self.is_cracked().then_some(shown))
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
                let row = edge_style(grid.pane_origin(x, y), side);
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

/// The edge's style row (C_BreakableSurface::AddToRenderList: RandomInt(0, NUM_EDGE_STYLES - 1)
/// per pane side, kept while the side keeps an edge): a hash of the pane's world position
/// and side, so windows differ from each other and a rebuild keeps every style.
fn edge_style(pane: glam::Vec3, side: usize) -> usize {
    let [x, y, z] = pane.round().as_ivec3().to_array().map(|c| c as u32);
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
    h ^= z.wrapping_mul(0xC2B2_AE3D) ^ (side as u32).wrapping_mul(0x27D4_EB2F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h % 3) as usize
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_styles_vary_between_panes_and_windows_and_stay_put() {
        let styles = |offset: glam::Vec3| -> Vec<usize> {
            (0..6)
                .flat_map(|x| (0..6).map(move |y| (x, y)))
                .flat_map(|(x, y)| (0..4).map(move |side| (x, y, side)))
                .map(|(x, y, side)| {
                    let pane = offset + glam::Vec3::new(x as f32 * 12., 0., y as f32 * 12.);
                    edge_style(pane, side)
                })
                .collect()
        };
        let window = styles(glam::Vec3::new(-512., 300., 64.));
        for style in 0..3 {
            let share = window.iter().filter(|s| **s == style).count();
            assert!(share > 30, "style {style}: {share} of {}", window.len());
        }
        assert_eq!(window, styles(glam::Vec3::new(-512., 300., 64.)), "stable");
        assert_ne!(
            window,
            styles(glam::Vec3::new(-512., 364., 64.)),
            "another window"
        );
    }
}
