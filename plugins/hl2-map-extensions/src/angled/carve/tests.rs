use super::{CUT_MATERIAL, is_axis_normal, subtract};
use crate::geometry::Aabb;
use glam::Vec3;
use hl2_map_edit::polygon;
use modkit_core::{Brush, World};

const SOLID: u32 = 1;
const WINDOW: u32 = 2;
const TRIGGER: u32 = 0x400;

fn add(world: &mut World, brush: Brush, materials: Vec<String>) -> usize {
    let index = world.brushes.len();
    world.brushes.push(brush);
    world.brush_side_materials.push(materials);
    index
}

fn materials(prefix: &str, count: usize) -> Vec<String> {
    (0..count).map(|i| format!("{prefix}/{i}")).collect()
}

fn axial(min: Vec3, max: Vec3, contents: u32) -> Brush {
    Aabb { min, max }.brush(contents)
}

fn rotated_box(center: Vec3, half: Vec3, angle: f32, contents: u32, bevels: bool) -> Brush {
    let mut brush = axial(-half, half, contents);
    let rotation = glam::Quat::from_rotation_z(angle);
    for p in &mut brush.planes {
        p.normal = rotation * p.normal;
        p.distance += p.normal.dot(center);
    }
    if bevels {
        let bounds = super::bounds_of(&super::brush_vertices(&brush));
        brush
            .planes
            .extend(bounds.brush(contents).planes.into_iter().take(4));
    }
    brush
}

fn brush_volume(brush: &Brush) -> f32 {
    // The divergence theorem over the faces: (1/3) sum of area * plane offset.
    let mut total = 0f32;
    for (i, plane) in brush.planes.iter().enumerate() {
        let side = polygon::side(brush, i);
        if side.len() < 3 {
            continue;
        }
        let area: f32 = (1..side.len() - 1)
            .map(|k| polygon::area([side[0], side[k], side[k + 1]]))
            .sum();
        total += area * plane.distance;
    }
    (total / 3.).abs()
}

fn contains(brush: &Brush, point: Vec3) -> bool {
    brush
        .planes
        .iter()
        .all(|plane| plane.normal.dot(point) - plane.distance <= 0.05)
}

fn assert_materials(world: &World, index: usize, original: &[String]) {
    let brush = &world.brushes[index];
    let sides = &world.brush_side_materials[index];
    assert_eq!(brush.planes.len(), sides.len());
    for (i, expected) in original.iter().enumerate() {
        assert_eq!(&sides[i], expected);
    }
    for side in &sides[original.len()..] {
        assert_eq!(side.as_str(), CUT_MATERIAL);
    }
}

fn assert_tight_bevels(brush: &Brush) {
    let bounds = super::bounds_of(&super::brush_vertices(brush));
    for axis in 0..3 {
        for sign in [-1f32, 1.] {
            let expected = if sign > 0. {
                bounds.max[axis]
            } else {
                -bounds.min[axis]
            };
            let found = brush.planes.iter().any(|plane| {
                is_axis_normal(plane.normal, axis, sign) && (plane.distance - expected).abs() < 0.05
            });
            assert!(found, "missing tight bevel axis {axis} sign {sign}");
        }
    }
}

#[test]
fn rotated_volume_cuts_axial_solid() {
    let mut world = World::default();
    let target_materials = materials("wall", 6);
    let index = add(
        &mut world,
        axial(Vec3::ZERO, Vec3::splat(64.), SOLID),
        target_materials.clone(),
    );
    let cut = rotated_box(Vec3::splat(32.), Vec3::new(80., 8., 80.), 0.5, SOLID, false);
    assert_eq!(subtract(&mut world, &cut).len(), 1);
    assert_eq!(index, 0);
    assert_eq!(world.brush_side_materials.len(), world.brushes.len());
    assert!(world.brushes.len() > 1);
    let mut total = 0.;
    for i in 0..world.brushes.len() {
        let brush = &world.brushes[i];
        assert_eq!(brush.contents, SOLID);
        let volume = brush_volume(brush);
        assert!(volume > 0.);
        total += volume;
        assert!(!contains(brush, Vec3::splat(32.)));
        assert_materials(&world, i, &target_materials);
        assert_tight_bevels(brush);
    }
    assert!(total > 0.);
    assert!(total < 64f32.powi(3));
}

#[test]
fn rotated_volume_cuts_rotated_brush_without_bevels() {
    let mut world = World::default();
    let original = rotated_box(
        Vec3::new(20., 20., 20.),
        Vec3::new(30., 12., 12.),
        0.35,
        SOLID | WINDOW,
        false,
    );
    let target_materials = materials("metal", original.planes.len());
    add(&mut world, original, target_materials.clone());
    let cut = rotated_box(
        Vec3::new(10., 20., 20.),
        Vec3::new(16., 7., 20.),
        -0.6,
        SOLID,
        false,
    );
    assert_eq!(subtract(&mut world, &cut).len(), 1);
    assert_eq!(world.brush_side_materials.len(), world.brushes.len());
    assert!(!world.brushes.is_empty());
    let mut total = 0.;
    for i in 0..world.brushes.len() {
        let brush = &world.brushes[i];
        assert_eq!(brush.contents, SOLID | WINDOW);
        let volume = brush_volume(brush);
        assert!(volume > 0.);
        total += volume;
        assert!(!contains(brush, Vec3::new(10., 20., 20.)));
        assert_materials(&world, i, &target_materials);
        assert_tight_bevels(brush);
    }
    assert!(total > 0.);
    assert!(total < 60. * 24. * 24. - 1.);
}

#[test]
fn rotated_volume_cuts_rotated_brush_with_bevels() {
    let mut world = World::default();
    let original = rotated_box(
        Vec3::new(20., 20., 20.),
        Vec3::new(30., 12., 12.),
        0.35,
        SOLID,
        true,
    );
    let target_materials = materials("wood", original.planes.len());
    add(&mut world, original.clone(), target_materials.clone());
    let cut = rotated_box(
        Vec3::new(10., 20., 20.),
        Vec3::new(16., 7., 20.),
        -0.6,
        SOLID,
        false,
    );
    assert_eq!(subtract(&mut world, &cut).len(), 1);
    assert_eq!(world.brush_side_materials.len(), world.brushes.len());
    assert!(!world.brushes.is_empty());
    for i in 0..world.brushes.len() {
        let brush = &world.brushes[i];
        assert_eq!(brush.contents, SOLID);
        assert!(brush_volume(brush) > 0.);
        assert!(!contains(brush, Vec3::new(10., 20., 20.)));
        assert_materials(&world, i, &target_materials);
        for (plane, expected) in brush.planes.iter().zip(&original.planes) {
            assert!((plane.normal - expected.normal).length() < 1e-4);
        }
        assert_tight_bevels(brush);
    }
}

#[test]
fn touching_volume_leaves_brush_untouched() {
    let mut world = World::default();
    let target_materials = materials("stone", 6);
    let original = axial(Vec3::ZERO, Vec3::splat(16.), SOLID);
    add(&mut world, original.clone(), target_materials.clone());
    let cut = axial(Vec3::new(16., 0., 0.), Vec3::new(32., 16., 16.), SOLID);
    assert_eq!(subtract(&mut world, &cut).len(), 0);
    assert_eq!(world.brushes.len(), 1);
    assert_eq!(world.brushes[0].contents, original.contents);
    assert_eq!(world.brushes[0].planes.len(), original.planes.len());
    for (a, b) in world.brushes[0].planes.iter().zip(&original.planes) {
        assert!((a.normal - b.normal).length() < 1e-6);
        assert!((a.distance - b.distance).abs() < 1e-6);
    }
    assert_eq!(world.brush_side_materials[0], target_materials);
}

#[test]
fn contained_volume_hollows_or_clears_brush() {
    let mut world = World::default();
    add(
        &mut world,
        axial(Vec3::ZERO, Vec3::splat(64.), SOLID),
        materials("plaster", 6),
    );
    let inner = rotated_box(Vec3::splat(32.), Vec3::splat(8.), 0.4, SOLID, false);
    let hollowed = brush_volume(&inner);
    assert_eq!(subtract(&mut world, &inner).len(), 1);
    let total: f32 = world.brushes.iter().map(brush_volume).sum();
    // The faces are clipped polygons, accurate to about a tenth of a percent.
    let expected = 64f32.powi(3) - hollowed;
    assert!(
        (total - expected).abs() < expected * 0.01,
        "hollowed volume {total}, expected {expected}, {} pieces",
        world.brushes.len()
    );
    for brush in &world.brushes {
        assert!(!contains(brush, Vec3::splat(32.)));
    }
    // Just outside the hole is still solid, just inside it is open.
    let rotation = glam::Quat::from_rotation_z(0.4);
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let direction = rotation * axis;
        let outside = Vec3::splat(32.) + direction * 8.5;
        assert!(
            world.brushes.iter().any(|b| contains(b, outside)),
            "{outside:?}"
        );
        let inside = Vec3::splat(32.) + direction * 7.5;
        assert!(
            !world.brushes.iter().any(|b| contains(b, inside)),
            "{inside:?}"
        );
    }
    let mut covered = World::default();
    add(
        &mut covered,
        axial(Vec3::splat(30.), Vec3::splat(34.), SOLID),
        materials("clip", 6),
    );
    let outer = rotated_box(Vec3::splat(32.), Vec3::splat(20.), 0.3, SOLID, false);
    assert_eq!(subtract(&mut covered, &outer).len(), 1);
    assert_eq!(covered.brushes.len(), 1);
    assert!(covered.brushes[0].planes.is_empty());
    assert_eq!(covered.brushes[0].contents, 0);
    assert!(covered.brush_side_materials[0].is_empty());
}

#[test]
fn only_blocking_brushes_change_and_indices_are_preserved() {
    let mut world = World::default();
    add(
        &mut world,
        axial(Vec3::splat(20.), Vec3::splat(30.), TRIGGER),
        materials("trigger", 6),
    );
    let target_materials = materials("paint", 6);
    add(
        &mut world,
        axial(Vec3::splat(10.), Vec3::splat(50.), SOLID | WINDOW),
        target_materials.clone(),
    );
    let far = axial(Vec3::new(200., 0., 0.), Vec3::new(220., 20., 20.), SOLID);
    let far_materials = materials("far", 6);
    add(&mut world, far.clone(), far_materials.clone());
    let original_len = world.brushes.len();
    let cut = rotated_box(
        Vec3::splat(30.),
        Vec3::new(40., 6., 40.),
        0.45,
        SOLID,
        false,
    );
    assert_eq!(subtract(&mut world, &cut).len(), 1);
    assert_eq!(world.brush_side_materials.len(), world.brushes.len());
    assert_eq!(world.brushes[0].contents, TRIGGER);
    assert_eq!(world.brushes[0].planes.len(), 6);
    assert_eq!(world.brush_side_materials[0], materials("trigger", 6));
    assert_eq!(world.brushes[1].contents, SOLID | WINDOW);
    assert_eq!(world.brushes[2].contents, SOLID);
    assert_eq!(world.brushes[2].planes.len(), far.planes.len());
    assert_eq!(world.brush_side_materials[2], far_materials);
    assert!(world.brushes.len() > original_len);
    for i in original_len..world.brushes.len() {
        assert_eq!(world.brushes[i].contents, SOLID | WINDOW);
    }
    for i in 1..world.brushes.len() {
        if i != 2 {
            assert_materials(&world, i, &target_materials);
        }
    }
}
