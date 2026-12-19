//! Lifting a brush out of the map, and the faces edits uncover.

use crate::brush::{self, SIDES, Sides, side_at};
use crate::edit::{Edit, apply, apply_live};
use crate::entity::{Painting, Placed, Size};
use crate::geometry::{Aabb, Facing};
use crate::lift::{lift, light};
use crate::polygon;
use glam::{Vec2, Vec3};
use modkit_core::{Brush, Plane, Surface, World};

const BOX: [[f32; 3]; 2] = [[0., 0., 0.], [64., 32., 48.]];

fn aabb(min: [f32; 3], max: [f32; 3]) -> Aabb {
    Aabb::from_bounds([min, max])
}

/// The lightmap coordinates the tests' faces have at a point.
fn lit_at(p: Vec3) -> Vec2 {
    Vec2::new(p.x + p.z, p.y - p.z) / 4096. + 0.5
}

/// A turned, stretched texture.
fn turned(p: Vec3) -> Vec2 {
    Vec2::new(p.x * 0.01 + p.y * 0.02 + 0.3, p.z * 0.03 - p.x * 0.005 + 7.)
}

/// Adds a brush with faces on the named sides only, as a map has them, on one lightmap page.
fn add(world: &mut World, b: Aabb, material: &str, shown: &[&str], page: usize) {
    let first = world.surfaces.len();
    brush::add(world, b, &Sides::all(material, Default::default()), 1);
    let all = world.surfaces.split_off(first);
    for (mut surface, _) in all
        .into_iter()
        .zip(SIDES)
        .filter(|(_, f)| shown.contains(&f.name()))
    {
        surface.lightmap = Some(page);
        for v in &mut surface.vertices {
            (v.uv, v.light_uv) = (turned(v.position), lit_at(v.position));
        }
        world.surfaces.push(surface);
    }
}

/// A box standing on a floor against a wall, with no faces where they touch.
fn room() -> World {
    let mut world = World::default();
    add(
        &mut world,
        aabb(BOX[0], BOX[1]),
        "box/side",
        &["-x", "+x", "-y", "+z"],
        2,
    );
    let last = world.brush_side_materials.len() - 1;
    world.brush_side_materials[last][4] = "tools/toolsnodraw".into();
    let floor = aabb([-256., -256., -16.], [256., 256., 0.]);
    add(&mut world, floor, "floor/a", &[], 1);
    add(
        &mut world,
        aabb([-256., 32., 0.], [256., 48., 128.]),
        "wall/a",
        &[],
        1,
    );
    // The floor and wall faces around the box.
    let strips = [
        ("floor/a", "+z", aabb([-256., -256., -16.], [256., 0., 0.])),
        ("floor/a", "+z", aabb([-256., 0., -16.], [0., 32., 0.])),
        ("floor/a", "+z", aabb([64., 0., -16.], [256., 32., 0.])),
        ("wall/a", "-y", aabb([-256., 32., 0.], [0., 48., 128.])),
        ("wall/a", "-y", aabb([64., 32., 0.], [256., 48., 128.])),
        ("wall/a", "-y", aabb([0., 32., 48.], [64., 48., 128.])),
    ];
    for (material, side, b) in strips {
        let mut part = World::default();
        add(&mut part, b, material, &[side], 1);
        world.surfaces.append(&mut part.surfaces);
    }
    world
}

fn triangles(surfaces: &[Surface]) -> Vec<(&Surface, [&modkit_core::Vertex; 3])> {
    let own = |s: &'_ Surface| s.indices.as_chunks::<3>().0.to_vec();
    surfaces
        .iter()
        .flat_map(|s| {
            own(s)
                .into_iter()
                .map(move |t| (s, t.map(|i| &s.vertices[i as usize])))
        })
        .collect()
}

/// The area of the faces looking `facing` on the plane at `at`, within `b`.
fn area(surfaces: &[Surface], facing: Facing, at: f32, b: Aabb) -> f32 {
    let planes = b.expanded(0.01).brush(1).planes;
    let on = |t: &[&modkit_core::Vertex; 3]| {
        t[0].normal.dot(facing.normal()) > 0.9 && (t[0].position[facing.axis] - at).abs() < 0.1
    };
    let inside = triangles(surfaces)
        .into_iter()
        .filter(|(_, t)| on(t))
        .map(|(_, t)| {
            let part = polygon::inside(&t.map(|v| v.position), &planes);
            let parts = polygon::triangles(&part, facing.normal(), true);
            parts.into_iter().map(polygon::area).sum::<f32>()
        });
    inside.sum()
}

/// The lifted brush shows what the map brush showed, to the texture and the light of every
/// point, and something sensible on the sides the map hid.
#[test]
fn a_lifted_brush_looks_as_it_did() {
    let mut world = room();
    // A decal on the front: not the side's own face.
    let mut decal = World::default();
    add(
        &mut decal,
        aabb([0., 0., 0.], [16., 32., 16.]),
        "decals/d",
        &["-y"],
        9,
    );
    world.surfaces.insert(0, decal.surfaces.remove(0));
    let (placed, light) = lift(&world, BOX).unwrap();
    assert_eq!(placed.origin, [32., 16., 24.]);
    assert_eq!((placed.lifted, placed.contents), (Some(BOX), 1));
    assert_eq!(
        placed.sides["-z"].material, "box/side",
        "nodraw is never shown"
    );
    let model = placed.model(&light);
    let centre = Vec3::from(placed.origin);
    for facing in SIDES {
        let b = aabb(BOX[0], BOX[1]);
        let whole = area(&world.surfaces, facing, side_at(b, facing), b);
        let (own, at) = (aabb(placed.min, placed.max), facing.name());
        let shown = area(&model.surfaces, facing, side_at(own, facing), own);
        let (x, y) = facing.tangents();
        let size = b.max - b.min;
        assert!(
            (shown - size[x] * size[y]).abs() < 1.,
            "{at}: {shown}, was {whole}"
        );
    }
    for (surface, t) in triangles(&model.surfaces) {
        assert_eq!(
            (surface.lightmap, &*surface.material),
            (Some(2), "box/side")
        );
        let corners = t.map(|v| v.position);
        assert!(polygon::is_clockwise(corners, t[0].normal), "as decoded");
        let hidden = t[0].normal == Vec3::Y || t[0].normal == -Vec3::Z;
        for v in t {
            let p = v.position + centre;
            if !hidden {
                assert!(
                    (v.uv - turned(p)).length() < 1e-3,
                    "{p}: {} {}",
                    v.uv,
                    turned(p)
                );
                assert!((v.light_uv - lit_at(p)).length() < 1e-4, "{p}");
            }
        }
    }
    let text = serde_json::to_string(&placed).unwrap();
    assert_eq!(serde_json::from_str::<Placed>(&text).unwrap(), placed);
}

/// Sides grown past the lit part take the light at its edge; painting a texture drops the map's.
#[test]
fn a_lifted_brush_stays_lit_when_resized_and_painted() {
    let (placed, light) = lift(&room(), BOX).unwrap();
    let size = |min, max| {
        placed
            .sized(Size {
                entity: 0,
                min,
                max,
            })
            .unwrap()
    };
    let grown = size([-32., -40., -24.], [96., 16., 60.]);
    let model = grown.model(&light);
    let b = aabb(grown.min, grown.max);
    for facing in SIDES {
        let (x, y) = facing.tangents();
        let size = b.max - b.min;
        let shown = area(&model.surfaces, facing, side_at(b, facing), b);
        assert!(
            (shown - size[x] * size[y]).abs() < 2.,
            "{}: {shown}",
            facing.name()
        );
    }
    let range = light.iter().flat_map(|l| l.light_uv);
    let (lo, hi) = range.fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(p), h.max(p)));
    for (surface, t) in triangles(&model.surfaces) {
        assert_eq!(surface.lightmap, Some(2));
        for v in t {
            let (lo, hi) = (lo - 1e-5, hi + 1e-5);
            assert!(v.light_uv.cmpge(lo).all() && v.light_uv.cmple(hi).all());
        }
    }
    let small = size([-8.; 3], [8.; 3]).model(&light);
    let small_box = aabb([-8.; 3], [8.; 3]);
    let top = area(&small.surfaces, SIDES[5], 8., small_box);
    assert!((top - 256.).abs() < 1., "{top}");
    let paint = |texture| Painting {
        entity: 0,
        side: "all".into(),
        material: Some("new/m".into()),
        texture,
    };
    let kept = placed.painted(&paint(None)).unwrap();
    assert_eq!(kept.sides["+z"].mapping, placed.sides["+z"].mapping);
    let fresh = placed.painted(&paint(Some(Default::default()))).unwrap();
    assert_eq!(fresh.sides["+z"].mapping, None);
}

#[test]
fn only_visible_boxes_are_lifted() {
    let mut world = room();
    assert!(
        lift(&world, [[0.; 3], [9.; 3]])
            .unwrap_err()
            .contains("no brush")
    );
    let floor = [[-256., -256., -16.], [256., 256., 0.]];
    assert!(lift(&world, floor).is_ok());
    world.brushes[0].contents = 8;
    assert_eq!(
        lift(&world, BOX).unwrap().0.model(&[]).brushes[0].contents,
        8,
        "a grate"
    );
    world.brushes[0].contents = 0x10000;
    assert!(lift(&world, BOX).unwrap_err().contains("invisible"));
    world.brushes[0].contents = 1;
    world.surfaces.retain(|s| s.material != "box/side");
    assert!(lift(&world, BOX).unwrap_err().contains("no face"));
    // Not lit by the map: lit like a model.
    let mut unlit = room();
    unlit.surfaces.iter_mut().for_each(|s| s.lightmap = None);
    assert!(light(&unlit, BOX).is_empty());
}

/// Taking the box away leaves no hole in the floor or wall, on a load and live alike, with
/// their own texture carried on and light from next to it.
#[test]
fn what_a_removed_brush_hid_gets_faces() {
    let remove = Edit::Remove { brush: BOX };
    let mut stored = room();
    apply(&mut stored, &remove).unwrap();
    // The host flips the winding of a running map.
    let mut live = room();
    let flip = |w: &mut World| {
        let all = w.surfaces.iter_mut();
        all.for_each(|s| {
            s.indices
                .as_chunks_mut::<3>()
                .0
                .iter_mut()
                .for_each(|t| t.swap(1, 2))
        });
    };
    flip(&mut live);
    let before = live.surfaces.len();
    let change = apply_live(&mut live, &remove).unwrap().unwrap();
    assert!((before..live.surfaces.len()).all(|s| change.surfaces.contains(&s)));
    assert_eq!(live.surfaces.len(), before + 2);
    flip(&mut live);
    for world in [&stored, &live] {
        let b = aabb(BOX[0], BOX[1]);
        assert!((area(&world.surfaces, SIDES[5], 0., b) - 64. * 32.).abs() < 1.);
        assert!((area(&world.surfaces, SIDES[2], 32., b) - 64. * 48.).abs() < 1.);
        for (surface, t) in triangles(&world.surfaces[before..]) {
            let floor = t[0].normal == Vec3::Z;
            assert_eq!(surface.material, if floor { "floor/a" } else { "wall/a" });
            assert_eq!(surface.lightmap, Some(1));
            assert!(polygon::is_clockwise(t.map(|v| v.position), t[0].normal));
            for v in t {
                assert!(
                    (v.uv - turned(v.position)).length() < 1e-3,
                    "{}",
                    v.position
                );
            }
        }
    }
}

/// Cutting through a brush and moving one away uncover the same way.
#[test]
fn cuts_and_moves_fill_what_they_open() {
    let b = aabb(BOX[0], BOX[1]);
    let mut cut = room();
    let hole = [[16., -1., 8.], [48., 33., 40.]];
    let edit = Edit::Cut {
        brush: BOX,
        hole,
        material: "hole/m".into(),
        texture: Default::default(),
    };
    apply(&mut cut, &edit).unwrap();
    assert!((area(&cut.surfaces, SIDES[2], 32., b) - 32. * 32.).abs() < 1.);
    assert!(
        area(&cut.surfaces, SIDES[5], 0., b) < 1.,
        "the floor stays covered"
    );
    let mut moved = room();
    let reshape = Edit::Reshape {
        brush: BOX,
        min: [32., 0., 0.],
        max: [96., 32., 48.],
        texture: None,
    };
    apply(&mut moved, &reshape).unwrap();
    assert!((area(&moved.surfaces, SIDES[5], 0., b) - 32. * 32.).abs() < 1.);
}

/// Only what is really open is filled: not under another brush, not the sky, a slope only to
/// its edge, and one face where two brushes show the same one.
#[test]
fn only_open_sides_are_filled() {
    let fill = |world: &mut World| {
        let first = world.surfaces.len();
        let region = aabb(BOX[0], BOX[1]);
        assert_eq!(
            crate::fill::uncovered(world, region, "some/m").len(),
            world.surfaces.len() - first
        );
        world.surfaces.split_off(first)
    };
    let floor = aabb([-256., -256., -16.], [256., 256., 0.]);
    let b = aabb(BOX[0], BOX[1]);
    let mut world = World::default();
    add(&mut world, floor, "floor/a", &[], 1);
    // Another brush stands on half of it, and two floors overlap.
    add(
        &mut world,
        aabb([0., 0., 0.], [32., 32., 8.]),
        "low/a",
        &[],
        1,
    );
    add(&mut world, floor, "floor/b", &[], 1);
    // A triangle without an area covers nothing.
    let mut flat = World::default();
    add(&mut flat, floor, "floor/a", &["+z"], 1);
    flat.surfaces[0].indices = vec![0, 0, 1];
    world.surfaces.append(&mut flat.surfaces);
    let faces = fill(&mut world);
    assert!((area(&faces, SIDES[5], 0., b) - 32. * 32.).abs() < 1.);
    assert!((area(&faces, SIDES[5], 8., b) - 32. * 32.).abs() < 1.);
    world.surfaces.extend(faces);
    assert!(fill(&mut world).is_empty(), "filled once");

    let mut sky = World::default();
    add(&mut sky, floor, "tools/toolsskybox", &[], 1);
    assert!(fill(&mut sky).is_empty());
    let mut bare = World::default();
    add(&mut bare, floor, "tools/toolsnodraw", &[], 1);
    assert_eq!(fill(&mut bare)[0].material, "some/m");

    // A slope rising through the box along x.
    let mut slope = World::default();
    let mut wedge = floor.brush(1);
    wedge.planes.retain(|p| p.normal != Vec3::Z);
    let normal = Vec3::new(-1., 0., 1.).normalize();
    wedge.planes.push(Plane {
        normal,
        distance: normal.dot(Vec3::new(32., 0., 0.)),
    });
    slope.brushes.push(Brush { ..wedge });
    slope.brush_side_materials.push(vec!["rock/a".into(); 6]);
    let faces = fill(&mut slope);
    let total: f32 = triangles(&faces)
        .iter()
        .map(|(_, t)| polygon::area(t.map(|v| v.position)))
        .sum();
    assert!((total - 32. * 32. * 2f32.sqrt()).abs() < 1., "{total}");
}
