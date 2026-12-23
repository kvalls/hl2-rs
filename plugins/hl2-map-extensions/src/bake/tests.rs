mod door_edits;
mod doors;
mod switched;

use super::page::sample;
use super::*;
use crate::geometry::{Aabb, Facing, Rect, quad, rect_minus};
use modkit_core::lighting::{EmitType, LightingData, WorldLight};
use modkit_core::world_extension::WorldExtension;
use modkit_core::{ConvexPiece, Entity, ModelInstance, Surface};
use std::collections::BTreeMap;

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

/// A tree whose shape is its crown, 64 wide and 64 up.
const TREE: &str = "a/tree.mdl";

fn models() -> BTreeMap<String, Vec<ConvexPiece>> {
    let corner = |n: u32| {
        let side = |bit: u32| if n & bit == 0 { -32. } else { 32. };
        Vec3::new(side(1), side(2), 80. + side(4) / 2.)
    };
    let sides = [
        [0, 1, 2],
        [4, 5, 6],
        [0, 1, 4],
        [2, 3, 6],
        [0, 2, 4],
        [1, 3, 5],
    ];
    let crown = ConvexPiece {
        vertices: (0..8).map(corner).collect(),
        indices: sides.to_vec(),
    };
    BTreeMap::from([(TREE.to_owned(), vec![crown])])
}

fn tree(x: f32) -> ModelInstance {
    ModelInstance {
        background: false,
        model: "A/Tree.mdl".into(),
        origin: Vec3::new(x, 0., 0.),
        angles: Vec3::ZERO,
        skin: 0,
        body: 0,
        scale: 1.,
        kind: "static_prop".into(),
        solid: false,
        solid_mode: None,
        entity: None,
        look: String::new(),
    }
}

fn bake(world: &mut World) {
    added(world, 0, 0);
}

/// Bakes the faces and lights from these on, as if all that shades were there before.
fn added(world: &mut World, surfaces: usize, entities: usize) {
    let mut before = Before::new(world, true);
    before.count = (surfaces, entities);
    light(world, &models(), (&before, &Cache::default(), 0));
}

/// Where `p` lies on a rectangle's lightmap page.
fn place(face: &Surface, p: Vec2) -> Vec2 {
    // Two opposite corners.
    let far = |v: &&modkit_core::Vertex| v.position.x + v.position.y;
    let by = |a: &&modkit_core::Vertex, b: &&modkit_core::Vertex| far(a).total_cmp(&far(b));
    let a = face.vertices.iter().min_by(by).expect("a corner");
    let c = face.vertices.iter().max_by(by).expect("a corner");
    let t = (p - a.position.truncate()) / (c.position - a.position).truncate();
    a.light_uv + (c.light_uv - a.light_uv) * t
}

fn at_color(world: &World, face: &Surface, p: Vec2) -> Vec3 {
    let page = &world.lightmaps[face.lightmap.expect("lit")];
    sample(page, place(face, p))
}

/// The plain light and that of the three directions at (x, y) of a horizontal face.
fn at(world: &World, face: &Surface, p: Vec2) -> [f32; 4] {
    let page = &world.lightmaps[face.lightmap.expect("lit")];
    let uv = place(face, p);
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

/// As the map compiler has it, a look at the sky goes on in the 3D skybox from where the sky
/// camera shows the place it left.
#[test]
fn a_box_in_the_3d_skybox_shades_the_ground_of_the_map() {
    let mut world = open_ground(2., 0.);
    let out = Vec3::new(20_000., 0., 0.);
    let sky = "tools/toolsskybox";
    solid(
        &mut world,
        [19_000., -999., 200.],
        [21_000., 999., 216.],
        sky,
    );
    // A sixteenth of 64 by 64 by 32.
    solid(&mut world, [19_998., -2., 4.], [20_002., 2., 6.], "a/box");
    let rect = Rect {
        min: Vec2::new(19_500., -500.),
        max: Vec2::new(20_500., 500.),
    };
    let mut ground = quad("a/floor", UP, 0., rect, 64.);
    ground.background = true;
    world.surfaces.push(ground);
    world.background_camera = Some(modkit_core::BackgroundCamera {
        origin: out,
        scale: 16.,
    });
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

#[test]
fn a_ceiling_on_a_brush_of_the_sky_shell_keeps_the_sky_out() {
    let mut world = open_ground(2., 0.5);
    // The sky shell hangs low over all of the floor; only half of it has a ceiling.
    let low = ([-600., -600., 96.], [600., 600., 112.]);
    solid(&mut world, low.0, low.1, "tools/toolsskybox");
    let half = Rect {
        min: Vec2::splat(-600.),
        max: Vec2::new(0., 600.),
    };
    let down = Facing { axis: 2, sign: -1. };
    world.surfaces.push(quad("a/floor", down, 96., half, 64.));
    bake(&mut world);
    let lit = |x: f32| at(&world, &world.surfaces[0], Vec2::new(x, 0.))[0];
    assert!(lit(100.) > 2., "under the sky: {}", lit(100.));
    assert!(lit(-100.) < 0.5, "under the ceiling: {}", lit(-100.));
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
fn a_lamp_the_map_switches_does_not_shine_and_an_entity_that_casts_shadows_stops_them() {
    let mut world = World::default();
    solid(
        &mut world,
        [-1000., -1000., -16.],
        [1000., 1000., 0.],
        "a/floor",
    );
    floor(&mut world, 0., 128.);
    let mut own = lamp([0., 0., 8.]);
    own.properties.push(("style".to_owned(), "32".to_owned()));
    world.entities = vec![own, lamp([0., 0., 128.])];
    let before = world.clone();
    added(&mut world, 0, 1);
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
    added(&mut shaded, 0, 1);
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
        let mut before = Before::new(&world, true);
        before.count.0 = 0;
        light(&mut world, &models(), (&before, &cache, key));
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
    change(world);
    let (moved, _) = light(world, &models(), (&before, &Cache::default(), 0));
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
fn static_props_shade_what_is_new_and_take_their_shadows_along() {
    let mut world = open_ground(2., 0.2);
    world.model_instances = vec![tree(0.), tree(90.)];
    world.model_instances[1].angles.y = 45.;
    bake(&mut world);
    let light = |x: f32, y: f32| at(&world, &world.surfaces[0], Vec2::new(x, y))[0];
    assert!(light(0., 0.) < 0.2 && light(-100., 0.) > 2.1);
    // The second one is turned, so it leaves the corners of its square to the sun.
    let corner = [light(90., 0.), light(62., 28.)];
    assert!(corner[0] < 0.2 && corner[1] > 1.5, "{corner:?}");

    let (there, _) = changed(
        &mut world.clone(),
        |w| w.removed_static_props.extend([0]),
        &[[0., 0.], [90., 0.]],
    );
    assert!((there[0] - 2.2).abs() < 0.1 && there[1] < 0.2, "{there:?}");

    let mut pale = open_ground(2., 0.2);
    pale.model_instances = vec![tree(0.)];
    pale.shadowless_static_props.insert(0);
    bake(&mut pale);
    assert!(at(&pale, &pale.surfaces[0], Vec2::ZERO)[0] > 2.1);
}

/// Ground of 256 by 256 that rises along x at 45 degrees from the middle on, made from a flat
/// face as the map has it, lit by `sun` on a page of its own.
fn hill(sun: f32) -> World {
    let mut world = open_ground(sun, 0.);
    world.brushes.remove(0);
    world.brush_side_materials.remove(0);
    let mut ground = world.surfaces.remove(0);
    ground.vertices.clear();
    ground.indices.clear();
    let side = 17;
    for n in 0..side * side {
        let (x, y) = ((n % side) as f32, (n / side) as f32);
        let flat = Vec2::new(x, y) * 16. - 128.;
        ground.vertices.push(modkit_core::Vertex {
            position: flat.extend(flat.x.max(0.)),
            uv: flat / 64.,
            light_uv: (Vec2::new(x, y) + 0.5) / side as f32,
            color: [255; 4],
            skin: None,
            normal: Vec3::Z,
        });
        if n % side + 1 < side && n / side + 1 < side {
            let (a, side) = (n as u32, side as u32);
            let cell = [a, a + side, a + 1, a + 1, a + side, a + side + 1];
            ground.indices.extend(cell);
        }
    }
    let steep = |n: usize| match n % side {
        0..8 => 1.,
        8 => (1. + 0.5f32.sqrt()) / 2.,
        _ => 0.5f32.sqrt(),
    };
    let texels = (0..side * side).flat_map(|n| [sun * steep(n); 3].into_iter().chain([1.]));
    world.lightmaps.push(modkit_core::Lightmap {
        width: side as u16,
        height: side as u16,
        rgba: texels.map(page::half).collect(),
        bump: None,
    });
    ground.lightmap = Some(0);
    world.terrain = vec![ground.clone()];
    world.surfaces.push(ground);
    world
}

#[test]
fn terrain_is_lit_anew_where_it_lies_and_by_its_slope() {
    let lit = |world: &World, x: f32| {
        let ground = world.surfaces.iter().rfind(|s| !s.indices.is_empty());
        let ground = ground.expect("the ground");
        let spot = Vec2::new(x, 0.);
        let vertex = { ground.vertices.iter() }.find(|v| v.position.truncate() == spot);
        let uv = vertex.expect("a vertex").light_uv;
        sample(&world.lightmaps[ground.lightmap.expect("lit")], uv).x
    };
    // A box high over the slope: its shadow falls where the sun's way ends, and nowhere else.
    let mut shaded = hill(2.);
    let put = |w: &mut World| solid(w, [48., -32., 300.], [112., 32., 332.], "a/box");
    let (_, faces) = changed(&mut shaded, put, &[]);
    assert_eq!(faces, 1);
    assert!(lit(&shaded, 80.) < 0.03, "{}", lit(&shaded, 80.));
    assert!((lit(&shaded, -64.) - 2.).abs() < 0.01);
    assert!((lit(&shaded, 16.) - 2f32.sqrt()).abs() < 0.02);

    // A lamp straight above shines on the slope at its slant, over its true height.
    let mut lamped = hill(0.);
    let add = |w: &mut World| w.entities.push(lamp([64., 0., 64. + 128.]));
    changed(&mut lamped, add, &[]);
    let expected = 0.5 * 0.5f32.sqrt();
    let light = lit(&lamped, 64.);
    assert!((light - expected).abs() < 0.03, "{light} for {expected}");
}

/// The ground of `open_ground(2., 0.2)` with a box of 64 on four legs' height over it, its sides
/// as in `look` (JSON): the light at `p` on the ground, and the box.
fn under_a_box(extensions: &crate::MapExtensions, p: Vec2) -> (Vec3, Vec<Surface>) {
    let mut world = open_ground(2., 0.2);
    bake(&mut world);
    extensions.extend("hl2", "m", &mut world, &models());
    let shown = || world.surfaces.iter().filter(|s| !s.indices.is_empty());
    let holds = |s: &&Surface| {
        s.material == "a/floor"
            && s.indices.as_chunks::<3>().0.iter().any(|t| {
                let [a, b, c] = t.map(|i| s.vertices[i as usize].position.truncate());
                let side = |a: Vec2, b: Vec2| (b - a).perp_dot(p - a);
                let sides = [side(a, b), side(b, c), side(c, a)];
                sides.iter().all(|s| *s >= 0.) || sides.iter().all(|s| *s <= 0.)
            })
    };
    let ground = shown().find(holds).expect("ground");
    let light = at_color(&world, ground, p);
    let sides = shown().filter(|s| s.material.starts_with("a/box"));
    (light, sides.cloned().collect())
}

fn with_box(look: &str) -> crate::MapExtensions {
    let map = format!(
        r#"{{ "game": "hl2", "map": "m", "brushes": [{{ "op": "add", "min": [32, 32, 16],
        "max": [96, 96, 80], "material": {look} }}] }}"#
    );
    crate::MapExtensions::parse(&[], &[&map]).unwrap()
}

/// A look changes light as the map's compiler has it: its colour is what the face hands on, one
/// seen through lets the sun in, one that glows shines on what is around, and gloss changes none.
#[test]
fn a_look_changes_the_light_around_it() {
    let (shade, beside) = (Vec2::splat(64.), Vec2::new(24., 64.));
    let on = |look: &str, p| under_a_box(&with_box(look), p).0;
    let plain = on(r#""a/box""#, shade);
    assert!(plain.max_element() < 0.6, "{plain}");
    let glass = on(r#"{ "base": "a/box", "opacity": 0.5 }"#, shade);
    let open = on(r#""a/box""#, Vec2::splat(-100.));
    assert!((glass - open).abs().max_element() < 0.1, "{glass} {open}");
    let red = on(r#"{ "base": "a/box", "tint": [255, 0, 0] }"#, beside);
    assert!(red.x > red.y + 0.03 && red.y == red.z, "{red}");
    let glowing = on(r#"{ "base": "a/box", "glow": 1.5 }"#, shade);
    assert!(glowing.x > plain.x + 0.2, "{glowing} {plain}");
    let glossy = on(r#"{ "base": "a/box", "gloss": 2 }"#, shade);
    assert_eq!(glossy, plain);
}

/// `with_box` and a second file with `edit` for the box, as brush commands store them.
fn painted_box(look: &str, edit: &str) -> crate::MapExtensions {
    let map = |name: &str, brushes: &str| {
        format!(r#"{{ "game": "hl2", "map": "m", "name": "{name}", "brushes": [{brushes}] }}"#)
    };
    let add = format!(
        r#"{{ "op": "add", "min": [32, 32, 16], "max": [96, 96, 80], "material": {look} }}"#
    );
    let paint = format!(
        r#"{{ "op": "paint", "brush": [[32, 32, 16], [96, 96, 80]], "side": "all", "material": {edit} }}"#
    );
    crate::MapExtensions::parse(&[], &[&map("a", &add), &map("edits", &paint)]).unwrap()
}

/// A lamp shade one sees through lights what is around, by as much as it covers.
#[test]
fn a_glowing_face_seen_through_gives_light() {
    let shade = Vec2::splat(64.);
    let on = |look: &str| under_a_box(&with_box(look), shade).0.x;
    let glass = on(r#"{ "base": "a/box", "opacity": 0.8 }"#);
    let lamp = on(r#"{ "base": "a/box", "opacity": 0.8, "glow": 1.5 }"#);
    let faint = on(r#"{ "base": "a/box", "opacity": 0.4, "glow": 1.5 }"#);
    assert!(
        lamp > faint + 0.05 && faint > glass + 0.05,
        "{glass} {faint} {lamp}"
    );
}

/// Paint of another file changes the light of what is there already as if the brush had been
/// made so: one that is seen through no more casts its shadow, and a glow comes and goes.
#[test]
fn paint_that_changes_light_is_baked() {
    let shade = Vec2::splat(64.);
    let made = |look: &str| under_a_box(&with_box(look), shade).0;
    let painted = |look: &str, edit: &str| under_a_box(&painted_box(look, edit), shade).0;
    let (plain, glass) = (r#""a/box""#, r#"{ "base": "a/box", "opacity": 0.5 }"#);
    let lamp = r#"{ "base": "a/box", "glow": 1.5 }"#;
    for (from, to) in [(glass, plain), (plain, lamp), (lamp, plain)] {
        let (made, painted) = (made(to), painted(from, to));
        assert!(
            (made - painted).abs().max_element() < 0.1,
            "{from} {to}: {painted} not {made}"
        );
    }
}

/// The light that falls on a glowing face stays in its lightmap; its glow is in its material.
#[test]
fn a_glow_is_not_baked_into_its_own_face() {
    let of = |look: &str| under_a_box(&with_box(look), Vec2::splat(64.)).1;
    let (plain, glowing) = (of(r#""a/box""#), of(r#"{ "base": "a/box", "glow": 0.6 }"#));
    assert_eq!((plain.len(), glowing.len()), (6, 6));
    assert!(glowing.iter().all(|s| s.material == "a/box?glow=0.6"));
}

/// Files that differ only in gloss, in the map file or in a descriptor, are lit once; any other
/// value of a look, and a face that moves among the others, are lit anew.
#[test]
fn gloss_alone_keeps_the_baked_light() {
    let kinds = |look: &str| {
        let part = format!(
            r#"{{ "id": "x", "kind": "panel", "material": {look}, "thickness": 0, "repeat": 128 }}"#
        );
        [
            source(&part),
            source(&format!(r#"{{ "brushes": [{{ "material": {look} }}] }}"#)),
        ]
    };
    let plain = kinds(r#""a/b""#);
    assert_eq!(plain, kinds(r#"{ "base": "a/b", "gloss": 0.5 }"#));
    let tinted = kinds(r#"{ "base": "a/b", "tint": [1, 2, 3] }"#);
    assert_eq!(
        tinted,
        kinds(r#"{ "base": "a/b", "tint": [1, 2, 3], "gloss": 2 }"#)
    );
    assert_ne!(plain, tinted);
    let mut world = open_ground(1., 1.);
    floor(&mut world, 8., 64.);
    let before = laid_out(&world, 1);
    world.surfaces.swap(0, 1);
    assert_ne!(laid_out(&world, 1), before);
}

/// Faces that brush edits add and uncover get light of their own, though the file has no
/// building, and the map's ground around follows.
#[test]
fn what_brush_edits_add_and_uncover_is_lit() {
    let edits = r#"{ "game": "hl2", "map": "m", "brushes": [
        { "op": "add", "min": [32, 32, 64], "max": [96, 96, 96], "material": "a/box" },
        { "op": "remove", "brush": [[-96, -96, 0], [-32, -32, 32]] }
    ] }"#;
    let mut world = open_ground(2., 0.2);
    solid(&mut world, [-96., -96., 0.], [-32., -32., 32.], "a/pillar");
    // As compiled: no face under the pillar.
    let part = |min: f32, max: f32| Rect {
        min: Vec2::splat(min),
        max: Vec2::splat(max),
    };
    world.surfaces.clear();
    for rect in rect_minus(part(-128., 128.), &[part(-96., -32.)]) {
        world.surfaces.push(quad("a/floor", UP, 0., rect, 64.));
    }
    bake(&mut world);
    let compiled = world.surfaces.len();
    let extensions = crate::MapExtensions::parse(&[], &[edits]).unwrap();
    extensions.extend("hl2", "m", &mut world, &models());
    let shown = world.surfaces.iter().filter(|s| !s.indices.is_empty());
    let up = |s: &&Surface| s.vertices[0].normal.z > 0.5;
    let light = |p: Vec2, z: f32| {
        let faces = shown.clone().filter(up);
        let mut own = faces.filter(|s| {
            let of = |pick: fn(Vec2, Vec2) -> Vec2, from: Vec2| {
                let corners = s.vertices.iter().map(|v| v.position.truncate());
                corners.fold(from, pick)
            };
            let (lo, hi) = (of(Vec2::min, Vec2::MAX), of(Vec2::max, Vec2::MIN));
            (s.vertices[0].position.z - z).abs() < 0.1 && p.cmpge(lo).all() && p.cmple(hi).all()
        });
        at(&world, own.next_back().expect("a face"), p)[0]
    };
    assert!(shown.clone().all(|s| s.lightmap.is_some()));
    assert!(
        (light(Vec2::splat(-64.), 0.) - 2.2).abs() < 0.1,
        "uncovered"
    );
    assert!((light(Vec2::splat(64.), 96.) - 2.2).abs() < 0.1, "added");
    assert!(light(Vec2::splat(64.), 0.) < 0.3, "in its shadow");
    let sides = world.surfaces[compiled..].iter();
    assert_eq!(sides.filter(|s| s.material == "a/box").count(), 6);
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
        let mut before = Before::new(&world, true);
        before.count = (first, entities);
        light(&mut world, &vfs, (&before, &Cache::default(), 0));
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
        assert!((0.94..1.06).contains(&part(0.5)), "{name}: {}", part(0.5));
        world.surfaces.truncate(first);
        world.lightmaps.pop();
    }
}

#[test]
fn reflections_and_comments_leave_the_light_as_it_was_kept() {
    let source = crate::bake::source;
    let plain = source(r#"{ "map": "m", "buildings": [] }"#);
    let glossy = r#"{ // gloss
        "map": "m", "reflections": { "stone/floor": 2 }, "buildings": [] }"#;
    assert_eq!(source(glossy), plain);
    assert_ne!(source(r#"{ "map": "m", "buildings": [1] }"#), plain);
}
