use super::page::sample;
use super::*;
use crate::geometry::{Aabb, Facing, Rect, quad};
use modkit_core::lighting::{EmitType, LightingData, WorldLight};
use modkit_core::{Entity, Surface};

const UP: Facing = Facing { axis: 2, sign: 1. };

fn recorded(kind: EmitType, normal: Vec3, intensity: f32) -> WorldLight {
    WorldLight {
        origin: Vec3::ZERO,
        intensity: Vec3::splat(intensity),
        normal,
        kind,
        style: 0,
        stopdot: 0.,
        stopdot2: 0.,
        exponent: 0.,
        radius: 0.,
        attenuation: [0.; 3],
        flags: 0,
    }
}

fn solid(world: &mut World, min: [f32; 3], max: [f32; 3], material: &str) {
    let b = Aabb {
        min: min.into(),
        max: max.into(),
    };
    world.brushes.push(b.brush(1));
    world
        .brush_side_materials
        .push(vec![material.to_owned(); 6]);
}

fn floor(world: &mut World, z: f32, half: f32) {
    let rect = Rect {
        min: Vec2::splat(-half),
        max: Vec2::splat(half),
    };
    world.surfaces.push(quad("a/floor", UP, z, rect, 64.));
}

/// A floor of 256 by 256 with its brush, under a sky 512 up, lit straight down by `sun` and by
/// `sky` from all over.
fn open_ground(sun: f32, sky: f32) -> World {
    let mut world = World::default();
    solid(
        &mut world,
        [-1000., -1000., -16.],
        [1000., 1000., 0.],
        "a/floor",
    );
    solid(
        &mut world,
        [-9000., -9000., 512.],
        [9000., 9000., 528.],
        "tools/toolsskybox",
    );
    floor(&mut world, 0., 128.);
    world.lighting = Some(std::sync::Arc::new(LightingData {
        lights: vec![
            recorded(EmitType::Sky, Vec3::NEG_Z, sun),
            recorded(EmitType::SkyAmbient, Vec3::ZERO, sky),
        ],
        ..Default::default()
    }));
    world
}

fn bake(world: &mut World) {
    let surfaces = 0..world.surfaces.len();
    added(world, surfaces, 0);
}

fn added(world: &mut World, surfaces: Range<usize>, entities: usize) {
    let before = Before::new(world, true);
    light(world, (surfaces, entities), (&before, &Cache::default(), 0));
}

/// The plain light and that of the three directions at (x, y) of a horizontal face.
fn at(world: &World, face: &Surface, p: Vec2) -> [f32; 4] {
    let page = &world.lightmaps[face.lightmap.expect("lit")];
    // Two opposite corners.
    let far = |v: &&modkit_core::Vertex| v.position.x + v.position.y;
    let by = |a: &&modkit_core::Vertex, b: &&modkit_core::Vertex| far(a).total_cmp(&far(b));
    let a = face.vertices.iter().min_by(by).expect("a corner");
    let c = face.vertices.iter().max_by(by).expect("a corner");
    let t = (p - a.position.truncate()) / (c.position - a.position).truncate();
    let uv = a.light_uv + (c.light_uv - a.light_uv) * t;
    let layer = |rgba: &Vec<u16>| {
        let page = modkit_core::Lightmap {
            rgba: rgba.clone(),
            bump: None,
            ..*page
        };
        sample(&page, uv).x
    };
    let bump = page.bump.as_deref().expect("directions");
    [
        layer(&page.rgba),
        layer(&bump[0]),
        layer(&bump[1]),
        layer(&bump[2]),
    ]
}

#[test]
fn half_floats_go_both_ways() {
    for value in [0., 1e-6, 0.75, 1., 3.5, 100.] {
        assert!((page::whole(page::half(value)) - value).abs() <= value * 1e-3 + 1e-7);
    }
}

#[test]
fn open_ground_gets_all_of_the_sun_and_the_sky() {
    let mut world = open_ground(2., 0.5);
    bake(&mut world);
    let light = at(&world, &world.surfaces[0], Vec2::ZERO);
    assert!((light[0] - 2.5).abs() < 0.02, "{light:?}");
    let mean = (light[1] + light[2] + light[3]) / 3.;
    assert!((mean - light[0]).abs() < 0.02, "{light:?}");
}

#[test]
fn a_box_shades_the_ground_under_it_only() {
    let mut world = open_ground(2., 0.);
    solid(&mut world, [-32., -32., 64.], [32., 32., 96.], "a/box");
    bake(&mut world);
    let light = |x: f32| at(&world, &world.surfaces[0], Vec2::new(x, 0.))[0];
    assert!(
        light(0.) < 0.01 && light(100.) > 1.99,
        "{} {}",
        light(0.),
        light(100.)
    );
}

#[test]
fn the_sun_comes_into_a_room_through_its_hole_and_lights_the_rest_of_it() {
    let mut world = open_ground(2., 0.);
    world
        .reflectivity
        .insert("a/floor".into(), Vec3::splat(0.5));
    // A lid with a hole of 64 over the middle, on walls.
    for (min, max) in [([-144., -144.], [-32., 144.]), ([32., -144.], [144., 144.])] {
        solid(
            &mut world,
            [min[0], min[1], 96.],
            [max[0], max[1], 112.],
            "a/lid",
        );
    }
    for (low, high) in [(-144., -32.), (32., 144.)] {
        solid(&mut world, [-32., low, 96.], [32., high, 112.], "a/lid");
    }
    for side in [-1f32, 1.] {
        let (low, high) = (
            (128. * side).min(144. * side),
            (128. * side).max(144. * side),
        );
        solid(&mut world, [low, -144., 0.], [high, 144., 96.], "a/wall");
        solid(&mut world, [-144., low, 0.], [144., high, 96.], "a/wall");
    }
    let ceiling = Rect {
        min: Vec2::splat(-128.),
        max: Vec2::new(-32., 128.),
    };
    let down = Facing { axis: 2, sign: -1. };
    world
        .surfaces
        .push(quad("a/floor", down, 96., ceiling, 64.));
    bake(&mut world);
    let [floor, ceiling] = &world.surfaces[..] else {
        panic!("two faces");
    };
    assert!(at(&world, floor, Vec2::ZERO)[0] > 1.95);
    let lit = at(&world, ceiling, Vec2::new(-64., 0.))[0];
    assert!(
        lit > 0.05 && lit < 0.6,
        "the floor's light on the ceiling: {lit}"
    );
    let aside = at(&world, floor, Vec2::new(-90., 0.))[0];
    assert!(
        aside > 0.001 && aside < lit,
        "and back on the floor: {aside}"
    );
}

/// A lamp with half its light at 128 units, as the fixtures add one.
fn lamp(at: [f32; 3]) -> Entity {
    let pairs = [
        ("classname", "light".to_owned()),
        ("origin", format!("{} {} {}", at[0], at[1], at[2])),
        ("_light", "255 255 255 255".to_owned()),
        ("_fifty_percent_distance", "128".to_owned()),
        ("_zero_percent_distance", "400".to_owned()),
    ];
    Entity {
        properties: pairs.map(|(k, v)| (k.to_owned(), v)).into(),
    }
}

#[test]
fn only_added_lamps_shine_and_an_entity_that_casts_shadows_stops_them() {
    let mut world = World::default();
    solid(
        &mut world,
        [-1000., -1000., -16.],
        [1000., 1000., 0.],
        "a/floor",
    );
    floor(&mut world, 0., 128.);
    world.entities = vec![lamp([0., 0., 8.]), lamp([0., 0., 128.])];
    let before = world.clone();
    added(&mut world, 0..1, 1);
    let under = at(&world, &world.surfaces[0], Vec2::ZERO)[0];
    assert!((under - 0.5).abs() < 0.02, "half at 128 units: {under}");

    let mut shaded = before;
    let b = Aabb {
        min: Vec3::splat(-24.),
        max: Vec3::splat(24.),
    };
    shaded.brush_models.push(modkit_core::BrushModel {
        id: 7,
        brushes: vec![b.brush(1)],
        mins: b.min,
        maxs: b.max,
        ..Default::default()
    });
    let keys = [
        ("classname", "func_brush"),
        ("model", "*7"),
        ("origin", "0 0 64"),
        (CASTS, "1"),
    ];
    shaded.entities.push(Entity {
        properties: keys.map(|(k, v)| (k.to_owned(), v.to_owned())).into(),
    });
    added(&mut shaded, 0..1, 1);
    assert!(at(&shaded, &shaded.surfaces[0], Vec2::ZERO)[0] < 0.01);
}

#[test]
fn a_bumped_face_is_brighter_in_the_direction_its_light_comes_from() {
    let mut world = open_ground(1., 0.);
    let low = Vec3::new(-0.8, 0., -0.6);
    let lighting = std::sync::Arc::get_mut(world.lighting.as_mut().unwrap()).unwrap();
    lighting.lights[0].normal = low;
    bake(&mut world);
    let light = at(&world, &world.surfaces[0], Vec2::ZERO);
    assert!((light[0] - 0.6).abs() < 0.01, "{light:?}");
    // The texture runs along +x, so the first direction leans to the sun.
    assert!(
        light[1] > 2. * light[2] && light[1] > 2. * light[3],
        "{light:?}"
    );
}

#[test]
fn the_same_world_bakes_to_the_same_texels() {
    let world = || {
        let mut world = open_ground(2., 0.3);
        solid(&mut world, [-32., -32., 64.], [32., 32., 96.], "a/box");
        world.entities.push(lamp([40., 10., 30.]));
        bake(&mut world);
        world.lightmaps.remove(0)
    };
    let (a, b) = (world(), world());
    assert!(a.rgba == b.rgba && a.bump == b.bump);
}

#[test]
fn a_bake_is_kept_for_the_same_key() {
    let cache = Cache::default();
    let bake = |key: u64, sun: f32| {
        let mut world = open_ground(sun, 0.);
        let before = Before::new(&world, true);
        light(&mut world, (0..1, 0), (&before, &cache, key));
        at(&world, &world.surfaces[0], Vec2::ZERO)[0]
    };
    assert!((bake(1, 1.) - 1.).abs() < 0.01);
    assert!((bake(1, 2.) - 1.).abs() < 0.01, "the kept one");
    assert!((bake(2, 2.) - 2.).abs() < 0.01);
    for key in 3..20 {
        bake(key, 0.5);
    }
    assert!(
        (bake(1, 2.) - 2.).abs() < 0.01,
        "only the last few are kept"
    );
}

/// Open ground with light of its own on a page, as a map has it: what `bake` gives it.
fn compiled(sun: f32) -> World {
    let mut world = open_ground(sun, 0.2);
    bake(&mut world);
    world
}

/// Bakes after `change`; returns the light at some places of the ground, and how many faces the
/// parts whose light changed came to.
fn changed(
    world: &mut World,
    change: impl Fn(&mut World),
    places: &[[f32; 2]],
) -> (Vec<f32>, usize) {
    let before = Before::new(world, true);
    let entities = world.entities.len();
    change(world);
    let none = world.surfaces.len()..world.surfaces.len();
    let moved = light(world, (none, entities), (&before, &Cache::default(), 0));
    let faces = moved.len();
    world.surfaces.extend(moved);
    let ground = world.surfaces.iter().rfind(|s| !s.indices.is_empty());
    let ground = ground.expect("the ground").clone();
    let light = |p: &[f32; 2]| at(world, &ground, Vec2::from(*p))[0];
    (places.iter().map(light).collect(), faces)
}

#[test]
fn a_new_box_shades_the_maps_own_ground_and_no_more_than_that() {
    let mut world = compiled(2.);
    let page = world.lightmaps[0].rgba.clone();
    let places = [[0., 0.], [112., 112.]];
    let put = |w: &mut World| solid(w, [-32., -32., 64.], [32., 32., 96.], "a/box");
    let (light, faces) = changed(&mut world, put, &places);
    assert_eq!(faces, 1);
    assert!(light[0] < 0.2, "{light:?}");
    assert!((light[1] - 2.2).abs() < 0.1, "{light:?}");
    assert!(page == world.lightmaps[0].rgba, "the map's own page stays");
    assert_eq!(world.lightmaps.len(), 2);

    // Taking it away again gives the light back.
    let gone = |w: &mut World| w.brushes.last_mut().unwrap().planes.clear();
    let (light, _) = changed(&mut world, gone, &places);
    assert!((light[0] - 2.2).abs() < 0.1, "{light:?}");
}

#[test]
fn ground_out_of_reach_of_a_change_keeps_its_faces_and_page() {
    let mut world = compiled(2.);
    let far = |w: &mut World| solid(w, [900., 900., 64.], [932., 932., 96.], "a/box");
    let (_, faces) = changed(&mut world, far, &[]);
    assert_eq!((faces, world.lightmaps.len()), (0, 1));
}

#[test]
fn a_new_lamp_shines_on_the_maps_own_ground() {
    let mut world = compiled(0.);
    let add = |w: &mut World| w.entities.push(lamp([0., 0., 128.]));
    let (light, _) = changed(&mut world, add, &[[0., 0.]]);
    assert!((light[0] - 0.7).abs() < 0.03, "{light:?}");
}

#[test]
fn a_static_prop_that_is_gone_takes_its_shadow_along() {
    // Compiled in the shade of something the world does not have: the prop.
    let mut world = open_ground(2., 0.2);
    solid(&mut world, [-32., -32., 64.], [32., 32., 96.], "a/crown");
    bake(&mut world);
    world.brushes.pop();
    world.brush_side_materials.pop();
    let tree = |x: f32| modkit_core::ModelInstance {
        background: false,
        model: "a/tree.mdl".into(),
        origin: Vec3::new(x, 0., 0.),
        angles: Vec3::ZERO,
        skin: 0,
        body: 0,
        scale: 1.,
        kind: "static_prop".into(),
        solid: false,
        solid_mode: None,
        entity: None,
    };
    world.model_instances = vec![tree(0.), tree(300.)];
    let mut other = world.clone();
    let fell = |n: usize| {
        move |w: &mut World| {
            w.removed_static_props.insert(n);
        }
    };
    let (light, _) = changed(&mut world, fell(0), &[[0., 0.]]);
    assert!((light[0] - 2.2).abs() < 0.1, "{light:?}");
    let (light, faces) = changed(&mut other, fell(1), &[[0., 0.]]);
    assert!(
        faces == 0 && light[0] < 0.3,
        "another's shadow stays: {light:?}"
    );
}

/// Faces of the installed map baked as if they were new come out as its compiler left them.
#[test]
#[ignore = "needs the owned installation"]
fn owned_station_faces_bake_as_compiled() {
    use source_assets::{bsp::Bsp, install, vpk::Vfs};
    let vfs = Vfs::mount_game(&install::discover().unwrap(), "hl2").unwrap();
    let map = vfs.read("maps/d1_trainstation_02.bsp").unwrap().unwrap();
    let mut world = Bsp::parse(&map).unwrap().world("m").unwrap();
    let regions = [
        ("street", [-3100., -1400., -10.], [-2500., -500., 470.]),
        ("station", [-4400., -900., 0.], [-3500., 400., 400.]),
    ];
    for (name, low, high) in regions {
        let first = world.surfaces.len();
        let mut faces = Vec::new();
        let mut compiled = Vec::new();
        for surface in &world.surfaces {
            let Some(page) = surface.lightmap.filter(|_| !surface.background) else {
                continue;
            };
            for t in surface.indices.as_chunks::<3>().0 {
                let corners = t.map(|i| surface.vertices[i as usize].clone());
                let p = corners.each_ref().map(|v| v.position);
                let middle = (p[0] + p[1] + p[2]) / 3.;
                let here = middle.cmpge(low.into()).all() && middle.cmple(high.into()).all();
                let size = (p[1] - p[0]).cross(p[2] - p[0]).length();
                if !here || size < 800. || corners[0].skin.is_some() {
                    continue;
                }
                let uv = corners.iter().map(|v| v.light_uv).sum::<Vec2>() / 3.;
                compiled.push(sample(&world.lightmaps[page], uv));
                faces.push(Surface {
                    vertices: corners.into(),
                    indices: vec![0, 1, 2],
                    lightmap: None,
                    ..surface.clone()
                });
            }
        }
        world.surfaces.extend(faces);
        let entities = world.entities.len();
        let start = std::time::Instant::now();
        let faces = first..world.surfaces.len();
        added(&mut world, faces.clone(), entities);
        let took = start.elapsed();
        let mut ratios = Vec::new();
        for (face, compiled) in world.surfaces[faces].iter().zip(&compiled) {
            let uv = face.vertices.iter().map(|v| v.light_uv).sum::<Vec2>() / 3.;
            let ours = sample(&world.lightmaps[face.lightmap.unwrap()], uv);
            if compiled.element_sum() > 0.015 {
                ratios.push(ours.element_sum() / compiled.element_sum());
            }
        }
        ratios.sort_by(f32::total_cmp);
        let part = |f: f32| ratios[(f * (ratios.len() - 1) as f32) as usize];
        let texels: usize = world.lightmaps.last().unwrap().rgba.len() / 4;
        eprintln!(
            "{name}: {} faces, page {texels} texels, {took:?}; ours over compiled: {:.2} {:.2} {:.2} {:.2} {:.2}",
            ratios.len(),
            part(0.1),
            part(0.25),
            part(0.5),
            part(0.75),
            part(0.9)
        );
        // Static props (trees, poles) shade the street and are not in the world yet here.
        let open = if name == "street" { 0.25 } else { 0.5 };
        assert!((0.94..1.06).contains(&part(open)), "{name}: {}", part(open));
        world.surfaces.truncate(first);
        world.lightmaps.pop();
    }
}
