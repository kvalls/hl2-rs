//! `debug_geometry`: what to draw over the frame. The brush under the crosshair gets its box
//! outlined and a label (its summary, sides, materials, texture repeat and the point aimed
//! at); in mode 2 the brushes near the player get a dimmer outline and their index.

use super::{Camera, distance_to};
use glam::{Vec2, Vec3};
use hl2_map_edit::{brush, command};
use modkit_core::World;

/// Mode 2 outlines brushes this close to the camera, at most [`NEAR_LIMIT`] of them.
const NEAR_RANGE: f32 = 384.;
const NEAR_LIMIT: usize = 24;
/// Segments are cut this far in front of the camera.
const NEAR_PLANE: f32 = 1.;

/// One brush to draw.
#[derive(Debug, PartialEq)]
pub struct Outline {
    pub brush: usize,
    /// Image segments of its box edges.
    pub segments: Vec<[Vec2; 2]>,
    /// Where its label starts (top left), and the label.
    pub anchor: Vec2,
    pub label: Vec<String>,
    /// The brush under the crosshair.
    pub focus: bool,
}

/// What `debug_geometry <mode>` draws for this camera: the crosshair brush first.
pub fn outlines(world: &World, camera: &Camera, mode: u8) -> Vec<Outline> {
    let mut found = Vec::new();
    if mode == 0 {
        return found;
    }
    let centre = Vec2::new(camera.size[0] as f32, camera.size[1] as f32) / 2.;
    let hit = brush::hit(
        world,
        camera.ray(centre),
        command::LOOK_RANGE,
        brush::VISIBLE,
    );
    if let Some(hit) = hit {
        let label = command::info(world, hit.brush, Some((hit, "under the crosshair")));
        let anchor = camera.project(hit.point).unwrap_or(centre) + Vec2::new(24., 24.);
        found.push(Outline {
            brush: hit.brush,
            segments: box_segments(world, camera, hit.brush),
            anchor,
            label,
            focus: true,
        });
    }
    if mode >= 2 {
        found.extend(near(world, camera, hit.map(|h| h.brush)));
    }
    found
}

fn near(world: &World, camera: &Camera, skip: Option<usize>) -> Vec<Outline> {
    let mut close: Vec<(usize, f32)> = (0..world.brushes.len())
        .filter(|&i| Some(i) != skip && world.brushes[i].contents & brush::VISIBLE != 0)
        .filter_map(|i| {
            let distance = distance_to(brush::bounds(world, i)?, camera.origin);
            (distance <= NEAR_RANGE).then_some((i, distance))
        })
        .collect();
    close.sort_by(|a, b| a.1.total_cmp(&b.1));
    close
        .into_iter()
        .filter_map(|(index, _)| {
            let segments = box_segments(world, camera, index);
            let anchor = segments
                .iter()
                .flatten()
                .copied()
                .reduce(Vec2::min)?
                .max(Vec2::ZERO);
            Some(Outline {
                brush: index,
                segments,
                anchor,
                label: vec![format!("brush {index}")],
                focus: false,
            })
        })
        .take(NEAR_LIMIT)
        .collect()
}

/// The image segments of a brush's box, cut at the near plane; none for a brush that is not a
/// box or is wholly behind the camera.
fn box_segments(world: &World, camera: &Camera, index: usize) -> Vec<[Vec2; 2]> {
    let Some(b) = brush::bounds(world, index) else {
        return Vec::new();
    };
    let corner = |i: usize| {
        Vec3::new(
            if i & 1 == 0 { b.min.x } else { b.max.x },
            if i & 2 == 0 { b.min.y } else { b.max.y },
            if i & 4 == 0 { b.min.z } else { b.max.z },
        )
    };
    // Each edge joins two corners that differ in one axis bit.
    (0..8)
        .flat_map(|i| [1, 2, 4].map(move |bit| (i, i | bit)))
        .filter(|(a, b)| a != b)
        .filter_map(|(a, b)| segment(camera, corner(a), corner(b)))
        .collect()
}

fn segment(camera: &Camera, a: Vec3, b: Vec3) -> Option<[Vec2; 2]> {
    let depth = |p: Vec3| (p - camera.origin).dot(camera.forward);
    let (da, db) = (depth(a), depth(b));
    if da < NEAR_PLANE && db < NEAR_PLANE {
        return None;
    }
    let cut = |inside: Vec3, d_in: f32, outside: Vec3, d_out: f32| {
        inside + (outside - inside) * ((d_in - NEAR_PLANE) / (d_in - d_out))
    };
    let (a, b) = match (da >= NEAR_PLANE, db >= NEAR_PLANE) {
        (true, true) => (a, b),
        (true, false) => (a, cut(a, da, b, db)),
        _ => (cut(b, db, a, da), b),
    };
    Some([camera.project(a)?, camera.project(b)?])
}
