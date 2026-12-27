//! Light through doors: a state of the doors and lamps put together from its layers is what a
//! bake of that state alone gives.

use super::*;
use crate::circuits;
use crate::leaf::{self, Leaf};
use crate::{DESCRIPTORS, MapExtensions, NO_MODELS};
use modkit_core::world_extension::WorldExtension;
use serde_json::{Value, json};

/// Rooms of 256 in a row, each with these lamps on its ceiling, and a door from each to the next.
pub(super) fn rooms(lamps: &[Value], circuits: Value) -> Value {
    let last = lamps.len() - 1;
    let room = |(n, lamps): (usize, &Value)| {
        let x = n as f32 * 264.;
        let mut room = json!({ "room_id": format!("r{n}"), "min": [x, 0], "max": [x + 256., 256],
            "floor": { "fixtures": [{ "fixture": "table.plain" }] },
            "ceiling": { "fixtures": lamps } });
        if n < last {
            let door = json!({ "opening": "door.hinged", "x": 104, "to": format!("r{}", n + 1) });
            room["wall_max_x"] = json!({ "openings": [door] });
        }
        room
    };
    let rooms: Vec<Value> = lamps.iter().enumerate().map(room).collect();
    json!({ "game": "hl2", "map": "m", "circuits": circuits, "buildings": [{
        "building_id": "b", "kit": "room.basic", "storeys": [{ "z": [0, 128], "rooms": rooms }] }] })
}

pub(super) fn built(file: &Value) -> World {
    let mut world = World::default();
    let extensions = MapExtensions::parse(DESCRIPTORS, &[&file.to_string()]).unwrap();
    extensions.extend("hl2", "m", &mut world, &NO_MODELS);
    world
}

pub(super) fn doors(world: &World) -> Vec<String> {
    let doors = world.entities.iter().filter_map(circuits::door);
    doors.map(str::to_owned).collect()
}

/// The same rooms baked anew: with these doors gone and all others just things that stand there,
/// or with the layers of all doors.
pub(super) fn baked(world: &World, state: Option<&[&str]>) -> World {
    let mut world = world.clone();
    world.surfaces.iter_mut().for_each(|s| s.lightmap = None);
    (world.lightmaps, world.lightmap_styles) = Default::default();
    world.model_ambient.clear();
    world.entities.retain(|e| circuits::passage(e).is_none());
    let mut leaves = Vec::new();
    for e in &mut world.entities {
        if let Some(door) = circuits::door(e).map(str::to_owned) {
            let open = state.is_some_and(|open| open.contains(&&*door));
            let set = |e: &mut Entity, key: &str| e.properties.retain(|(k, _)| k != key);
            if state.is_some() {
                set(e, circuits::SHUTS);
            }
            if open {
                set(e, crate::bake::CASTS);
                continue;
            }
            if e.class() == crate::format::MODEL_DOOR {
                continue;
            }
            let model = e.get("model").unwrap()[1..].parse::<usize>().unwrap();
            leaves.push(Leaf {
                model: world
                    .brush_models
                    .iter()
                    .position(|m| m.id == model)
                    .unwrap(),
                origin: e.origin(),
            });
        }
    }
    let lent = leaf::lend(&mut world, &leaves);
    let mut before = Before::new(&world, true);
    before.count = (0, 0);
    light(&mut world, &models(), (&before, &Cache::default(), 0));
    world.surfaces.truncate(world.surfaces.len() - lent.len());
    world
}

/// How much each style counts with these doors open and these circuits dark.
pub(super) fn layer_share(world: &World, open: &[&str], dark: &[u16]) -> impl Fn(u16) -> f32 {
    let marked = world.entities.iter().filter_map(|e| {
        let (doors, of) = circuits::passage(e)?;
        let through = doors.iter().all(|d| open.contains(d));
        Some((circuits::style(e)?, through && !dark.contains(&of)))
    });
    let marked: std::collections::BTreeMap<u16, bool> = marked.collect();
    let dark = dark.to_vec();
    move |style| {
        let on = marked.get(&style).copied();
        f32::from(u8::from(on.unwrap_or(!dark.contains(&style))))
    }
}

/// The plain light of every texel of the rooms' faces, and of the sides of every prop, with these
/// doors open and circuits dark.
fn state(world: &World, open: &[&str], dark: &[u16]) -> Vec<Vec<Vec3>> {
    let share = layer_share(world, open, dark);
    let faces = world.surfaces.iter().map(|face| {
        let page = face.lightmap.unwrap();
        let size = super::super::page::size(&world.lightmaps[page]);
        let texels = face
            .vertices
            .iter()
            .map(|v| (v.light_uv * size - 0.5).round().as_usizevec2());
        let texels: Vec<_> = texels.collect();
        let (lo, hi) = (
            texels.iter().copied().reduce(|a, b| a.min(b)).unwrap(),
            texels.iter().copied().reduce(|a, b| a.max(b)).unwrap(),
        );
        let record = world
            .lightmap_styles
            .iter()
            .find(|r| r.page == page && r.x == lo.x && r.y == lo.y);
        let mut light = Vec::new();
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                light.push(match record {
                    Some(r) => {
                        let n = (y - r.y) * r.width + x - r.x;
                        r.styles
                            .iter()
                            .map(|(s, l)| Vec3::from(l[n]) * share(*s))
                            .sum()
                    }
                    None => {
                        let w = super::super::page::whole;
                        let i = (y * world.lightmaps[page].width as usize + x) * 4;
                        let rgba = &world.lightmaps[page].rgba[i..];
                        Vec3::new(w(rgba[0]), w(rgba[1]), w(rgba[2]))
                    }
                });
            }
        }
        light
    });
    // Full reference bakes may have a slab or an empty doorway in place
    // of the model. Compare the fixed props common to both worlds.
    let props = world.model_ambient.iter().filter_map(|(&id, light)| {
        (world.entities[id].class() != crate::format::MODEL_DOOR).then_some(light)
    });
    let props = props.map(|light| light.shown(&share).to_vec());
    faces.chain(props).collect()
}

/// The most and the mean that two states differ by, in light.
fn apart(a: &[Vec<Vec3>], b: &[Vec<Vec3>]) -> (f32, f32) {
    let all = a.iter().flatten().zip(b.iter().flatten());
    let all: Vec<f32> = all.map(|(a, b)| (*a - *b).abs().max_element()).collect();
    (
        all.iter().copied().fold(0., f32::max),
        all.iter().sum::<f32>() / all.len() as f32,
    )
}

#[test]
fn a_door_open_or_closed_is_as_a_bake_without_or_with_it() {
    let lamp = json!([{ "fixture": "lamp.ceiling.dome" }]);
    let plain = built(&rooms(&[lamp.clone(), json!([])], json!({})));
    let names = doors(&plain);
    let door = names[0].as_str();
    let world = baked(&plain, None);
    for open in [&[][..], &[door]] {
        let full = baked(&plain, Some(open));
        let (most, mean) = apart(&state(&world, open, &[]), &state(&full, &[], &[]));
        assert!(most < 0.03 && mean < 0.003, "{open:?}: {most} {mean}");
    }
    let (most, _) = apart(&state(&world, &[], &[]), &state(&world, &[door], &[]));
    assert!(most > 0.1, "{most}");
}

#[test]
fn a_model_door_shades_the_rotated_opening_like_a_closed_panel() {
    let lamp = json!([{ "fixture": "lamp.ceiling.dome" }]);
    let mut file = rooms(&[lamp, json!([])], json!({}));
    let building = &mut file["buildings"][0];
    building["pose"] = json!([512, -128, 37]);
    building["storeys"][0]["rooms"][0]["wall_max_x"]["openings"][0]["opening"] =
        json!("door.plain");
    let world = built(&file);
    assert_eq!(doors(&world), ["b_door_0_0"]);
    let door = "b_door_0_0";
    let id = world
        .entities
        .iter()
        .position(|e| circuits::door(e) == Some(door))
        .unwrap();
    let panel = &world.model_ambient[&id];
    let [east, west, north, south, ..] = panel.shown(layer_share(&world, &[], &[]));
    assert!(
        east.max_element() < 0.01 && north.max_element() < 0.01,
        "{east} {north}"
    );
    assert!(
        west.max_element() > 0.1 && south.max_element() > 0.1,
        "{west} {south}"
    );
    let shut = state(&world, &[], &[]);
    let open = state(&world, &[door], &[]);
    assert!(apart(&open, &shut).0 > 0.1);

    // Reference bakes have no door entity. Close the actual opening with a solid
    // slab independently of the door's origin, model bounds and lighting keys.
    let mut reference = world;
    reference.entities.retain(|e| circuits::door(e).is_none());
    let mut wall = Aabb {
        min: Vec3::new(259., 104., 0.),
        max: Vec3::new(261., 152., 108.),
    }
    .brush(1);
    crate::angled::Pose::new([512., -128., 37.]).solid(&mut wall);
    let compare = |reference: &World, expected: Vec<Vec<Vec3>>| {
        let full = baked(reference, Some(&[]));
        let (most, mean) = apart(&expected, &state(&full, &[], &[]));
        assert!(most < 0.03 && mean < 0.003, "{most} {mean}");
    };
    compare(&reference, open);
    reference.brushes.push(wall);
    compare(&reference, shut);
}

#[test]
fn glazed_doors_shut_light_out_all_but_through_their_windows() {
    let lamp = json!([{ "fixture": "lamp.ceiling.dome" }]);
    let mut file = rooms(&[lamp, json!([])], json!({}));
    let room = &mut file["buildings"][0]["storeys"][0]["rooms"][0];
    room["wall_max_x"]["openings"][0]["opening"] = json!("door.frosted");
    let world = built(&file);
    let leaves = world
        .entities
        .iter()
        .filter(|e| e.class() == crate::format::MODEL_DOOR);
    assert_eq!(leaves.count(), 2);
    let names = doors(&world);
    assert!(names.len() == 2 && names[0] == names[1], "{names:?}");
    assert!(
        world
            .entities
            .iter()
            .any(|e| circuits::passage(e).is_some())
    );
    let panel = Aabb {
        min: Vec3::new(-1., -1., -54.),
        max: Vec3::new(1., 29., 54.),
    };
    let window = [[5., -30.], [23., 40.]];
    let parts = crate::bake::scene::around_windows(panel, &[window]);
    let area = |b: &Aabb| (b.max.y - b.min.y) * (b.max.z - b.min.z);
    let left: f32 = parts.iter().map(area).sum();
    assert_eq!(left, 30. * 108. - 18. * 70.);
}

#[test]
fn a_brush_door_with_a_window_shuts_light_out_too() {
    let mut file = rooms(&[json!([]), json!([])], json!({}));
    let room = &mut file["buildings"][0]["storeys"][0]["rooms"][0];
    room["wall_max_x"]["openings"][0]["windows"] =
        json!([{ "x": 7, "y": 43, "width": 34, "height": 56, "glass": "glass.frosted" }]);
    assert_eq!(doors(&built(&file)).len(), 1);
}

#[test]
fn two_doors_and_two_circuits_in_any_state_are_as_a_bake_of_it() {
    let lamp = |circuit: &str| json!([{ "fixture": "lamp.ceiling.dome", "circuit": circuit }]);
    let steady = json!([{ "fixture": "lamp.ceiling.dome" }]);
    let mut file = rooms(&[lamp("a"), lamp("b"), steady], json!({ "a": {}, "b": {} }));
    compare_circuits(&built(&file));
    let room = &mut file["buildings"][0]["storeys"][0]["rooms"][0];
    room["wall_max_x"]["openings"][0]["opening"] = json!("door.plain");
    compare_circuits(&built(&file));
}

fn compare_circuits(plain: &World) {
    let names = doors(plain);
    let [a, b] = [names[0].as_str(), names[1].as_str()];
    let world = baked(plain, None);
    for open in [&[][..], &[a], &[b], &[a, b]] {
        let full = baked(plain, Some(open));
        for dark in [&[][..], &[64], &[65], &[64, 65]] {
            let (most, mean) = apart(&state(&world, open, dark), &state(&full, &[], dark));
            assert!(
                most < 0.03 && mean < 0.003,
                "{open:?} {dark:?}: {most} {mean}"
            );
        }
    }
}

#[test]
fn a_layer_counts_as_far_as_its_doors_are_open() {
    use crate::door_light::{DoorLight, Leaf};
    let steady = json!([{ "fixture": "lamp.ceiling.dome" }]);
    let world = built(&rooms(&[steady.clone(), json!([]), steady], json!({})));
    let leaves = world.entities.iter().enumerate();
    let leaves = leaves.filter(|(_, e)| circuits::door(e).is_some());
    let leaves: Vec<usize> = leaves.map(|(id, _)| id).collect();
    let [a, b] = [leaves[0], leaves[1]];
    let stand = |first: Leaf, second: Leaf| {
        move |id: usize| match id {
            id if id == a => first,
            id if id == b => second,
            _ => Leaf::Open(0.),
        }
    };
    let shut = Leaf::Open(0.);
    let mut light = DoorLight::of(&world, None, stand(shut, shut));
    let shares = |light: &mut DoorLight, stand: &dyn Fn(usize) -> Leaf| {
        let shares = light.shares(stand).unwrap().iter().map(|s| s.2);
        let mut shares: Vec<f32> = shares.collect();
        shares.sort_by(f32::total_cmp);
        shares
    };
    let all = |of: f32| {
        vec![
            of;
            shares(
                &mut DoorLight::of(&world, None, stand(shut, shut)),
                &stand(shut, shut)
            )
            .len()
        ]
    };
    assert_eq!(shares(&mut light, &stand(shut, shut)), all(0.));
    assert_eq!(
        shares(&mut light, &stand(Leaf::Gone, Leaf::Open(1.))),
        all(1.)
    );
    let half = shares(&mut light, &stand(Leaf::Open(0.5), Leaf::Open(0.5)));
    assert!(half[0] == 0.25 || half[0] == 0.5, "{half:?}");
    assert_eq!(*half.last().unwrap(), 0.5);
    // Broken before a change to the map, the first door stays open after it; taken out by the
    // change, the second one is no door left open.
    light.shares(stand(Leaf::Gone, shut));
    let mut later = DoorLight::of(&world, Some(&light), stand(Leaf::Gone, Leaf::Gone));
    let after = shares(&mut later, &stand(Leaf::Gone, Leaf::Gone));
    assert!(after.contains(&1.) && after.contains(&0.), "{after:?}");
    // Broken and then replaced by a door of another size, it is shut.
    let mut changed = world.clone();
    let new = changed.entities.len();
    changed.entities.push(world.entities[a].clone());
    let now = |id: usize| if id == a { Leaf::Gone } else { Leaf::Open(0.) };
    let mut later = DoorLight::of(&changed, Some(&light), now);
    assert_eq!(shares(&mut later, &now), all(0.));
    assert_eq!(new, changed.entities.len() - 1);
    // What marks a layer may be removed in play with its door: its light is still on the walls.
    let killed = |id: usize| match circuits::passage(&world.entities[id]) {
        Some(_) => Leaf::Gone,
        None => Leaf::Open(1.),
    };
    light.shares(killed);
    let mut later = DoorLight::of(&world, Some(&light), killed);
    assert_eq!(shares(&mut later, &killed), all(1.));
    // A map without such doors has nothing to do.
    let none = World::default();
    assert!(
        DoorLight::of(&none, None, stand(shut, shut))
            .shares(stand(shut, shut))
            .is_none()
    );
}

/// How the last wall of a hut on the ground stands there.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Missing,
    Solid,
    Door,
}

/// A hut with a lamp in it on the map's own ground, and then a box outside, before its last wall.
fn hut(side: Side) -> [World; 2] {
    let mut world = compiled(1.);
    let wall = |w: &mut World, min: [f32; 3], max: [f32; 3]| solid(w, min, max, "a/wall");
    // Off the ground, so that none of its texels lies in it.
    let (min, max) = ([-8., -40., 1.], [0., 40., 80.]);
    let build = |w: &mut World| {
        wall(w, [-88., -48., 0.], [-80., 48., 80.]);
        wall(w, [-80., -48., 0.], [0., -40., 80.]);
        wall(w, [-80., 40., 0.], [0., 48., 80.]);
        wall(w, [-88., -48., 80.], [0., 48., 88.]);
        w.entities.push(lamp([-40., 0., 60.]));
        match side {
            Side::Missing => {}
            Side::Solid => wall(w, min, max),
            Side::Door => {
                let own = Aabb {
                    min: min.into(),
                    max: max.into(),
                };
                w.brush_models.push(modkit_core::BrushModel {
                    id: 7,
                    brushes: vec![own.brush(1)],
                    mins: own.min,
                    maxs: own.max,
                    ..Default::default()
                });
                let keys = [
                    ("classname", "func_door_rotating"),
                    ("targetname", "door"),
                    ("model", "*7"),
                    (crate::bake::CASTS, "1"),
                    (circuits::SHUTS, "door"),
                ];
                w.entities.push(Entity {
                    properties: keys.map(|(k, v)| (k.to_owned(), v.to_owned())).into(),
                });
            }
        }
    };
    changed(&mut world, build, &[]);
    let first = world.clone();
    let put = |w: &mut World| wall(w, [40., -24., 0.], [56., 24., 40.]);
    assert!(changed(&mut world, put, &[]).1 > 0);
    [first, world]
}

#[test]
fn the_maps_own_ground_follows_a_door_and_every_later_change_beside_it() {
    let [door, missing, solid] = [Side::Door, Side::Missing, Side::Solid].map(hut);
    for (n, door) in door.iter().enumerate() {
        for (open, other) in [(&[][..], &solid[n]), (&["door"], &missing[n])] {
            let (most, mean) = apart(&state(door, open, &[]), &state(other, &[], &[]));
            // Steps too small to follow stay out of the ground's own light, up to 1.5 here.
            assert!(most < 0.05 && mean < 0.005, "{n} {open:?}: {most} {mean}");
        }
        let (most, _) = apart(&state(door, &[], &[]), &state(door, &["door"], &[]));
        assert!(most > 0.2, "{most}");
    }
    let passages = |world: &World| {
        world
            .entities
            .iter()
            .filter(|e| circuits::passage(e).is_some())
            .count()
    };
    assert_eq!(
        [passages(&door[0]), passages(&door[1])],
        [1, 1],
        "no second layer of it"
    );
}

/// A room has samples of its own for what moves in it, which an open door brightens as it does
/// the walls.
#[test]
fn a_rooms_samples_take_the_light_of_an_open_door() {
    let lamp = json!([{ "fixture": "lamp.ceiling.dome" }]);
    let world = built(&rooms(&[lamp, json!([])], json!({})));
    assert_eq!(world.ambient_volumes.len(), 2);
    let dark = &world.ambient_volumes[1];
    let middle = (dark.min + dark.max) / 2.;
    assert!(dark.holds(middle) && !dark.samples.is_empty());
    let [shut, open] = [false, true].map(|open| {
        let doors = doors(&world);
        let through: Vec<&str> = doors.iter().map(String::as_str).filter(|_| open).collect();
        let value = layer_share(&world, &through, &[]);
        let light = dark.at(middle, value).expect("samples");
        light.cube.iter().sum::<Vec3>().element_sum()
    });
    assert!(open > shut * 2. + 0.01, "shut {shut}, open {open}");
}

/// Without a region of their own, characters and props in rooms with no facade would be culled.
#[test]
fn rooms_with_no_opening_are_still_seen_into() {
    let world = built(&rooms(&[json!([]), json!([])], json!({})));
    let dark = &world.ambient_volumes[1];
    let middle = (dark.min + dark.max) / 2.;
    assert!(world.opened.iter().any(|region| region.contains(middle)));
}

/// Characters get points either side of a door and in its middle.
#[test]
fn a_door_has_walk_points_on_both_sides() {
    let world = built(&rooms(&[json!([]), json!([])], json!({})));
    let [lit, dark] = [0, 1].map(|room| &world.ambient_volumes[room]);
    for volume in [lit, dark] {
        assert!(world.nav.points.iter().any(|p| volume.holds(*p + Vec3::Z)));
    }
    // The volumes of the two rooms overlap in the doorway between them.
    let between = |p: &Vec3| lit.holds(*p + Vec3::Z) && dark.holds(*p + Vec3::Z);
    assert!(world.nav.points.iter().any(between));
}
