//! Light through doors after a later file or a brush edit changed the rooms: what the faces have
//! then is what a bake of the changed rooms gives.

use super::doors::{baked, built, doors, layer_share, rooms};
use super::*;
use crate::circuits;
use serde_json::json;
use std::collections::BTreeMap;

/// The light at some points of every triangle, with these doors open.
fn spots(world: &World, open: &[&str]) -> BTreeMap<[i32; 6], Vec3> {
    let share = layer_share(world, open, &[]);
    let mut spots = BTreeMap::new();
    for face in &world.surfaces {
        let Some(page) = face.lightmap else { continue };
        let size = super::super::page::size(&world.lightmaps[page]);
        for triangle in face.indices.as_chunks::<3>().0 {
            let at = triangle.map(|i| &face.vertices[i as usize]);
            for corner in 0..3 {
                let part = |n: usize| if n == corner { 0.6 } else { 0.2 };
                let p: Vec3 = (0..3).map(|n| at[n].position * part(n)).sum();
                let uv: Vec2 = (0..3).map(|n| at[n].light_uv * part(n)).sum();
                let texel = (uv * size - 0.5).round().as_usizevec2();
                let record = world.lightmap_styles.iter().find(|r| {
                    r.page == page
                        && (r.x..r.x + r.width).contains(&texel.x)
                        && (r.y..r.y + r.height).contains(&texel.y)
                });
                let light = match record {
                    Some(r) => {
                        let n = (texel.y - r.y) * r.width + texel.x - r.x;
                        let layers = r.styles.iter();
                        layers.map(|(s, l)| Vec3::from(l[n]) * share(*s)).sum()
                    }
                    None => sample(&world.lightmaps[page], (texel.as_vec2() + 0.5) / size),
                };
                let (p, n) = (p.round().as_ivec3(), at[0].normal.round().as_ivec3());
                spots.insert([p.x, p.y, p.z, n.x, n.y, n.z], light);
            }
        }
    }
    spots
}

type Change<'a> = &'a dyn Fn(&mut World);

/// The most that rooms `after` a change to their bake differ by from the rooms changed
/// `before` it, with these doors open.
fn apart(after: &World, before: &World, open: &[&str]) -> f32 {
    let after = spots(after, open);
    let whole = spots(&baked(before, Some(open)), &[]);
    let far = |(p, a): (_, &Vec3)| Some((*a - *whole.get(p)?).abs().max_element());
    let far: Vec<f32> = after.iter().filter_map(far).collect();
    assert!(far.len() > 50, "{}", far.len());
    far.into_iter().fold(0., f32::max)
}

#[test]
fn doors_of_buildings_with_one_name_have_light_of_their_own() {
    let lamp = json!([{ "fixture": "lamp.ceiling.dome" }]);
    let mut file = rooms(&[lamp, json!([])], json!({}));
    let mut other = file["buildings"][0].clone();
    for room in other["storeys"][0]["rooms"].as_array_mut().unwrap() {
        for corner in ["min", "max"] {
            room[corner][1] = json!(room[corner][1].as_f64().unwrap() + 600.);
        }
    }
    file["buildings"].as_array_mut().unwrap().push(other);
    let world = built(&file);
    assert_eq!(doors(&world), ["b_door_0_0", "b_door_0_0#2"]);
    let layers = world
        .entities
        .iter()
        .filter(|e| circuits::passage(e).is_some());
    assert_eq!(layers.count(), 2);
}

#[test]
fn rooms_changed_later_have_the_light_through_their_doors_of_a_bake_of_them() {
    let steady = json!([{ "fixture": "lamp.ceiling.dome" }]);
    let plain = built(&rooms(&[steady, json!([]), json!([])], json!({})));
    let names = doors(&plain);
    let [a, b] = [names[0].as_str(), names[1].as_str()];
    let wall = |w: &mut World, min, max| solid(w, min, max, "a/wall");
    let shade = |w: &mut World| wall(w, [200., 60., 0.], [208., 196., 128.]);
    let table = |w: &mut World| wall(w, [380., 20., 0.], [420., 60., 40.]);
    let last = |w: &mut World| wall(w, [700., 20., 0.], [740., 60., 40.]);
    let light = |w: &mut World| w.entities.push(lamp([128., 128., 60.]));
    let circuit = |w: &mut World| {
        let mut lamp = lamp([392., 200., 100.]);
        let style = circuits::next_style(&w.entities).to_string();
        lamp.properties.push(("style".to_owned(), style));
        w.entities.push(lamp);
    };
    let changes: [(&str, Change); 5] = [
        ("a wall before the door", &shade),
        ("a box beyond it", &table),
        ("a box beyond both", &last),
        ("a lamp before it", &light),
        ("a circuit's lamp beyond it", &circuit),
    ];
    let bake = baked(&plain, None);
    let mut pairs = bake.entities.iter().filter_map(circuits::passage);
    assert!(
        pairs.any(|(doors, _)| doors.len() == 2),
        "light through both"
    );
    for (name, change) in changes {
        let (mut after, mut before) = (bake.clone(), plain.clone());
        changed(&mut after, change, &[]);
        change(&mut before);
        // Changed light is not passed on between faces that were there, doors or not.
        let shut = apart(&after, &before, &[]);
        for open in [&[a][..], &[a, b]] {
            let most = apart(&after, &before, open);
            assert!(most < shut + 0.02, "{name} {open:?}: {most}, shut {shut}");
        }
    }
}
