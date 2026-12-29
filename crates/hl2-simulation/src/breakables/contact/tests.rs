use super::super::tests::{hit, seen, send};
use super::*;
use crate::gameplay::Inventory;
use crate::player_damage::DMG_CLUB;
use modkit_core::{Brush, BrushModel, PhysicsSolid, Plane};

const TICK: f32 = 0.015;

fn block(mins: Vec3, maxs: Vec3) -> Brush {
    let sides = [(Vec3::X, 0), (Vec3::Y, 1), (Vec3::Z, 2)];
    let plane = |normal, distance| Plane { normal, distance };
    let planes = sides
        .into_iter()
        .flat_map(|(axis, i)| [plane(axis, maxs[i]), plane(-axis, -mins[i])]);
    Brush {
        contents: 1,
        planes: planes.collect(),
    }
}

/// The brush `crate` (entity 0), 64 units wide and 8 thick with its top at height 0, and with
/// `ball` a 16-unit physbox of that mass over it as the last entity.
fn floor(class: &str, pairs: &[(&str, &str)], ball: Option<f32>) -> (World, Scene, Physics) {
    let mut own = vec![("model", "*1"), ("origin", "0 0 0")];
    own.extend(pairs);
    let (mut world, ..) = super::super::tests::scene(class, &own);
    let half = Vec3::splat(8.);
    let shapes = [
        (Vec3::new(-32., -32., -8.), Vec3::new(32., 32., 0.)),
        (-half, half),
    ];
    for (id, (mins, maxs)) in (1..).zip(shapes) {
        world.brush_models.push(BrushModel {
            id,
            surfaces: Vec::new(),
            brushes: vec![block(mins, maxs)],
            mins,
            maxs,
        });
    }
    let solid = |mass| PhysicsSolid {
        mass,
        surfaceprop: "metal".into(),
        ..Default::default()
    };
    world.brush_model_physics.insert(1, solid(40.));
    if let Some(mass) = ball {
        world.brush_model_physics.insert(2, solid(mass));
        let own = [
            ("classname", "func_physbox"),
            ("model", "*2"),
            ("origin", "0 0 12"),
            ("material", "2"),
        ];
        world.entities.push(Entity {
            properties: own.map(|(k, v)| (k.into(), v.into())).to_vec(),
        });
    }
    let (scene, physics) = (Scene::new(&world), Physics::new(&world));
    (world, scene, physics)
}

fn player(feet: Vec3, velocity: Vec3) -> Player {
    let mut player = Player::new(feet + Vec3::Z * 64.);
    player.feet = feet;
    player.velocity = velocity;
    player.grounded = true;
    player
}

fn ticks(count: usize, (world, scene, physics): &mut (World, Scene, Physics), player: &Player) {
    for _ in 0..count {
        scene.tick(world, Vec3::splat(9999.), TICK);
        scene.touch_breakables(world, physics, player);
        Inventory::default().apply_projectile_damage(Vec::new(), world, scene, physics);
    }
}

/// Throws the ball down at the brush and runs the hit's damage; its speed down after it.
fn drop_ball(
    (world, scene, physics): &mut (World, Scene, Physics),
    speed: f32,
    held: &dyn Fn(usize) -> bool,
) -> f32 {
    let body = physics.entity_body(world.entities.len() - 1).unwrap();
    physics.blend_velocity(body, Vec3::NEG_Z * speed, 1.);
    for _ in 0..4 {
        physics.tick(TICK);
        queue_brush_damage(physics, world, scene, held);
        let damage = std::mem::take(&mut scene.entity_damage);
        Inventory::default().apply_projectile_damage(damage, world, scene, physics);
        if scene.states[0].killed {
            break;
        }
    }
    scene.tick(world, Vec3::splat(9999.), TICK);
    -physics.bodies[body].linvel().z / crate::physics::SCALE
}

#[test]
fn a_running_player_breaks_what_is_marked_for_it() {
    let on_top = Vec3::ZERO;
    for (flags, health, speed, broken) in [
        ("2", "2", 320., true),
        ("2", "4", 320., false),
        ("2", "2", 100., false),
        ("0", "2", 320., false),
        ("3", "2", 320., false),
    ] {
        let own = [("material", "1"), ("health", health), ("spawnflags", flags)];
        let mut it = floor("func_breakable", &own, None);
        ticks(60, &mut it, &player(on_top, Vec3::X * speed));
        assert_eq!(it.1.states[0].killed, broken, "{flags} {health} {speed}");
        assert_eq!(it.1.player_damage.len(), usize::from(broken));
        if broken {
            assert_eq!(it.1.player_damage[0].kind, DMG_SLASH);
            assert!((0.5..0.81).contains(&it.1.player_damage[0].amount));
        }
    }
    let own = [("material", "1"), ("health", "2"), ("spawnflags", "2")];
    let mut it = floor("func_breakable", &own, None);
    ticks(60, &mut it, &player(Vec3::X * 60., Vec3::X * 320.));
    assert!(!it.1.states[0].killed, "out of reach");
}

#[test]
fn a_standing_player_breaks_it_after_the_delay() {
    let own = [
        ("material", "1"),
        ("health", "50"),
        ("spawnflags", "4"),
        ("PressureDelay", "0.3"),
    ];
    let mut it = floor("func_breakable", &own, None);
    let mut above = player(Vec3::Z * 20., Vec3::ZERO);
    above.grounded = false;
    ticks(30, &mut it, &above);
    assert!(!it.1.states[0].killed, "not on it yet");
    let stands = player(Vec3::ZERO, Vec3::ZERO);
    ticks(10, &mut it, &stands);
    assert!(!it.1.states[0].killed, "before the delay");
    // It goes on once started, whoever steps off.
    ticks(15, &mut it, &above);
    assert!(it.1.states[0].killed);
    assert_eq!(seen(&it.1)[0], 1.);
}

#[test]
fn physics_hits_hurt_a_brush() {
    let nobody = |_: usize| false;
    let light = [("material", "1"), ("health", "5")];
    let mut it = floor("func_breakable", &light, Some(50.));
    let speed = drop_ball(&mut it, 800., &nobody);
    assert!(it.1.states[0].killed);
    assert!(speed > 300., "it goes on through: {speed}");

    for (pairs, broken) in [
        (&[("health", "5"), ("spawnflags", "1024")][..], false),
        (&[("health", "5"), ("spawnflags", "1")], false),
        (&[("health", "50000")], false),
        (&[("health", "50000"), ("spawnflags", "512")], true),
        (&[], false),
    ] {
        let mut own = vec![("material", "1")];
        own.extend(pairs);
        let mut it = floor("func_breakable", &own, Some(50.));
        drop_ball(&mut it, 800., &nobody);
        assert_eq!(it.1.states[0].killed, broken, "{pairs:?}");
    }
}

#[test]
fn surviving_fixed_glass_keeps_its_new_mass_for_later_impacts() {
    for (material, held, mass) in [("0", false, 2.), ("0", true, 40.), ("1", false, 40.)] {
        let own = [("material", material), ("health", "50000")];
        let mut it = floor("func_breakable", &own, Some(50.));
        assert_eq!(it.1.brush_mass(&it.0, 0), Some(40.));
        drop_ball(&mut it, 800., &|_| held);
        assert!(!it.1.states[0].killed);
        assert_eq!(it.1.breakable_health(&it.0, 0) < 50000., !held);
        assert_eq!(it.1.brush_mass(&it.0, 0), Some(mass));
        send(&it.0, &mut it.1, &mut it.2, "SetMass", "100");
        assert_eq!(it.1.brush_mass(&it.0, 0), Some(100.));
    }
}

#[test]
fn disabled_glass_with_a_body_does_not_store_a_second_mass() {
    let own = [
        ("spawnflags", "32768"),
        ("material", "0"),
        ("health", "50000"),
    ];
    let mut it = floor("func_physbox", &own, Some(50.));
    assert!(it.2.object_body(0).is_some());
    drop_ball(&mut it, 800., &|_| false);
    assert!(it.1.breakable_health(&it.0, 0) < 50000.);
    assert!(!it.1.breakables.masses.contains_key(&0));
}

#[test]
fn a_held_object_breaks_only_what_the_first_hit_breaks() {
    let held = |id: usize| id == 4;
    for (flags, broken) in [("0", false), ("512", true)] {
        let own = [("material", "1"), ("health", "5"), ("spawnflags", flags)];
        let mut it = floor("func_breakable", &own, Some(50.));
        drop_ball(&mut it, 800., &held);
        assert_eq!(it.1.states[0].killed, broken, "{flags}");
    }
}

#[test]
fn physdamagescale_scales_the_hit() {
    let own = [("material", "1"), ("health", "100000")];
    let share = |scale: Option<&str>| {
        let mut it = floor("func_breakable", &own, Some(50.));
        if let Some(scale) = scale {
            send(&it.0, &mut it.1, &mut it.2, "physdamagescale", scale);
        }
        let body = it.2.entity_body(4).unwrap();
        it.2.blend_velocity(body, Vec3::NEG_Z * 800., 1.);
        let mut amount = 0.;
        for _ in 0..4 {
            it.2.tick(TICK);
            queue_brush_damage(&it.2, &it.0, &mut it.1, &|_| false);
            amount += it.1.entity_damage.drain(..).map(|d| d.amount).sum::<f32>();
        }
        amount
    };
    let (plain, more, none) = (share(None), share(Some("3")), share(Some("0")));
    assert!(plain > 0. && more > plain, "{plain} {more}");
    assert_eq!(none, 0.);
}

#[test]
fn set_mass_changes_the_body_or_what_a_hit_on_the_brush_weighs() {
    let mut it = floor("func_physbox", &[("material", "2")], None);
    assert!((it.2.authored_mass(0).unwrap() - 40.).abs() < 0.01);
    let body = it.2.entity_body(0).unwrap();
    let inertia = |p: &Physics| {
        p.bodies[body]
            .mass_properties()
            .local_mprops
            .principal_inertia()
    };
    let before = inertia(&it.2);
    send(&it.0, &mut it.1, &mut it.2, "SetMass", "100");
    assert!((it.2.authored_mass(0).unwrap() - 100.).abs() < 0.01);
    assert!((inertia(&it.2) / before - Vec3::splat(2.5)).length() < 0.01);
    send(&it.0, &mut it.1, &mut it.2, "SetMass", "0");
    assert!((it.2.authored_mass(0).unwrap() - 100.).abs() < 0.01);

    let mut it = floor("func_breakable", &[("material", "2")], None);
    assert_eq!(it.1.brush_mass(&it.0, 0), Some(40.));
    send(&it.0, &mut it.1, &mut it.2, "SetMass", "100");
    assert_eq!(it.1.brush_mass(&it.0, 0), Some(100.));
}

#[test]
fn a_broken_brush_is_touched_no_more() {
    let own = [("material", "1"), ("health", "1"), ("spawnflags", "6")];
    let mut it = floor("func_breakable", &own, None);
    hit(&it.0, &mut it.1, &mut it.2, (50., DMG_CLUB));
    ticks(60, &mut it, &player(Vec3::ZERO, Vec3::X * 320.));
    assert_eq!(seen(&it.1)[0], 1.);
    assert!(it.1.player_damage.is_empty());
}
