use super::{fan_base, Faces, Mark, Piece};
use crate::{
    entities::Scene,
    impacts::{surface_index::SurfaceIndex, Impacts, Texture},
    physics::{Physics, RayHit},
};
use glam::{Quat, Vec2, Vec3};
use modkit_core::{decals, BrushModel, Entity, Surface, Vertex, World};
use source_assets::vtf::Image;
use std::sync::Arc;

fn piece(x: f32, radius: f32) -> Piece {
    Piece {
        key: (0, 0),
        center: Vec2::X * x,
        radius,
        vertices: 0..3,
    }
}

/// IDs retained after a mark ten units wide at the origin.
fn retained(old: &[(f32, f32)]) -> Vec<usize> {
    let mut marks = old
        .iter()
        .enumerate()
        .map(|(id, &(x, radius))| Mark {
            id,
            vertices: vec![
                decals::DecalVertex {
                    position: Vec3::ZERO,
                    uv: Vec2::ZERO
                };
                3
            ],
            faces: Faces(vec![piece(x, radius)]),
            material: String::new(),
            entity: usize::MAX,
            scale: 1.,
            tint: [1.; 3],
        })
        .collect();
    Faces(vec![piece(0., 5.)]).replace(&mut marks, usize::MAX);
    marks.into_iter().map(|m| m.id).collect()
}

#[test]
fn a_near_repeat_replaces_even_one_mark_but_a_partial_overlap_can_stay() {
    assert!(retained(&[(0., 5.)]).is_empty());
    assert!(retained(&[(1., 5.)]).is_empty());
    assert_eq!(retained(&[(1.01, 5.)]), [0]);
    // Both axes contribute to the fraction of the old square.
    let mut old = piece(1., 5.);
    old.center.y = 1.;
    assert!((old.coverage(&piece(0., 5.)) - 0.81).abs() < 1e-6);
}

#[test]
fn three_strict_overlaps_remove_one_winner_with_oldest_first_on_a_tie() {
    assert_eq!(retained(&[(2., 5.), (-2., 5.), (6., 5.)]), [0, 1, 2]);
    assert_eq!(retained(&[(2., 5.), (-2., 5.), (5.99, 5.)]), [1, 2]);
    // A wider mark with 85% coverage scores higher than an eight-unit
    // mark fully inside the new one. Only the winner's fraction counts.
    assert_eq!(retained(&[(0., 4.), (1.5, 5.)]), [0, 1]);
    assert_eq!(retained(&[(0., 4.), (1.5, 5.), (-3., 5.)]), [0, 2]);
}

#[test]
fn only_the_oldest_excess_of_covered_small_marks_goes() {
    assert!(retained(&[(0., 2.5)]).is_empty());
    assert_eq!(retained(&[(0., 2.49)]), [0]);
    let mut small = [(0., 1.); 7];
    small[1].0 = 4.01;
    assert_eq!(retained(&small), [1, 3, 4, 5, 6]);
}

/// Two neighboring flat faces batched under one material.
fn floor() -> Surface {
    let mut surface = Surface {
        background: false,
        material: "floor".into(),
        lightmap: Some(0),
        flex_source: None,
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    for x in [-50., 0.] {
        let base = surface.vertices.len() as u32;
        for (u, y) in [(0., -50.), (50., -50.), (50., 50.), (0., 50.)] {
            surface.vertices.push(Vertex {
                position: Vec3::new(x + u, y, 0.),
                normal: Vec3::Z,
                uv: Vec2::ZERO,
                light_uv: Vec2::ZERO,
                color: [255; 4],
                skin: None,
            });
        }
        surface.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
    surface
}

fn impacts() -> Impacts {
    let mut result = Impacts::default();
    for name in ["ink", "paint"] {
        result.textures.insert(
            name.into(),
            Texture {
                image: Arc::new(Image {
                    width: 1,
                    height: 1,
                    rgba: vec![255; 4],
                    format: 0,
                    translucent: false,
                    mips: Vec::new(),
                }),
                scale: 10.,
                translucent: false,
            },
        );
    }
    result
}

fn hit(entity: usize, position: Vec3, normal: Vec3) -> RayHit {
    RayHit {
        entity,
        position,
        normal,
        hitgroup: 0,
        bone: None,
    }
}

#[test]
fn replacement_across_materials_preserves_the_neighbor_until_it_too_is_replaced() {
    let world = World {
        surfaces: vec![floor()],
        ..Default::default()
    };
    let physics = Physics::new(&world);
    let scene = Scene::new(&world);
    let mut impacts = impacts();
    impacts.world_index = Some(SurfaceIndex::new(&world.surfaces));
    let place = |impacts: &mut Impacts, x, material| {
        impacts.add_decal(
            hit(usize::MAX, Vec3::X * x, Vec3::Z),
            material,
            &world,
            &physics,
            &scene,
        );
    };
    place(&mut impacts, -4.5, "ink");
    let before = impacts.marks[0].vertices.len();
    assert_eq!(impacts.marks[0].faces.0.len(), 2);
    place(&mut impacts, -5.25, "paint");
    assert_eq!(impacts.marks.len(), 2);
    let old = &impacts.marks[0];
    assert_eq!(old.id, 0);
    assert!(old.vertices.len() < before);
    assert!(old.vertices.iter().all(|v| v.position.x >= -1e-5));
    assert_eq!(old.faces.0[0].vertices, 0..old.vertices.len());
    place(&mut impacts, -4.5, "ink");
    assert_eq!(impacts.created, 3);
    assert_eq!(impacts.marks.len(), 1);
    assert_eq!(impacts.marks[0].id, 2);
}

#[test]
fn a_permanent_map_decal_does_not_count_toward_three_overlaps() {
    let mut world = World {
        surfaces: vec![floor()],
        ..Default::default()
    };
    let decoration =
        decals::static_decal(&world.surfaces, Vec3::X * 20., Vec2::splat(10.), "poster");
    assert_eq!(decoration.len(), 1);
    world.surfaces.extend(decoration);
    let physics = Physics::new(&world);
    let scene = Scene::new(&world);
    let mut impacts = impacts();
    for x in [18., 22., 20., 20.] {
        impacts.add_decal(
            hit(usize::MAX, Vec3::X * x, Vec3::Z),
            "ink",
            &world,
            &physics,
            &scene,
        );
    }
    let ids = impacts.marks.iter().map(|m| m.id).collect::<Vec<_>>();
    assert_eq!(ids, [0, 1, 3]);
}

#[test]
fn two_brush_instances_keep_separate_marks_in_their_local_frames() {
    let entity = Entity {
        properties: vec![
            ("classname".into(), "func_brush".into()),
            ("model".into(), "*1".into()),
        ],
    };
    let world = World {
        entities: vec![entity.clone(), entity],
        brush_models: vec![BrushModel {
            id: 1,
            surfaces: vec![floor()],
            ..Default::default()
        }],
        ..Default::default()
    };
    let physics = Physics::default();
    let mut scene = Scene::new(&world);
    let mut impacts = impacts();
    let point = Vec3::X * 20.;
    for id in 0..2 {
        impacts.add_decal(hit(id, point, Vec3::Z), "ink", &world, &physics, &scene);
    }
    let (origin, turn) = (Vec3::Y * 100., Quat::from_rotation_y(1.));
    scene.states[0].origin = origin;
    scene.states[0].rotation = turn;
    let moved = hit(0, origin + turn * point, turn * Vec3::Z);
    impacts.add_decal(moved, "paint", &world, &physics, &scene);
    assert_eq!(impacts.created, 3);
    assert_eq!(impacts.marks.len(), 2);
    assert_eq!((impacts.marks[0].id, impacts.marks[0].entity), (1, 1));
    assert_eq!((impacts.marks[1].id, impacts.marks[1].entity), (2, 0));
}

#[test]
fn brush_fans_and_grid_cells_are_distinct_in_both_windings() {
    let mut faces = floor();
    let mut grid = floor();
    grid.indices = vec![0, 5, 6, 0, 6, 1, 1, 6, 2, 2, 6, 7];
    for flipped in [false, true] {
        if flipped {
            for surface in [&mut faces, &mut grid] {
                for triangle in surface.indices.as_chunks_mut::<3>().0 {
                    triangle.swap(1, 2);
                }
            }
        }
        assert_eq!([0, 1].map(|t| fan_base(&faces, t)), [Some(0); 2]);
        assert_eq!([2, 3].map(|t| fan_base(&faces, t)), [Some(4); 2]);
        assert!((0..4).all(|t| fan_base(&grid, t).is_none()));
    }
}
