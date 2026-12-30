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
    physics.set_body_velocity(body, Vec3::NEG_Z * speed, Vec3::ZERO);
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
fn resting_contact_does_not_repeat_the_blow() {
    let own = [("material", "0"), ("health", "50000")];
    let (world, mut scene, mut physics) = floor("func_breakable", &own, Some(15.));
    let body = physics.entity_body(4).unwrap();
    physics.set_body_velocity(body, Vec3::NEG_Z * 260., Vec3::ZERO);
    let mut blows = Vec::new();
    for tick in 0..100 {
        physics.tick(TICK);
        blows.extend((!physics.resolved_collisions.is_empty()).then_some(tick));
        queue_brush_damage(&physics, &world, &mut scene, &|_| true);
        assert!(scene.entity_damage.is_empty());
    }
    assert!(blows.last().is_some_and(|last| *last < 50), "{blows:?}");
    assert_eq!(scene.brush_mass(&world, 0), Some(40.));
}

#[test]
fn a_broken_brush_restores_the_incoming_spin_as_well_as_speed() {
    let (world, mut scene, mut physics) = floor(
        "func_breakable",
        &[("material", "0"), ("health", "1")],
        Some(50.),
    );
    let body = physics.entity_body(4).unwrap();
    physics.set_body_velocity(body, Vec3::NEG_Z * 800., Vec3::X * 70.);
    for _ in 0..4 {
        physics.tick(TICK);
        queue_brush_damage(&physics, &world, &mut scene, &|_| false);
        if scene.entity_damage.is_empty() {
            continue;
        }
        let hit = physics
            .resolved_collisions
            .iter()
            .find(|e| e.entities.contains(&Some(4)))
            .unwrap();
        let side = usize::from(hit.entities[1] == Some(4));
        let expected = hit.spins[side];
        assert!(expected.length() > 0.1);
        let damage = std::mem::take(&mut scene.entity_damage);
        Inventory::default().apply_projectile_damage(damage, &world, &mut scene, &mut physics);
        assert!(scene.states[0].killed);
        assert!(physics.bodies[body].angvel().distance(expected) < 0.001);
        return;
    }
    panic!("no impact");
}

#[test]
fn what_breaks_a_brush_at_a_later_hit_flies_on_as_before_the_first() {
    let own = [("material", "0"), ("health", "1")];
    let (world, mut scene, mut physics) = floor("func_breakable", &own, Some(50.));
    let body = physics.entity_body(4).unwrap();
    physics.set_body_velocity(body, Vec3::NEG_Z * 800., Vec3::ZERO);
    while physics.resolved_collisions.is_empty() {
        physics.tick(TICK);
    }
    let first = physics.resolved_collisions[0].clone();
    let side = usize::from(first.entities[1] == Some(4));
    let mut second = first.clone();
    second.pre_velocities[side] *= 0.5;
    physics.resolved_collisions = vec![first.clone(), second];
    queue_brush_damage(&physics, &world, &mut scene, &|_| false);
    let mut damage = std::mem::take(&mut scene.entity_damage);
    assert_eq!(damage.len(), 2);
    damage.remove(0);
    Inventory::default().apply_projectile_damage(damage, &world, &mut scene, &mut physics);
    assert!(scene.states[0].killed);
    let velocity = physics.bodies[body].linvel() / crate::physics::SCALE;
    assert!(
        velocity.distance(first.pre_velocities[side]) < 0.1,
        "{velocity}"
    );
}

/// The apartment of d1_trainstation_03, with its television and the window it goes through.
fn apartment() -> (World, usize, usize) {
    let root = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
    let bytes = vfs.read("maps/d1_trainstation_03.bsp").unwrap().unwrap();
    let bsp = source_assets::bsp::Bsp::parse(&bytes).unwrap();
    let mut world = bsp.world("d1_trainstation_03").unwrap();
    source_assets::models::append_models(&mut world, &vfs);
    source_assets::bone_followers::resolve(&mut world, &vfs);
    source_assets::converted_props::resolve(&mut world, &vfs);
    let named = |name| {
        world
            .entities
            .iter()
            .position(|e| e.is_named(name))
            .unwrap()
    };
    let (tv, pane) = (
        named("prop_flr1tv4_body"),
        named("window_flr1rm3_2_breakable"),
    );
    (world, tv, pane)
}

/// One of the three hits that the retail game told of a throw at the window: how fast they met,
/// the seconds since the hit before, and how the television moved and spun (degrees per second
/// about its own axes) after it.
struct Told {
    speed: f32,
    since: f32,
    velocity: Vec3,
    spin: Vec3,
}

const TOLD: [Told; 3] = [
    Told {
        speed: 257.958,
        since: 0.,
        velocity: Vec3::new(-6.092, -170.028, -112.017),
        spin: Vec3::new(-104.56, -799.821, 749.979),
    },
    Told {
        speed: 120.131,
        since: 0.003575,
        velocity: Vec3::new(-12.844, -130.76, -96.862),
        spin: Vec3::new(-317.755, -196.864, 1103.002),
    },
    Told {
        speed: 316.946,
        since: 0.001264,
        velocity: Vec3::new(-33.284, 43.103, -62.581),
        spin: Vec3::new(-11.949, 263.819, 96.92),
    },
];

/// The television goes on from where the retail game had it before the first hit.
#[test]
#[ignore = "requires owned HL2 installation"]
fn owned_apartment_tv_meets_the_pane_as_the_retail_game_told() {
    let (world, tv, pane) = apartment();
    let mut physics = Physics::new(&world);
    let body = physics.entity_body(tv).unwrap();
    let start = Vec3::new(-4431.878, -4973.255, 308.217);
    let angles = Vec3::new(3.343, 86.993, 19.931);
    // The step adds its share of gravity and drag to what was told of the hit.
    let velocity = Vec3::new(0., -255.301, -149.357) + Vec3::new(0., -0.575, 8.66);
    assert!(physics.place_body(tv, start, angles, velocity));
    let turned = |physics: &Physics| *physics.bodies[body].rotation();
    let spin = turned(&physics) * (Vec3::new(70.179, 9.962, -11.704) * 1f32.to_radians());
    physics.bodies[body].set_angvel(spin, true);
    physics.tick(TICK);
    let met = |hit: &&crate::physics::PhysicsCollision| hit.entities.contains(&Some(tv));
    let hits: Vec<_> = physics.resolved_collisions.iter().filter(met).collect();
    assert_eq!(hits.len(), TOLD.len());
    for (n, (hit, told)) in hits.iter().zip(&TOLD).enumerate() {
        let side = usize::from(hit.entities[1] == Some(tv));
        assert_eq!(hit.entities[1 - side], Some(pane));
        let after = hits.get(n + 1).map(|next| {
            let side = usize::from(next.entities[1] == Some(tv));
            next.spins[side]
        });
        let after = after.unwrap_or_else(|| physics.bodies[body].angvel());
        let spin = turned(&physics).inverse() * after * 1f32.to_degrees();
        let (velocity, since) = (hit.post_velocities[side], hit.delta_time);
        let here = format!("{n}: {} after {since} s, {velocity}, {spin}", hit.speed);
        assert!((hit.speed - told.speed).abs() < 1., "{here}");
        assert!(n == 0 || (since - told.since).abs() < 5e-5, "{here}");
        assert!(velocity.distance(told.velocity) < 1., "{here}");
        assert!(
            (spin.length() / told.spin.length() - 1.).abs() < 0.02,
            "{here}"
        );
        // It turns by some degrees between a hit and the end of the step.
        assert!(spin.distance(told.spin) < 100., "{here}");
    }
}

#[test]
#[ignore = "requires owned HL2 installation"]
fn owned_apartment_tv_first_throw_breaks_the_pane() {
    let (world, tv, pane) = apartment();
    let results = [true, false].map(|near| first_throw(&world, tv, pane, near));
    assert_eq!(
        results, [true; 2],
        "first throw with and without contact prediction"
    );
}

fn first_throw(world: &World, tv: usize, pane: usize, near_player: bool) -> bool {
    let mut scene = Scene::new(world);
    let mut physics = Physics::new(world);
    for _ in 0..4 {
        physics.tick(TICK);
    }
    let body = physics.entity_body(tv).unwrap();
    if near_player {
        // Approaching the TV enables predictive contacts on the prop. Keep that state
        // without leaving a player body in the isolated throw.
        let p = player(Vec3::new(-4474., -4920., 256.5), Vec3::ZERO);
        physics.update_player_shadow(&crate::physics::ShadowMove::new(&p, p.feet, None), TICK);
        physics.remove_player_shadow();
        assert!(physics.bodies[body].soft_ccd_prediction() > 0.);
    }
    // Controlled release from the apartment replay, six degrees up after backing away.
    let start = Vec3::new(-4432., -4899.028, 325.72015);
    let (up, ahead) = 6f32.to_radians().sin_cos();
    let velocity = Vec3::new(0., -ahead, up) * (4000. / 15.);
    assert!(physics.place_body(tv, start, Vec3::Y * 90., velocity));
    let torque = Vec3::new(-19.8412, -36.2487, -5.4612);
    let spin = crate::physics::drives::spin_by(&physics.bodies[body], torque * 1f32.to_radians());
    physics.bodies[body].set_angvel(spin, true);
    let mut inventory = Inventory::default();
    let mut strikes = 0;
    for tick in 1..=42 {
        physics.tick(TICK);
        let events = physics.resolved_collisions.iter();
        for hit in events.filter(|hit| hit.entities.contains(&Some(pane))) {
            strikes += 1;
            eprintln!("tick {tick}: {:.1} units/s, {:?}", hit.speed, hit.position);
        }
        queue_brush_damage(&physics, world, &mut scene, &|_| false);
        let damage = std::mem::take(&mut scene.entity_damage);
        inventory.apply_projectile_damage(damage, world, &mut scene, &mut physics);
    }
    let position = physics.body_state(body).unwrap().position;
    eprintln!(
        "broken {}, television at {position}",
        scene.states[pane].killed
    );
    scene.states[pane].killed && position.y < -4983. && strikes > 1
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
        it.2.set_body_velocity(body, Vec3::NEG_Z * 800., Vec3::ZERO);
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
