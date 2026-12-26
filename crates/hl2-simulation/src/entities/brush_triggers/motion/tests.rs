use super::*;
use modkit_core::{Brush, BrushModel, Plane};

const TICK: f32 = 0.015;

fn entity(keys: &[(&str, &str)]) -> Entity {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    Entity {
        properties: keys.iter().map(own).collect(),
    }
}
fn motion(keys: &[(&str, &str)]) -> Motion {
    Motion::of(&entity(keys))
}

#[test]
fn a_field_takes_gravity_away_and_slows_down_to_its_limit() {
    // The floating debris of the Citadel.
    let field = motion(&[
        ("SetGravityScale", "0.0"),
        ("SetVelocityLimit", "100"),
        ("SetVelocityScale", "1.0"),
        ("SetAngVelocityLimit", "250"),
    ]);
    let (added, turned) = field.change(Vec3::ZERO, Vec3::ZERO, false, TICK);
    assert!((added.z - 9.).abs() < 1e-4 && turned == Vec3::ZERO);
    let held = field.change(Vec3::ZERO, Vec3::ZERO, true, TICK);
    assert_eq!(held.0, Vec3::ZERO);
    let fast = Vec3::X * 400.;
    let (added, turned) = field.change(fast, Vec3::Y * 500., false, TICK);
    assert!(((fast + added).length() - 100.).abs() < 1e-3);
    assert_eq!(turned, Vec3::Y * -250.);
}

#[test]
fn a_force_lifts_along_its_angles_and_a_step_limits_the_braking() {
    let lift = motion(&[
        ("SetLinearForce", "1800"),
        ("SetLinearForceAngles", "-90 0 0"),
    ]);
    let (added, _) = lift.change(Vec3::ZERO, Vec3::ZERO, false, TICK);
    assert!(added.abs_diff_eq(Vec3::Z * 27., 1e-3), "{added}");
    let brake = motion(&[("SetVelocityLimit", "100"), ("SetVelocityLimitDelta", "32")]);
    let (added, _) = brake.change(Vec3::X * 400., Vec3::ZERO, false, TICK);
    assert!(added.abs_diff_eq(Vec3::X * -32., 1e-3), "{added}");
    // The scales are lost within a second, not in a step.
    let thick = motion(&[("SetVelocityScale", "0"), ("SetAngVelocityScale", "0")]);
    let (added, turned) = thick.change(Vec3::X * 400., Vec3::Y * 100., false, TICK);
    assert!(added.abs_diff_eq(Vec3::X * -6., 1e-3), "{added}");
    assert!(turned.abs_diff_eq(Vec3::Y * -1.5, 1e-3), "{turned}");
    // A plain trigger changes nothing.
    let none = motion(&[]).change(Vec3::X * 400., Vec3::Y, false, TICK);
    assert_eq!(none, (Vec3::ZERO, Vec3::ZERO));
}

fn world(class: &str, keys: &[(&str, &str)], others: &[&str]) -> World {
    let half = Vec3::splat(64.);
    let planes = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z];
    let distance = 64.;
    let mut trigger = entity(&[("classname", class), ("model", "*1"), ("spawnflags", "11")]);
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    trigger.properties.extend(keys.iter().map(own));
    let mut entities = vec![trigger];
    entities.extend(others.iter().map(|class| {
        let name = ("targetname", *class);
        entity(&[("classname", class), name, ("origin", "10 0 0")])
    }));
    World {
        entities,
        brush_models: vec![BrushModel {
            id: 1,
            brushes: vec![Brush {
                planes: planes.map(|normal| Plane { normal, distance }).into(),
                contents: 1,
            }],
            mins: -half,
            maxs: half,
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn objects_inside_are_moved_every_tick_and_woken_once() {
    let world = world(
        "trigger_vphysics_motion",
        &[],
        &["prop_physics", "npc_citizen"],
    );
    let mut scene = Scene::new(&world);
    for wakes in [true, false, false] {
        scene.tick(&world, Vec3::ZERO, TICK);
        let orders = std::mem::take(&mut scene.trains.object_orders);
        let [(1, Order::Motion { wake, .. })] = orders[..] else {
            panic!("{orders:?}");
        };
        assert_eq!(wake, wakes);
    }
}

#[test]
fn a_trap_dissolves_what_it_touches_once_it_is_on() {
    let others = [
        "prop_physics",
        "npc_citizen",
        "weapon_physcannon",
        "func_physbox",
    ];
    let world = world("trigger_physics_trap", &[("StartDisabled", "1")], &others);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert!(!scene.states[1].killed && scene.entity_damage.is_empty());
    scene.send_delayed(0, "Enable", "", 0.);
    for _ in 0..3 {
        scene.tick(&world, Vec3::ZERO, TICK);
    }
    let gone: Vec<_> = (1..5).map(|id| scene.states[id].killed).collect();
    assert_eq!(gone, [true, false, false, false]);
    let [damage] = &scene.entity_damage[..] else {
        panic!("{:?}", scene.entity_damage);
    };
    assert!(damage.dissolve && damage.target == DamageTarget::Entity(2));
}

#[test]
fn a_trap_kills_the_player_unless_its_flags_leave_them_out() {
    for (flags, deaths) in [("11", 1), ("10", 0)] {
        let keys = [("StartDisabled", "1")];
        let mut world = world("trigger_physics_trap", &keys, &[]);
        let own = &mut world.entities[0].properties;
        own.retain(|(key, _)| key != "spawnflags");
        own.push(("spawnflags".into(), flags.into()));
        let mut scene = Scene::new(&world);
        scene.tick(&world, Vec3::ZERO, TICK);
        assert!(scene.player_damage.is_empty(), "it is off");
        scene.send_delayed(0, "Enable", "", 0.);
        for _ in 0..3 {
            scene.tick(&world, Vec3::ZERO, TICK);
        }
        assert_eq!(scene.player_damage.len(), deaths);
        // On easy, where other damage is halved, in a full suit.
        let mut damage = crate::player_damage::PlayerDamage::with_skill(1, None);
        let mut inventory = crate::gameplay::Inventory::default();
        (inventory.health, inventory.armor) = (100., 200.);
        for info in scene.player_damage.drain(..) {
            damage.take(&mut inventory, info);
        }
        assert_eq!(inventory.health <= 0., deaths == 1);
    }
}

/// Outside first: walking in is what sets it off.
#[test]
fn a_trap_kills_a_player_who_walks_in() {
    let world = world("trigger_physics_trap", &[], &[]);
    let mut scene = Scene::new(&world);
    scene.tick(&world, Vec3::X * 300., TICK);
    assert!(scene.player_damage.is_empty());
    scene.tick(&world, Vec3::ZERO, TICK);
    assert_eq!(scene.player_damage.len(), 1);
}
