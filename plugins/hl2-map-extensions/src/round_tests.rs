//! Openings into rooms whose walls bend, from the file to the world.

use crate::MapExtensions;
use crate::geometry::Aabb;
use glam::{Vec2, Vec3};
use hl2_map_edit::polygon;
use modkit_core::world_extension::WorldExtension;
use modkit_core::{Surface, World};

const DESCRIPTORS: &[&str] = &[
    r#"{ "id": "w", "kind": "panel", "material": "plaster/wall", "thickness": 8, "repeat": 128 }"#,
    r#"{ "id": "s", "kind": "panel", "material": "stone/side", "thickness": 8, "repeat": 128 }"#,
    r#"{ "id": "r", "kind": "room", "floor": "w", "ceiling": "w", "walls": "w", "reveal": "s" }"#,
    r#"{ "id": "arched", "kind": "window", "shape": { "arch": { "rise": 12 } }, "glass": "g",
        "frame": { "panel": "w", "width": 1.5, "depth": 2 }, "grid": { "columns": 3, "rows": 3 } }"#,
    r#"{ "id": "hole", "kind": "opening", "width": 64, "height": 80 }"#,
    r#"{ "id": "g", "kind": "glass", "classname": "func_breakable", "material": "glass/pane", "thickness": 0.4 }"#,
];
/// The wall of the round room towards -x, from y -44 to 44: three facets, the middle one flat.
const ROUND: &str = r#""outline": [[-60,-44], [-40,-64], [40,-64], [64,0], [40,64], [-40,64], [-60,44], [-64,16], [-64,-16]],
    "min": [-64,-64], "max": [64,64]"#;

/// Where that wall is at `y`.
fn wall_at(y: f32) -> f32 {
    -64. + (y.abs() - 16.).max(0.) / 7.
}

/// A round room behind a flat facade at x -100 through a solid block, with `opening` from y -40
/// to 24 and z 32 to 112.
fn round(opening: &str, more: &str) -> Result<World, String> {
    let text = format!(
        r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "round", "kit": "r", "pose": [0, 0, 0],
        "facades": [{{ "facade_id": "f", "corner": [-100, 64, 0], "facing": 180, "width": 128, "height": 128,
            "openings": [{{ "x": 40, "y": 32, "to": "a", {opening} }}] }}],
        "storeys": [{{ "z": [0, 128], "rooms": [{{ "room_id": "a", {ROUND} }}] }}] }}{more}] }}"#
    );
    built(&text, true)
}

/// The map file's work on a solid block, or on nothing.
fn built(text: &str, solid: bool) -> Result<World, String> {
    let extensions = MapExtensions::parse(DESCRIPTORS, &[text])?;
    let mut world = World::default();
    let block = Aabb {
        min: Vec3::new(-100., -400., -64.),
        max: Vec3::new(400., 400., 192.),
    };
    if solid {
        world.brushes.push(block.brush(1));
        world.brush_side_materials.push(vec![String::new(); 6]);
    }
    extensions
        .dark()
        .extend("hl2", "m", &mut world, &crate::NO_MODELS);
    Ok(world)
}

fn triangles(s: &Surface) -> impl Iterator<Item = [Vec3; 3]> + '_ {
    let all = s.indices.as_chunks::<3>().0.iter();
    all.map(|t| t.map(|i| s.vertices[i as usize].position))
}

fn blocked(world: &World, from: Vec3, to: Vec3) -> bool {
    let hit = world.trace(from, to, Vec3::ZERO, Vec3::ZERO);
    hit.fraction < 1. || hit.start_solid
}

const ARCH: &str = r#""opening": "arched", "width": 64, "height": 80, "depth": 4"#;

/// The sides of a hole end where the round wall is, the wall is whole around the hole and gone
/// in it, and what is solid is just the same.
#[test]
fn a_hole_ends_on_every_facet_of_a_round_room() {
    for (opening, rise) in [(r#""opening": "hole""#, 0f32), (ARCH, 12.)] {
        let world = round(opening, "").unwrap();
        let sides = world.surfaces.iter().filter(|s| s.material == "stone/side");
        let mut bends = 0;
        for v in sides.flat_map(|s| &s.vertices) {
            let p = v.position;
            let front = (p.x + 100.).abs() < 0.01;
            assert!(front || (p.x - wall_at(p.y)).abs() < 0.01, "{p}");
            bends += usize::from(!front && (p.y.abs() - 16.).abs() < 0.01);
        }
        assert!(bends >= 4, "the sill and the top bend with the wall");
        // The room's wall there: 88 by 128 seen from the street, less the hole.
        let seen = |t: [Vec3; 3]| polygon::area(t.map(|p| Vec3::new(0., p.y, p.z)));
        let on = |s: &&Surface| {
            let of = |v: &modkit_core::Vertex| (v.position.x - wall_at(v.position.y)).abs() < 0.01;
            s.material == "plaster/wall" && s.vertices.iter().all(of) && !s.vertices.is_empty()
        };
        let mut covered = 0.;
        for t in world.surfaces.iter().filter(on).flat_map(triangles) {
            covered += seen(t);
            let middle = (t[0] + t[1] + t[2]) / 3.;
            let inside = (-40. ..24.).contains(&middle.y) && (32. ..100.).contains(&middle.z);
            assert!(!inside || seen(t) < 0.01, "a wall in the hole at {middle}");
        }
        let size = Vec2::new(64., 80.);
        let caps = crate::arch::outline(size, rise.max(0.001));
        let hole: f32 = (1..caps.len() - 1)
            .map(|i| (caps[i] - caps[0]).perp_dot(caps[i + 1] - caps[0]) / 2.)
            .sum();
        assert!(
            (covered - (88. * 128. - hole)).abs() < 1.,
            "{covered} {hole}"
        );
        for y in [-38., -18., 0., 14., 22.] {
            for z in [34., 90.] {
                let (from, to) = (Vec3::new(-120., y, z), Vec3::new(0., y, z));
                // Between the bars of a window, where a pane is an entity of its own.
                let bar = rise > 0. && (y == -18.);
                assert!(bar || !blocked(&world, from, to), "{opening} {y} {z}");
            }
        }
        for (y, z) in [
            (-42., 70.),
            (26., 70.),
            (0., 30.),
            (0., 114.),
            (-39.5, 111.),
        ] {
            let (from, to) = (Vec3::new(-120., y, z), Vec3::new(0., y, z));
            let open = rise == 0. && z == 111.;
            assert_eq!(blocked(&world, from, to), !open, "{opening} {y} {z}");
        }
    }
}

/// A hole may reach over a corner into a facet at 45 degrees, but not past the end of the wall.
#[test]
fn an_opening_has_to_be_in_the_wall_that_looks_its_way() {
    let world = round(r#""opening": "hole", "width": 80"#, "").unwrap();
    let across = |y: f32, z| blocked(&world, Vec3::new(-120., y, z), Vec3::new(0., y, z));
    assert!(!across(-54., 70.) && across(-58., 70.) && across(-54., 20.));
    let past = corridor(r#""profile_of": "a","#)
        .replace("[48, -60, 0]", "[80, -60, 0]")
        .replace("\"width\": 96", "\"width\": 160")
        .replace("\"x\": 16", "\"x\": 0");
    let e = round(r#""opening": "hole""#, &format!(", {past}")).map(drop);
    let e = e.unwrap_err();
    assert!(
        e.contains("it reaches past the wall of a on that side, -64 to 64"),
        "{e}"
    );
}

/// A corridor of another building, turned, that opens into the round room from behind it.
fn corridor(profile: &str) -> String {
    format!(
        r#"{{ "building_id": "corridor", "kit": "r", "pose": [0, 0, 90],
        "facades": [{{ "facade_id": "p", "corner": [48, -60, 0], "facing": 90, "width": 96, "height": 128,
            "thickness": 40, {profile}
            "openings": [{{ "opening": "hole", "x": 16, "to": "b" }}] }}],
        "storeys": [{{ "z": [0, 128], "rooms": [{{ "room_id": "b", "min": [-40, -200], "max": [40, -100] }}] }}] }}"#
    )
}

/// The facade between them is the round room's wall, seen from inside it, so the way is open
/// and lined from wall to wall.
#[test]
fn a_facade_takes_its_shape_from_the_room_it_opens_into() {
    for named in ["a", "round/a"] {
        let text = format!(", {}", corridor(&format!(r#""profile_of": "{named}","#)));
        let world = round(r#""opening": "hole""#, &text).unwrap();
        // Along x at y 0, out of the round room and into the corridor behind it.
        for y in [-30., 0., 30.] {
            let (a, b) = (Vec3::new(0., y, 40.), Vec3::new(160., y, 40.));
            assert!(!blocked(&world, a, b), "{y}");
            assert!(blocked(&world, a.with_z(100.), b.with_z(100.)), "{y}");
        }
        // Its sides start on the round room's wall, 64 at y 0 and 24/64 less for each unit off.
        let sides = world.surfaces.iter().filter(|s| s.material == "stone/side");
        let mut met = 0;
        for v in sides
            .flat_map(|s| &s.vertices)
            .filter(|v| v.position.x > 0.)
        {
            let p = v.position;
            let round = (p.x - (64. - p.y.abs() * 24. / 64.)).abs() < 0.01;
            assert!(round || (p.x - 100.).abs() < 0.01, "{p}");
            met += usize::from(round && p.y.abs() < 0.01);
        }
        assert!(met >= 2, "they bend where the room does");
    }
}

/// How deep it goes counts from the wall at the opening, not where the room turns away beside it.
#[test]
fn a_wide_facade_on_a_round_room_opens_where_its_openings_are() {
    let wide = corridor(r#""profile_of": "a","#)
        .replace("[48, -60, 0]", "[80, -60, 0]")
        .replace("\"width\": 96", "\"width\": 160")
        .replace("\"x\": 16", "\"x\": 48");
    let world = round(r#""opening": "hole""#, &format!(", {wide}")).unwrap();
    assert!(!blocked(
        &world,
        Vec3::new(0., 0., 40.),
        Vec3::new(160., 0., 40.)
    ));
}

#[test]
fn a_shape_from_a_room_that_is_not_built_yet_is_refused() {
    let first = |profile: &str| {
        let text = format!(
            r#"{{ "game": "hl2", "map": "m", "buildings": [{}, {{ "building_id": "round", "kit": "r",
            "storeys": [{{ "z": [0, 128], "rooms": [{{ "room_id": "a", {ROUND} }}] }}] }}] }}"#,
            corridor(profile)
        );
        MapExtensions::parse(DESCRIPTORS, &[&text])
            .map(drop)
            .unwrap_err()
    };
    let late = first(r#""profile_of": "a","#);
    assert!(late.contains("listed before corridor"), "{late}");
    assert!(first(r#""profile_of": "c","#).contains("unknown room c"));
    let both = first(r#""profile_of": "a", "profile": [[0,0],[9,1]],"#);
    assert!(both.contains("a profile and a profile_of"), "{both}");
}

/// An opening in one slanted side is not shut by the slab of the straight one beside it, and
/// the straight side keeps its name when it is built with the slanted ones.
#[test]
fn the_sides_of_an_outline_keep_out_of_each_others_way() {
    let text = r#"{ "game": "hl2", "map": "m", "buildings": [{ "building_id": "round", "kit": "r", "pose": [0, 0, 0],
        "facades": [{ "facade_id": "f", "corner": [-100, 64, 0], "facing": 180, "width": 128, "height": 128,
            "openings": [{ "x": 24, "y": 32, "to": "a", "opening": "hole", "width": 20 }] }],
        "storeys": [{ "z": [0, 128], "rooms": [{ "room_id": "a", ROUND }] }] }] }"#;
    let world = built(&text.replace("ROUND", ROUND), true).unwrap();
    let across = |y: f32, z| blocked(&world, Vec3::new(-120., y, z), Vec3::new(0., y, z));
    assert!(!across(22., 70.) && !across(38., 70.));
    assert!(across(18., 70.) && across(42., 70.) && across(30., 20.));
    let world = round(r#""opening": "hole""#, "").unwrap();
    assert!(
        world
            .provenance
            .iter()
            .any(|p| p.path == "round/0/a/wall_min_x")
    );
}

/// A slab behind each slanted side goes as far as the street wall leaves it: all of its way
/// along, and never out of it, wherever the opening is.
#[test]
fn slanted_slabs_fill_the_wall_and_stay_in_it() {
    let octagon = r#""outline": [[-24,-64], [24,-64], [64,-24], [64,24], [24,64], [-24,64], [-64,24], [-64,-24]],
        "min": [-64,-64], "max": [64,64]"#;
    // The street is 10 along x in front of the wall, everywhere: 7.07 of the slanted sides.
    let front = |y: f32| -74. + (y.abs() - 24.).max(0.);
    for (x, width) in [(44, 40), (32, 64)] {
        let text = format!(
            r#"{{ "game": "hl2", "map": "m", "buildings": [{{ "building_id": "b", "kit": "r",
            "facades": [{{ "facade_id": "f", "corner": [-74, 64, 0], "facing": 180, "width": 128, "height": 128,
                "thickness": 10, "profile": [[0,40], [40,0], [88,0], [128,40]],
                "openings": [{{ "x": {x}, "y": 32, "width": {width}, "to": "a", "opening": "hole" }}] }}],
            "storeys": [{{ "z": [0, 128], "rooms": [{{ "room_id": "a", {octagon} }}] }}] }}] }}"#
        );
        let world = built(&text, false).unwrap();
        // Off the seams of the slabs, which a line may pass along.
        for y in (-610i16..=610).step_by(10).flat_map(|y| [y - 1, y + 1]) {
            let y = f32::from(y) / 10.;
            let wall = front(y) + 10.;
            let eye = |x: f32| Vec3::new(x, y, 16.);
            assert!(
                blocked(&world, eye(wall - 1.), eye(wall - 0.5)),
                "{width} {y}"
            );
            assert!(
                !blocked(&world, eye(-200.), eye(front(y) - 0.05)),
                "{width} {y}"
            );
        }
    }
}

/// Two plain rooms, turned by `yaw`: the wall between them is `at` in the first, and the
/// corner of the facade between them `corner`. `first` goes to the first building.
fn between(yaw: Option<f32>, (first, room): (&str, &str), corner: f32) -> Result<World, String> {
    let pose = yaw.map_or(String::new(), |yaw| format!(r#""pose": [0, 0, {yaw}],"#));
    built(
        &format!(
            r#"{{ "game": "hl2", "map": "m", "buildings": [
            {{ "building_id": "one", "kit": "r", {pose} "facades": [{first}],
                "storeys": [{{ "z": [0, 128], "rooms": [{{ "room_id": "a", {room} }}] }}] }},
            {{ "building_id": "two", "kit": "r", {pose}
                "facades": [{{ "facade_id": "p", "corner": [{corner}, 64, 0], "facing": 180, "width": 128,
                    "height": 128, "thickness": 30, "profile_of": "a",
                    "openings": [{{ "opening": "hole", "x": 0, "width": 128, "to": "b" }}] }}],
                "storeys": [{{ "z": [0, 128], "rooms": [{{ "room_id": "b", "min": [100, -64], "max": [200, 64] }}] }}] }}] }}"#
        ),
        true,
    )
}

/// The front is where the named room's wall was built, not where the corner says or where the
/// room is listed, and an opening may take all of it in a turned building too.
#[test]
fn a_facade_finds_the_wall_of_a_plain_room() {
    let plain = ("", r#""min": [-64, -64], "max": [64, 64]"#);
    // Its own facade moves this room's wall to 64.
    let own = r#"{ "facade_id": "f", "corner": [80, -64, 0], "facing": 0, "width": 128, "height": 128,
        "openings": [{ "opening": "hole", "x": 0, "y": 40, "width": 10, "to": "a" }] }"#;
    let moved = (own, r#""min": [-64, -64], "max": [70, 64]"#);
    for yaw in [None, Some(0.), Some(45.), Some(90.)] {
        for (room, corner) in [(plain, 64.), (plain, 70.), (moved, 70.)] {
            let world = between(yaw, room, corner).unwrap();
            let turn = Vec2::from_angle(yaw.unwrap_or(0.).to_radians());
            let at = |x: f32, z: f32| turn.rotate(Vec2::new(x, 20.)).extend(z);
            assert!(
                !blocked(&world, at(0., 20.), at(150., 20.)),
                "{yaw:?} {corner}"
            );
            assert!(
                blocked(&world, at(0., 100.), at(150., 100.)),
                "{yaw:?} {corner}"
            );
        }
    }
}
