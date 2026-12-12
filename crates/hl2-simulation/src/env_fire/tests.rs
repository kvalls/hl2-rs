use super::*;
use modkit_core::Entity;

/// A flat floor at z 0, an open world and the given candidates.
struct Flat {
    origins: Vec<Vec3>,
    candidates: Vec<Candidate>,
    walls: bool,
}
impl FireWorld for Flat {
    fn origin(&self, id: usize) -> Option<Vec3> {
        self.origins.get(id).copied()
    }
    fn floor(&self, from: Vec3) -> Vec3 {
        Vec3::new(from.x, from.y, 0.)
    }
    fn clear(&self, _: Vec3, _: &Candidate) -> bool {
        !self.walls
    }
    fn candidates(&self) -> &[Candidate] {
        &self.candidates
    }
}

fn entity(class: &str, origin: Vec3, keys: &[(&str, &str)]) -> Entity {
    let mut properties: Vec<(String, String)> = vec![
        ("classname".into(), class.into()),
        (
            "origin".into(),
            format!("{} {} {}", origin.x, origin.y, origin.z),
        ),
    ];
    properties.extend(keys.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    Entity {
        properties: properties.into_iter().collect(),
    }
}

/// The hl2 maps' usual fire: health 30, ignitionpoint 32, fireattack 4, damagescale 1.
fn fire(origin: Vec3, size: &str, flags: &str) -> Entity {
    scaled_fire(origin, size, flags, "1")
}

fn scaled_fire(origin: Vec3, size: &str, flags: &str, scale: &str) -> Entity {
    entity(
        "env_fire",
        origin,
        &[
            ("firesize", size),
            ("spawnflags", flags),
            ("health", "30"),
            ("ignitionpoint", "32"),
            ("fireattack", "4"),
            ("damagescale", scale),
        ],
    )
}

fn setup(entities: Vec<Entity>) -> (EnvFires, Flat) {
    let world = World {
        entities: entities.clone(),
        ..Default::default()
    };
    let mut fires = EnvFires::default();
    fires.spawn(&world);
    let origins = entities
        .iter()
        .map(|e| modkit_core::parse_vec3(e.get("origin").unwrap_or("0 0 0")).unwrap_or_default())
        .collect();
    let flat = Flat {
        origins,
        candidates: Vec::new(),
        walls: false,
    };
    (fires, flat)
}

/// Runs 15 ms ticks from `from` for `seconds`; returns the damage dealt.
fn run(fires: &mut EnvFires, world: &Flat, from: f64, seconds: f64) -> Vec<Damage> {
    let mut damage = Vec::new();
    let mut t = from;
    while t < from + seconds {
        damage.extend(fires.think(t, world));
        t += 0.015;
    }
    damage
}

fn player_at(at: Vec3) -> Candidate {
    Candidate {
        target: DamageTarget::Player,
        min: at + Vec3::new(-16., -16., 0.),
        max: at + Vec3::new(16., 16., 72.),
        center: at + Vec3::Z * 36.,
    }
}

#[test]
fn systems_follow_the_client_size_buckets() {
    assert_eq!(system(24., false), "env_fire_tiny_smoke");
    assert_eq!(system(64., true), "env_fire_small");
    assert_eq!(system(80., true), "env_fire_medium");
    assert_eq!(system(108., false), "env_fire_large_smoke");
    assert_eq!(system(256., true), "env_fire_large");
}

#[test]
fn start_on_drops_to_the_floor_and_fires_on_ignited() {
    let (mut fires, world) = setup(vec![fire(Vec3::new(0., 0., 40.), "64", "5")]);
    assert_eq!(fires.effects().count(), 0);
    fires.think(1., &world);
    let effect = fires.effects().next().unwrap();
    assert_eq!(effect.position, Vec3::ZERO);
    assert_eq!(effect.system, "env_fire_small_smoke");
    assert_eq!(fires.events, vec![Event::Output(0, "OnIgnited")]);
}

#[test]
fn burn_damage_per_second_follows_size_and_damagescale() {
    for (size, scale, expected) in [
        ("64", "1", 1.),
        ("128", "1", 2.),
        ("256", "1", 7.),
        ("128", "3", 5.),
        ("256", "0", 1.),
    ] {
        let (mut fires, mut world) = setup(vec![scaled_fire(Vec3::ZERO, size, "5", scale)]);
        world.candidates = vec![player_at(Vec3::new(4., 0., 0.))];
        // Full heat from the start (START_ON); the second interval's damage is steady.
        let damage = run(&mut fires, &world, 1., 1.95);
        assert_eq!(damage.len(), 2, "size {size}");
        assert_eq!(damage[1].amount, expected, "size {size} scale {scale}");
        assert_eq!(damage[1].kind, DMG_BURN);
    }
}

#[test]
fn walls_block_and_far_things_take_no_burn() {
    let (mut fires, mut world) = setup(vec![fire(Vec3::ZERO, "128", "5")]);
    let crate_at = |x: f32| Candidate {
        target: DamageTarget::Entity(9),
        min: Vec3::new(x - 8., -8., 0.),
        max: Vec3::new(x + 8., 8., 16.),
        center: Vec3::new(x, 0., 8.),
    };
    // The entity box at full heat is ±32; the player box ±64.
    world.candidates = vec![
        crate_at(30.),
        crate_at(50.),
        player_at(Vec3::new(70., 0., 0.)),
    ];
    let damage = run(&mut fires, &world, 1., 0.5);
    let targets: Vec<_> = damage.iter().map(|d| d.target).collect();
    assert_eq!(targets, vec![DamageTarget::Entity(9), DamageTarget::Player]);
    world.walls = true;
    assert!(run(&mut fires, &world, 2., 1.).is_empty());
}

#[test]
fn growth_takes_fireattack_seconds_once_lit_by_input() {
    let (mut fires, world) = setup(vec![fire(Vec3::ZERO, "64", "1")]);
    assert!(fires.input(0, "startfire", 0., 0.));
    run(&mut fires, &world, 0., 0.1);
    // Lit at zero heat: absorb (32 * 0.05) takes the first 0.53 heat of growth.
    let heat = |f: &EnvFires| f.fires[&0].heat;
    run(&mut fires, &world, 0.1, 2.);
    assert!(heat(&fires) > 4. && heat(&fires) < 16., "{}", heat(&fires));
    run(&mut fires, &world, 2.1, 3.);
    assert_eq!(heat(&fires), 16.);
}

#[test]
fn a_burning_fire_lights_its_neighbour_by_spread() {
    let (mut fires, world) = setup(vec![
        fire(Vec3::ZERO, "128", "5"),
        fire(Vec3::new(40., 0., 0.), "128", "1"),
        fire(Vec3::new(400., 0., 0.), "128", "1"),
    ]);
    run(&mut fires, &world, 0., 3.);
    let burning: Vec<_> = fires.effects().map(|e| e.id).collect();
    assert_eq!(burning, vec![0, 1]);
}

#[test]
fn fuel_runs_out_a_second_after_it_ends_and_extinguish_clears_infinite() {
    let (mut fires, world) = setup(vec![fire(Vec3::ZERO, "64", "4")]);
    // 300 thinks of 0.1 fuel; a think lands on the first 15 ms tick past its deadline.
    run(&mut fires, &world, 0., 31.);
    assert_eq!(fires.burning(), 1);
    run(&mut fires, &world, 31., 3.);
    assert_eq!(fires.burning(), 0);
    assert!(fires.events.contains(&Event::Output(0, "OnExtinguished")));
    // Gone out with a −20 debt from full heat (16), kept (no spawnflag 128) and relightable.
    assert_eq!(fires.fires[&0].heat, -4.);
    let (mut fires, world) = setup(vec![fire(Vec3::ZERO, "64", "5")]);
    run(&mut fires, &world, 0., 40.);
    assert_eq!(fires.burning(), 1, "infinite");
    fires.input(0, "extinguish", 0.5, 40.);
    run(&mut fires, &world, 40., 1.);
    assert_eq!(fires.burning(), 0);
    fires.input(0, "startfire", 0., 41.);
    run(&mut fires, &world, 41., 0.1);
    assert_eq!(fires.effects().next().unwrap().ignition, 2);
}

#[test]
fn disable_puts_out_and_blocks_start_and_die_permanent_removes() {
    let (mut fires, world) = setup(vec![fire(Vec3::ZERO, "64", "133")]);
    run(&mut fires, &world, 0., 0.5);
    fires.input(0, "disable", 0., 0.5);
    assert_eq!(fires.burning(), 0);
    assert!(fires.events.contains(&Event::Remove(0)));
    run(&mut fires, &world, 0.5, 0.1);
    assert!(fires.fires.is_empty());
    let (mut fires, world) = setup(vec![fire(Vec3::ZERO, "64", "1")]);
    fires.input(0, "disable", 0., 0.);
    fires.input(0, "startfire", 0., 0.);
    run(&mut fires, &world, 0., 0.5);
    assert_eq!(fires.burning(), 0);
}

#[test]
fn fire_source_lights_a_fire_and_the_sensor_reports_its_heat() {
    let source = entity(
        "env_firesource",
        Vec3::new(10., 0., 0.),
        &[
            ("spawnflags", "1"),
            ("fireradius", "45"),
            ("firedamage", "10"),
        ],
    );
    let sensor = entity(
        "env_firesensor",
        Vec3::new(0., 0., 0.),
        &[
            ("spawnflags", "1"),
            ("fireradius", "64"),
            ("heatlevel", "1"),
        ],
    );
    let (mut fires, world) = setup(vec![fire(Vec3::ZERO, "64", "1"), source, sensor]);
    run(&mut fires, &world, 0., 0.2);
    // 2.5 heat a think: 0.533 of it absorbed, the rest lights the fire at once.
    assert_eq!(fires.burning(), 1);
    run(&mut fires, &world, 0.2, 1.);
    assert!(fires.events.contains(&Event::Output(2, "OnHeatLevelStart")));
    fires.input(2, "disable", 0., 1.2);
    assert_eq!(
        fires.events.last(),
        Some(&Event::Output(2, "OnHeatLevelEnd"))
    );
}

#[test]
fn removed_fires_stop_without_outputs() {
    let (mut fires, mut world) = setup(vec![fire(Vec3::ZERO, "64", "5")]);
    run(&mut fires, &world, 0., 0.5);
    fires.events.clear();
    world.origins.clear();
    run(&mut fires, &world, 0.5, 0.1);
    assert_eq!(fires.burning(), 0);
    assert!(fires.events.is_empty());
}

#[test]
fn an_input_lit_fire_burns_on_its_ignition_think() {
    let (mut fires, mut world) = setup(vec![fire(Vec3::ZERO, "64", "1")]);
    world.candidates = vec![player_at(Vec3::new(4., 0., 0.))];
    fires.input(0, "startfire", 0., 1.);
    // Cold at heat 0, the box is the origin point the player stands over: 1 DMG_BURN.
    let damage = fires.think(1., &world);
    assert_eq!(damage.len(), 1);
    assert_eq!(damage[0].amount, 1.);
}

#[test]
fn a_relit_fire_in_heat_debt_still_burns_what_holds_its_origin() {
    let (mut fires, mut world) = setup(vec![fire(Vec3::ZERO, "64", "5")]);
    run(&mut fires, &world, 0., 3.);
    fires.input(0, "extinguish", 0., 3.);
    run(&mut fires, &world, 3., 0.5);
    assert!(fires.fires[&0].heat < 0.);
    fires.input(0, "startfire", 0., 3.5);
    world.candidates = vec![player_at(Vec3::new(4., 0., 0.))];
    // Growth (4 heat a second) pays the 4-heat debt off in a second; the pulse lands before.
    let damage = run(&mut fires, &world, 3.5, 0.5);
    assert_eq!(damage.len(), 1);
    assert_eq!(damage[0].amount, 1.);
    assert!(fires.fires[&0].heat < 0.);
}

#[test]
fn a_later_input_on_the_start_tick_still_wins() {
    let (mut fires, world) = setup(vec![fire(Vec3::ZERO, "64", "9")]);
    fires.input(0, "startfire", 0., 1.);
    fires.input(0, "extinguish", 0., 1.);
    run(&mut fires, &world, 1., 0.5);
    assert_eq!(fires.burning(), 0);
    let ignited = Event::Output(0, "OnIgnited");
    assert!(fires.events.contains(&ignited));
    // START_FULL then Disable: lit, then out because it has heat.
    let (mut fires, world) = setup(vec![fire(Vec3::ZERO, "64", "9")]);
    fires.input(0, "startfire", 0., 1.);
    fires.input(0, "disable", 0., 1.);
    run(&mut fires, &world, 1., 0.5);
    assert_eq!(fires.burning(), 0);
    assert!(!fires.fires[&0].enabled);
}
