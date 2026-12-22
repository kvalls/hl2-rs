use super::*;
use crate::material_slots::test_material;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::World;
use modkit_core::{BrushModel, Entity as MapEntity};

/// Two panes that share one material, each near a sample of its own.
fn app() -> (World, [Entity; 2], [Handle<Image>; 2]) {
    let pane = |x: &str| MapEntity {
        properties: vec![
            ("classname".into(), "func_brush".into()),
            ("model".into(), "*1".into()),
            ("origin".into(), format!("{x} 0 0")),
        ],
    };
    let game = Gameplay::synthetic(modkit_core::World {
        entities: vec![pane("0"), pane("900")],
        brush_models: vec![BrushModel {
            id: 1,
            surfaces: Vec::new(),
            brushes: Vec::new(),
            mins: glam::Vec3::ZERO,
            maxs: glam::Vec3::ONE,
        }],
        ..Default::default()
    });
    let mut app = World::new();
    let mut images = Assets::<Image>::default();
    let cubes = [0, 1].map(|_| images.add(Image::default()));
    let at = [glam::Vec3::ZERO, glam::Vec3::X * 1000.];
    let samples = at.into_iter().zip(cubes.clone()).collect();
    app.insert_resource(ModelCubemaps(samples));
    let mut materials = Assets::<SourceMaterial>::default();
    let shared = materials.add(test_material());
    app.insert_resource(materials);
    app.insert_resource(ModelCache::default());
    app.insert_resource(game);
    let panes = [0, 1].map(|id| {
        let material = MeshMaterial3d(shared.clone());
        app.spawn((SourceEntity(id), Name::new("glass"), material))
            .id()
    });
    (app, panes, cubes)
}

fn retune(app: &mut World, name: &str, strength: f32, (sampled, toggled): (bool, bool)) {
    let definition = MaterialData {
        envmap_tint: [strength; 3],
        model_envmap: sampled,
        ..Default::default()
    };
    let mut cache = app.resource_mut::<ModelCache>();
    cache.definitions.insert(name.into(), definition);
    let mut game = app.resource_mut::<Gameplay>();
    game.exchange.retuned.insert(name.into(), toggled);
    app.run_system_once(retune_draws).unwrap();
    assert!(app.resource::<Gameplay>().exchange.retuned.is_empty());
}

fn shown(app: &World, draw: Entity) -> (Handle<SourceMaterial>, SourceMaterial) {
    let handle = &app.get::<MeshMaterial3d<SourceMaterial>>(draw).unwrap().0;
    let materials = app.resource::<Assets<SourceMaterial>>();
    (handle.clone(), materials.get(handle).unwrap().clone())
}

#[test]
fn brush_entities_start_retune_and_stop_reflecting_where_they_stand() {
    let (mut app, panes, cubes) = app();
    retune(&mut app, "glass", 0.5, (true, true));
    let drawn = panes.map(|pane| shown(&app, pane));
    assert_ne!(drawn[0].0, drawn[1].0, "each at its own sample");
    for ((_, material), cube) in drawn.iter().zip(&cubes) {
        assert_eq!(material.envmap, *cube);
        assert_eq!(
            material.envmap_tint,
            bevy::math::Vec4::new(0.5, 0.5, 0.5, 1.)
        );
    }
    retune(&mut app, "glass", 0.25, (true, false));
    for (pane, before) in panes.iter().zip(&drawn) {
        let (handle, material) = shown(&app, *pane);
        assert_eq!(handle, before.0, "a new strength needs no new material");
        assert_eq!((material.envmap_tint.x, material.envmap_tint.w), (0.25, 1.));
    }
    retune(&mut app, "glass", 1., (false, true));
    assert!(panes.iter().all(|p| shown(&app, *p).1.envmap_tint.w == 0.));
}

/// A prop, an item or a view model chooses its sample as it is lit; props that share a material
/// by their light tags part first, as each may stand near another sample.
#[test]
fn lit_draws_choose_a_sample_anew_and_stop_sharing() {
    let (mut app, _, _) = app();
    let mut materials = app.resource_mut::<Assets<SourceMaterial>>();
    let shared = materials.add(test_material());
    let draws = [Some(0), Some(1), None].map(|entity| {
        let lit = ModelLit::new(entity, String::new(), 1., false);
        let mut draw = app.spawn((Name::new("tin"), MeshMaterial3d(shared.clone()), lit));
        if let Some(id) = entity {
            draw.insert(MeshTag::new(id as u32 + 1));
        }
        draw.id()
    });
    let reflects = |app: &World| draws.map(|d| app.get::<ModelLit>(d).unwrap().reflects());
    assert_eq!(reflects(&app), [false; 3]);
    retune(&mut app, "tin", 0.5, (true, true));
    assert_eq!(reflects(&app), [true; 3]);
    let [a, b, view] = draws.map(|d| shown(&app, d).0);
    assert!(a != b && a != shared && b != shared);
    assert_eq!(view, shared, "a material of its own already");
    retune(&mut app, "tin", 0.5, (false, true));
    assert_eq!(reflects(&app), [false; 3]);
}

/// What shows another material, or nothing that changed, is left alone.
#[test]
fn other_draws_keep_their_material() {
    let (mut app, [pane, _], _) = app();
    let before = shown(&app, pane);
    retune(&mut app, "tin", 0.5, (true, true));
    let after = shown(&app, pane);
    assert_eq!(after.0, before.0);
    assert_eq!(after.1.envmap_tint, before.1.envmap_tint);
}
