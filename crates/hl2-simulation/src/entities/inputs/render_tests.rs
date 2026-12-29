use crate::entities::Scene;
use glam::Vec3;
use modkit_core::{Entity, World};

const BRUSH: &[(&str, &str)] = &[
    ("classname", "func_brush"),
    ("rendermode", "2"),
    ("renderamt", "0"),
];

/// A scene of these entities, each with its keys.
fn scene(entities: &[&[(&str, &str)]]) -> (World, Scene) {
    let entity = |keys: &&[(&str, &str)]| Entity {
        properties: keys
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect(),
    };
    let world = World {
        entities: entities.iter().map(entity).collect(),
        ..Default::default()
    };
    let scene = Scene::new(&world);
    (world, scene)
}

#[test]
fn named_shadow_inputs_reach_props_without_changing_their_visibility() {
    let (world, mut scene) = scene(&[
        &[("classname", "prop_physics"), ("targetname", "group")],
        &[
            ("classname", "prop_dynamic"),
            ("targetname", "group"),
            ("disableshadows", "1"),
        ],
        &[("classname", "func_physbox"), ("targetname", "group")],
        &[("classname", "prop_physics"), ("targetname", "other")],
    ]);
    let visible: Vec<_> = scene.states.iter().map(|state| state.visible).collect();
    for (input, enabled) in [("DisableShadow", false), ("EnableShadow", true)] {
        assert!(scene.send_named("group", input, "", 0.));
        scene.tick(&world, Vec3::ZERO, 0.015);
        for (id, was_visible) in visible.iter().enumerate() {
            let expected = (id < 3).then_some(enabled);
            assert_eq!(scene.render_fx.shadow(id), expected, "{input} on {id}");
            assert_eq!(scene.states[id].visible, *was_visible);
        }
        assert!(!scene.render_fx.has_colors());
    }
}

#[test]
fn a_brush_that_starts_invisible_appears_with_its_alpha() {
    let (world, mut scene) = scene(&[BRUSH]);
    assert!(!scene.states[0].visible && scene.render_fx.is_empty());
    scene.deliver_now(&world, 0, "Alpha", "15");
    assert!(scene.states[0].visible);
    assert_eq!(scene.render_fx.blend(0, 0., None), Some(15));
    scene.deliver_now(&world, 0, "Alpha", "300");
    assert_eq!(scene.render_fx.blend(0, 0., None), Some(255));
}

#[test]
fn an_entity_faded_to_nothing_stays_in_play() {
    let npc = [("classname", "npc_vortigaunt"), ("rendermode", "5")];
    let (world, mut scene) = scene(&[&npc]);
    scene.deliver_now(&world, 0, "Alpha", "0");
    assert!(scene.states[0].visible, "the draw hides it, not the state");
    assert!(scene.render_fx.faded_out(0));
}

#[test]
fn normal_render_mode_ignores_alpha_but_takes_color() {
    let prop = [("classname", "prop_physics"), ("rendercolor", "9 9 9")];
    let (world, mut scene) = scene(&[&prop]);
    scene.deliver_now(&world, 0, "Alpha", "0");
    assert_eq!(scene.render_fx.blend(0, 0., None), Some(255));
    assert!(!scene.render_fx.faded_out(0));
    assert_eq!(scene.render_fx.color(0).unwrap().rgb, [9; 3]);
    scene.deliver_now(&world, 0, "Color", "255 85 55 0");
    assert_eq!(scene.render_fx.color(0).unwrap().rgb, [255, 85, 55]);
    let beam = [("classname", "env_beam"), ("renderamt", "30")];
    let (world, mut scene) = self::scene(&[&beam]);
    scene.deliver_now(&world, 0, "Color", "1 2 3");
    assert_eq!(scene.render_fx.blend(0, 0., None), Some(30));
}

#[test]
fn enable_and_disable_follow_the_alpha_given_in_play() {
    let (world, mut scene) = scene(&[BRUSH]);
    scene.deliver_now(&world, 0, "Disable", "");
    scene.deliver_now(&world, 0, "Alpha", "200");
    assert!(!scene.states[0].visible, "still switched off");
    scene.deliver_now(&world, 0, "Enable", "");
    assert!(scene.states[0].visible);
}

/// The alpha of a mover says nothing about whether it is there to be touched.
#[test]
fn an_alpha_of_nothing_still_sets_off_triggers() {
    let (world, mut scene) = scene(&[BRUSH]);
    assert!(scene.stands(&world, 0));
    scene.deliver_now(&world, 0, "Alpha", "0");
    assert!(scene.stands(&world, 0));
    scene.deliver_now(&world, 0, "Disable", "");
    assert!(!scene.stands(&world, 0));
}

#[test]
fn a_counter_fades_a_brush_in_with_its_value() {
    let counter = [
        ("classname", "math_counter"),
        ("max", "255"),
        ("OnUser1", "unused,Kill,,0,-1"),
        ("OutValue", "debris,Alpha,,0,-1"),
    ];
    let mut debris = BRUSH.to_vec();
    debris.push(("targetname", "debris"));
    let (world, mut scene) = scene(&[&counter, &debris]);
    scene.send(0, "Add", "15");
    for _ in 0..3 {
        scene.tick(&world, Vec3::ZERO, 0.015);
    }
    assert_eq!(scene.render_fx.blend(1, 0., None), Some(15));
}

#[test]
fn shadow_control_color_is_not_a_render_color() {
    let (world, mut scene) = scene(&[&[("classname", "shadow_control")]]);
    scene.deliver_now(&world, 0, "Color", "1 2 3");
    assert!(scene.render_fx.is_empty());
}
