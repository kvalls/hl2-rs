//! Draws of map faces painted live: made, kept and removed as their batch keys fill and empty.

use super::{DrawTriangles, refresh_world_draws};
use crate::{
    gameplay::Gameplay,
    rendering::{
        ModelCache, SourceMaterial, WorldMaterials,
        cubemaps::ModelCubemaps,
        lightstyles,
        material::UploadedTextures,
        mesh_build::BatchKey,
        world_cells::{Source, WorldDraw, WorldSources},
    },
};
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::{Assets, Handle, Image, Mesh, MeshMaterial3d, Name, World};
use glam::Vec3;
use modkit_core::{Surface, Vertex};

fn face(material: &str) -> Surface {
    let corner = |x: f32, y: f32| Vertex {
        position: Vec3::new(x, y, 0.),
        uv: Default::default(),
        color: [255; 4],
        light_uv: Default::default(),
        skin: None,
        normal: Vec3::Z,
    };
    Surface {
        background: false,
        material: material.into(),
        vertices: vec![corner(0., 0.), corner(8., 0.), corner(0., 8.)],
        indices: vec![0, 1, 2],
        lightmap: Some(0),
        flex_source: None,
    }
}

/// Moves the face drawn by surface `from` to a new surface of `material`, as a paint does.
fn paint(app: &mut World, from: usize, material: &str) {
    let mut game = app.resource_mut::<Gameplay>();
    let world = std::sync::Arc::get_mut(&mut game.world).unwrap();
    world.surfaces[from].indices.clear();
    world.surfaces.push(face(material));
    let last = world.surfaces.len() - 1;
    game.surface_edits.extend([from, last]);
    app.run_system_once(refresh_world_draws).unwrap();
}

/// (material, triangles) of every world draw.
fn drawn(app: &mut World) -> Vec<(String, usize)> {
    let mut draws = app.query::<(&Name, &DrawTriangles, &WorldDraw)>();
    let drawn = draws.iter(app).map(|(n, t, _)| (n.to_string(), t.0));
    drawn.collect()
}

/// One lightmapped face of "wall" that has no draw yet, and the texture of "brick".
fn wall() -> (World, Handle<Image>) {
    let game = Gameplay::synthetic(modkit_core::World {
        surfaces: vec![face("wall")],
        ..Default::default()
    });
    let mut app = World::new();
    let mut images = Assets::<Image>::default();
    app.insert_resource(lightstyles::upload(&game.world, &mut images));
    let base = images.add(Image::default());
    app.insert_resource(images);
    app.init_resource::<Assets<Mesh>>();
    app.init_resource::<Assets<SourceMaterial>>();
    let mut sources = WorldSources::default();
    let key: BatchKey = (super::super::Owner::World, "wall".into(), Some(0), None, 0);
    sources.record(&key, Source::Surface(0), None);
    app.insert_resource(sources);
    let mut uploaded = UploadedTextures::default();
    uploaded.bases.insert("brick".into(), base.clone());
    let sampling = (hl2_ui::config::Filtering::Trilinear, false);
    let textures = WorldMaterials::new(uploaded, &Handle::default(), sampling);
    app.insert_resource(textures);
    let mut cache = ModelCache::default();
    cache.definitions.insert("wall".into(), Default::default());
    app.insert_resource(cache);
    app.insert_resource(game);
    (app, base)
}

#[test]
fn a_painted_face_draws_once_its_material_is_in_and_moves_between_draws() {
    let (mut app, base) = wall();
    paint(&mut app, 0, "brick");
    assert!(drawn(&mut app).is_empty());
    let waiting = app.resource::<Gameplay>().surface_edits.clone();
    assert_eq!(waiting, [0, 1], "\"brick\" is not loaded yet");
    let mut cache = app.resource_mut::<ModelCache>();
    cache.definitions.insert("brick".into(), Default::default());
    app.run_system_once(refresh_world_draws).unwrap();
    assert!(app.resource::<Gameplay>().surface_edits.is_empty());
    assert_eq!(drawn(&mut app), [("brick".to_owned(), 1)]);
    let handle = app.query::<&MeshMaterial3d<SourceMaterial>>();
    let handle = { handle }.single(&app).unwrap().0.clone();
    let materials = app.resource::<Assets<SourceMaterial>>();
    assert_eq!(materials.get(&handle).unwrap().base, base);

    // Back to the first material: its key draws again and the emptied draw goes.
    paint(&mut app, 1, "wall");
    assert_eq!(drawn(&mut app), [("wall".to_owned(), 1)]);
    // A second face joins the draw of its key.
    let mut game = app.resource_mut::<Gameplay>();
    let world = std::sync::Arc::get_mut(&mut game.world).unwrap();
    world.surfaces.push(face("wall"));
    game.surface_edits.push(3);
    app.run_system_once(refresh_world_draws).unwrap();
    assert_eq!(drawn(&mut app), [("wall".to_owned(), 2)]);
}

/// A material that begins to reflect moves its faces to a draw with the sample near them, still
/// under their baked light, and back when it stops.
#[test]
fn faces_change_draws_as_their_material_starts_and_stops_reflecting() {
    let (mut app, cube) = wall();
    app.insert_resource(ModelCubemaps(vec![(Vec3::ZERO, cube.clone())]));
    let mut show = |reflects: bool| {
        let mut cache = app.resource_mut::<ModelCache>();
        cache.definitions.get_mut("wall").unwrap().model_envmap = reflects;
        let mut game = app.resource_mut::<Gameplay>();
        let world = std::sync::Arc::get_mut(&mut game.world).unwrap();
        world.surface_cubemap_probes.insert(0, Vec3::ZERO);
        game.surface_edits.push(0);
        app.run_system_once(refresh_world_draws).unwrap();
        assert_eq!(drawn(&mut app), [("wall".to_owned(), 1)]);
        let handle = app.query::<&MeshMaterial3d<SourceMaterial>>();
        let handle = { handle }.single(&app).unwrap().0.clone();
        let materials = app.resource::<Assets<SourceMaterial>>();
        materials.get(&handle).unwrap().clone()
    };
    let plain = show(false);
    let shiny = show(true);
    assert_eq!((plain.envmap_tint.w, shiny.envmap_tint.w), (0., 1.));
    assert_eq!(shiny.envmap, cube);
    assert_eq!(shiny.lightmap, plain.lightmap);
    assert_eq!(show(false).envmap_tint.w, 0.);
}
