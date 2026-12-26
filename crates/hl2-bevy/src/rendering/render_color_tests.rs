use super::{RenderColorDraw, adopt_render_colors};
use crate::rendering::{ModelCache, SourceEntity, SourceMaterial};
use crate::{
    assets::MaterialData,
    gameplay::Gameplay,
    rendering::{make_material, material::fallback_images, present_render_fx},
};
use bevy::{
    math::Vec4,
    pbr::MeshMaterial3d,
    prelude::{AlphaMode, App, Assets, Entity, IntoScheduleConfigs, Mut, Name, Update, Visibility},
};
use modkit_core::{Entity as MapEntity, World};

/// Two brushes with one material and their draws.
fn app(keys: &[(&str, &str)]) -> (App, [Entity; 2]) {
    let brush = MapEntity {
        properties: keys
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect(),
    };
    let mut app = App::new();
    app.init_resource::<Assets<SourceMaterial>>();
    app.init_resource::<Assets<bevy::image::Image>>();
    app.insert_resource(Gameplay::synthetic(World {
        entities: vec![brush.clone(), brush],
        ..Default::default()
    }));
    app.insert_resource(ModelCache::default());
    app.add_systems(Update, (adopt_render_colors, present_render_fx).chain());
    let world = app.world_mut();
    let shared = world.resource_scope(|world, mut images: Mut<Assets<bevy::image::Image>>| {
        let filtering = hl2_ui::config::Filtering::Trilinear;
        let (white, cube, cookie, _) = fallback_images(&mut images, None, filtering);
        let material = make_material(
            &MaterialData::default(),
            white.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        );
        world.resource_mut::<Assets<SourceMaterial>>().add(material)
    });
    let draws = [0, 1].map(|id| {
        let parts = (SourceEntity(id), Name::new("wall"), Visibility::Inherited);
        world.spawn((parts, MeshMaterial3d(shared.clone()))).id()
    });
    (app, draws)
}

fn drawn(app: &App, draw: Entity) -> (Vec4, AlphaMode) {
    let handle = app.world().get::<MeshMaterial3d<SourceMaterial>>(draw);
    let materials = app.world().resource::<Assets<SourceMaterial>>();
    let material = materials.get(&handle.unwrap().0).unwrap();
    (material.tint, material.alpha)
}

fn input(app: &mut App, name: &str, value: &str) {
    let mut game = app.world_mut().resource_mut::<Gameplay>();
    let world = game.world.clone();
    game.scene.deliver_now(&world, 0, name, value);
    app.update();
}

#[test]
fn only_the_entity_that_took_the_input_changes() {
    let (mut app, [first, second]) = app(&[("classname", "func_brush"), ("rendermode", "2")]);
    app.update();
    assert!(app.world().get::<RenderColorDraw>(first).is_none());
    input(&mut app, "Color", "255 0 51");
    input(&mut app, "Alpha", "102");
    let (tint, alpha) = drawn(&app, first);
    assert!(
        tint.abs_diff_eq(Vec4::new(1., 0., 0.2, 0.4), 1e-3),
        "{tint}"
    );
    assert_eq!(alpha, AlphaMode::Blend);
    assert_eq!(drawn(&app, second), (Vec4::ONE, AlphaMode::Opaque));
    input(&mut app, "Alpha", "255");
    assert_eq!(drawn(&app, first).1, AlphaMode::Opaque, "solid again");
    input(&mut app, "Alpha", "0");
    let shown = |draw| *app.world().get::<Visibility>(draw).unwrap();
    assert_eq!(shown(first), Visibility::Hidden);
    assert_eq!(shown(second), Visibility::Inherited);
}
