use modkit_core::{movement::CollisionWorld, movement::TICK, Brush, BrushModel, Plane};

use super::ride::{Passenger, Ride};
use super::*;
use crate::{physics::tests::native_prop_world, player_use::UseView};

#[test]
fn approach_stops_at_the_target() {
    assert_eq!(approach(1., 0., 0.25), 0.25);
    assert_eq!(approach(1., 0.9, 0.25), 1.);
    assert_eq!(approach(-1., 0., 0.25), -0.25);
}

#[test]
fn a_remapped_value_stops_at_both_ends() {
    assert_eq!(remap_clamped(5., (0., 10.), (0., 2.)), 1.);
    assert_eq!(remap_clamped(-5., (0., 10.), (0., 2.)), 0.);
    assert_eq!(remap_clamped(50., (0., 10.), (0., 2.)), 2.);
    assert_eq!(remap_clamped(1., (0., 0.), (3., 4.)), 4.);
}

#[test]
fn a_waves_length_is_read_from_its_header() {
    let mut wave = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0".to_vec();
    wave.extend([1, 0, 1, 0, 0x44, 0xac, 0, 0]);
    wave.extend(44_100u32.to_le_bytes());
    wave.extend([1, 0, 8, 0]);
    wave.extend(b"data");
    wave.extend(66_150u32.to_le_bytes());
    assert_eq!(wave_seconds(&wave), Some(1.5));
    assert_eq!(wave_seconds(&wave[..30]), None);
}

fn entity(pairs: &[(&str, &str)]) -> Entity {
    let pair = |(key, value): &(&str, &str)| (key.to_string(), value.to_string());
    Entity {
        properties: pairs.iter().map(pair).collect(),
    }
}

fn block(mins: Vec3, maxs: Vec3) -> BrushModel {
    let planes = Vec3::AXES.into_iter().enumerate().flat_map(|(axis, unit)| {
        let plane = |normal, distance| Plane { normal, distance };
        [plane(unit, maxs[axis]), plane(-unit, -mins[axis])]
    });
    let brush = Brush {
        planes: planes.collect(),
        contents: 0x1_0000,
    };
    BrushModel {
        id: 7,
        surfaces: Vec::new(),
        brushes: vec![brush],
        mins,
        maxs,
    }
}

/// A box of 40 units at (100, 200, 20) as an object of `class`, and a vehicle clip across its
/// way at x 200.
fn before_a_clip(class: &str) -> (World, Physics) {
    let mut world = native_prop_world();
    world.model_instances[0].kind = class.into();
    world.model_instances[0].entity = Some(0);
    world.entities.push(entity(&[("classname", class)]));
    let clip = [("classname", "func_vehicleclip"), ("model", "*7")];
    world.entities.push(entity(&clip));
    let (mins, maxs) = (Vec3::new(200., 0., -50.), Vec3::new(210., 400., 300.));
    world.brush_models.push(block(mins, maxs));
    let physics = Physics::new(&world);
    (world, physics)
}

#[test]
fn only_a_vehicle_runs_into_a_vehicle_clip() {
    let slides_to = |class: &str, on: bool| {
        let (_, mut physics) = before_a_clip(class);
        if class == AIRBOAT {
            assert!(physics.set_up_vehicle(0, &script::Body::default(), airboat::GRAVITY));
        }
        physics.set_entity(1, Vec3::ZERO, Quat::IDENTITY, on);
        let body = physics.entity_body(0).unwrap();
        for _ in 0..100 {
            physics.set_body_velocity(body, Vec3::X * 300., Vec3::ZERO);
            physics.tick(TICK);
        }
        physics.entity_pose(0).unwrap().0.x
    };
    let stopped = slides_to(AIRBOAT, true);
    assert!((170. ..185.).contains(&stopped), "{stopped}");
    assert!(
        slides_to(AIRBOAT, false) > 400.,
        "a disabled one is not there"
    );
    assert!(slides_to("prop_physics", true) > 400.);
}

#[test]
fn nobody_on_foot_and_no_ray_meets_a_vehicle_clip() {
    let (_, mut physics) = before_a_clip(AIRBOAT);
    physics.refresh_queries();
    let (from, to) = (Vec3::new(160., 100., 40.), Vec3::new(260., 100., 40.));
    let (mins, maxs) = (Vec3::new(-16., -16., 0.), Vec3::new(16., 16., 72.));
    let walked = physics.trace_hull(from, to, mins, maxs);
    assert!(walked.fraction == 1. && !walked.start_solid, "{walked:?}");
    assert!(physics.filtered_ray(from, to, &|_| true).is_none());
}

#[test]
fn the_script_sets_the_mass_its_center_and_the_boat_falls_slower() {
    let (_, mut physics) = before_a_clip(AIRBOAT);
    let script = script::Body {
        mass: Some(500.),
        mass_center: Some(Vec3::new(0., 5., -10.)),
        counter_torque: 0.,
    };
    assert!(
        !physics.set_up_vehicle(1, &script, airboat::GRAVITY),
        "no body"
    );
    assert!(physics.set_up_vehicle(0, &script, airboat::GRAVITY));
    let mass = physics.entity_mass(0).unwrap();
    assert!((mass - 500.).abs() < 0.01, "{mass}");
    let body = physics.entity_body(0).unwrap();
    let (origin, turned) = physics.entity_pose(0).unwrap();
    let center = turned.inverse() * (physics.center_of_mass(body).unwrap() - origin);
    assert!(
        (center - Vec3::new(0., 5., -10.)).length() < 1e-3,
        "{center}"
    );
    assert!(physics.place_body(0, Vec3::Z * 5000., Vec3::ZERO, Vec3::ZERO));
    physics.drag_disabled.insert(body);
    for _ in 0..10 {
        physics.tick(TICK);
    }
    let speed = physics.body_state(body).unwrap().velocity.z;
    // 9.81 m/s² for 0.15 s, not the map's 15.24.
    assert!((speed + 57.9).abs() < 1., "{speed}");
}

#[test]
fn a_boat_without_its_script_is_left_alone() {
    let mut world = World::default();
    world.entities.push(entity(&[("classname", AIRBOAT)]));
    let mut scene = Scene::new(&world);
    scene.vehicles.boarding = Some(0);
    let player = Passenger {
        eye: Vec3::ZERO,
        angles: Vec3::ZERO,
        turned: (0., 0.),
        dead: false,
    };
    assert_eq!(scene.ride(&world, &mut Physics::default(), player), None);
    assert!(!scene.vehicles.occupied() && !scene.vehicles.use_from_seat());
}

#[test]
fn a_boats_own_outputs_reach_the_map() {
    let mut world = World::default();
    let boat = [("classname", AIRBOAT), ("PlayerOn", "gate,Kill,,0,1")];
    world.entities.push(entity(&boat));
    let gate = [("classname", "func_brush"), ("targetname", "gate")];
    world.entities.push(entity(&gate));
    let mut scene = Scene::new(&world);
    scene.fire(0, "PlayerOn", usize::MAX);
    scene.tick(&world, Vec3::ZERO, TICK);
    assert!(scene.states[1].killed);
}

#[test]
fn a_vehicle_clip_takes_enable_and_disable() {
    let mut world = World::default();
    let clip = [("classname", "func_vehicleclip"), ("targetname", "clip")];
    world.entities.push(entity(&clip));
    let mut scene = Scene::new(&world);
    for (input, solid) in [("Disable", false), ("Enable", true)] {
        scene.send_named("clip", input, "", 0.);
        scene.tick(&world, Vec3::ZERO, TICK);
        assert_eq!(scene.states[0].collides(), solid, "{input}");
    }
}

/// d1_canals_06 with its boat, which waits in the template of a new game.
struct Canals {
    world: World,
    scene: Scene,
    physics: Physics,
    boat: usize,
    player: Passenger,
}

impl Canals {
    fn new() -> Self {
        let game = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount(&game).unwrap();
        let data = std::fs::read(game.join("hl2/maps/d1_canals_06.bsp")).unwrap();
        let bsp = source_assets::bsp::Bsp::parse(&data).unwrap();
        let mut world = bsp.world("d1_canals_06").unwrap();
        for entity in &mut world.entities {
            // Their models take a minute to load and none is in the way.
            if entity.class().starts_with("npc_") || entity.class().starts_with("item_") {
                entity.properties.clear();
            }
        }
        source_assets::models::append_models(&mut world, &vfs);
        let mut scene = Scene::new(&world);
        scene.load_vehicles(&world, &vfs);
        println!("unsupported: {:?}", scene.diagnostics.unsupported);
        let boat = (world.entities.iter().position(|e| e.class() == AIRBOAT)).unwrap();
        let physics = Physics::new(&world);
        let player = Passenger {
            eye: Vec3::ZERO,
            angles: Vec3::ZERO,
            turned: (0., 0.),
            dead: false,
        };
        Self {
            world,
            scene,
            physics,
            boat,
            player,
        }
    }

    /// The same map as another one the player drives into, 100 units further up.
    fn next(&self) -> Self {
        let game = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount(&game).unwrap();
        let world = self.world.clone();
        let mut scene = Scene::with_campaign(&world, false);
        scene.load_vehicles(&world, &vfs);
        let crossing = (self.scene).vehicle_crossing(&self.physics, Vec3::Z * 100.);
        scene.bring_vehicle(crossing);
        Self {
            physics: Physics::new(&world),
            world,
            scene,
            boat: self.boat,
            player: self.player,
        }
    }

    /// The player walks from where the map starts to the boat, until +USE finds it.
    fn walk_to_boat(&mut self) -> bool {
        let mut player = modkit_core::movement::Player::new(self.world.spawn().0);
        for tick in 0..600 {
            let to = self.boat().center - player.eye();
            let forward = to.normalize();
            let view = UseView::new(player.eye(), forward, player.feet, false);
            self.player.eye = player.eye();
            if tick % 10 == 0 && to.length() < 200. {
                let found = self.scene.find_use(&self.world, &self.physics, &view);
                if found == Some(self.boat) {
                    println!(
                        "+USE finds the boat from {:.1} after {tick} ticks",
                        player.feet
                    );
                    return true;
                }
            }
            let input = modkit_core::movement::Input {
                forward: 1.,
                yaw: to.y.atan2(to.x),
                ..Default::default()
            };
            player.step(input, &self.physics, TICK);
            self.tick();
        }
        println!("stands at {:.1}", player.feet);
        false
    }

    fn tick(&mut self) -> Option<Ride> {
        let feet = self.player.eye - Vec3::Z * 64.;
        self.scene.follow_objects(&self.physics);
        self.scene.tick(&self.world, feet, TICK);
        for (id, state) in self.scene.states.iter().enumerate() {
            let at = (state.origin, state.rotation);
            self.physics.set_entity(id, at.0, at.1, state.collides());
        }
        self.physics.refresh_entity_queries();
        let world = &self.world;
        crate::awakening::physics_step(world, &mut self.scene, &mut self.physics, TICK);
        let ride = self.scene.ride(world, &mut self.physics, self.player);
        if let Some(Ride::Seated { eye, angles, .. }) = ride {
            (self.player.eye, self.player.angles) = (eye, angles);
        }
        ride
    }

    fn run(&mut self, seconds: f32) -> Option<Ride> {
        (0..(seconds / TICK) as usize).fold(None, |_, _| self.tick())
    }

    fn boat(&self) -> airboat::Motion {
        self.physics.vehicle_motion(self.boat).unwrap().0
    }

    fn report(&self, what: &str) {
        let motion = self.boat();
        let vehicle = self.scene.vehicles.get(self.boat).unwrap();
        println!(
            "{:6.2} {what}: at {:.1}, up {:.3}, bow {:.3}, speed {:.1}, eye {:.1}, look {:.1}, {:?}",
            self.scene.time,
            motion.origin,
            motion.up().z,
            motion.forward().z,
            motion.speed(),
            self.player.eye,
            self.player.angles,
            vehicle.seat,
        );
    }
}

/// `EnableGun`, half a second of fire to the side, and the charge that comes back.
fn the_gun_fires_where_he_looks(canals: &mut Canals) {
    let (boat, world) = (canals.boat, canals.world.clone());
    assert!((canals.scene).vehicle_input(&world, boat, "enablegun", true));
    canals.player.turned = (0., 40.);
    canals.tick();
    canals.player.turned = (0., 0.);
    canals.run(0.1);
    canals.scene.vehicles.keys.fire = true;
    canals.run(0.5);
    canals.scene.vehicles.keys.fire = false;
    let shots = canals.scene.vehicles.take_shots();
    let gun = canals.scene.vehicles.get(boat).unwrap().gun.clone();
    let looks = canals.scene.parts.vehicles[&boat].gun;
    println!("gun {gun:?}, {} tracers", shots.bullets.tracers.len());
    // It stands to the right of the driver, so its angle to a near wall is another than his.
    assert!((10. ..70.).contains(&gun.yaw) && !gun.stopped, "{gun:?}");
    assert_eq!(looks, (gun.yaw, gun.pitch));
    assert!((85..=92).contains(&gun.charge()), "{}", gun.charge());
    let (id, start, end, _) = *shots.bullets.tracers.last().unwrap();
    let view = crate::physics::angles(canals.player.angles) * Vec3::X;
    let eye = canals.player.eye;
    let seen = canals.physics.bullet_ray(eye, view, 1e4, &[boat]);
    let off = seen.unwrap().position.distance(end) / end.distance(start);
    println!("from {start:.1} to {end:.1}, {off:.3} of the way off what he sees");
    assert!(id == boat && off < 0.1, "{off}");
    canals.player.turned = (0., -40.);
    canals.tick();
    canals.player.turned = (0., 0.);
}

/// A level change keeps the boat's place, speed, driver and view; the boat of a new game there
/// is this one.
fn drives_on_in_the_next_map(canals: &Canals) {
    let mut next = canals.next();
    assert!(!next.scene.states[next.boat].collides(), "in its template");
    next.scene.vehicles.keys.forward = true;
    let before = canals.boat();
    assert!(matches!(next.tick(), Some(Ride::Seated { .. })));
    next.report("crossed");
    let after = next.boat();
    assert!(after.origin.distance(before.origin + Vec3::Z * 100.) < 15.);
    next.run(0.5);
    next.report("drives on");
    assert!(next.boat().speed() > before.speed() * 0.9);
    assert!(next.scene.vehicles.get(next.boat).unwrap().seat.drives());
    assert!(next.player.eye.distance(next.boat().origin) < 100.);
}

#[test]
#[ignore = "requires an installed owned HL2 copy"]
fn owned_airboat_is_entered_driven_and_left_on_d1_canals_06() {
    let mut canals = Canals::new();
    let boat = canals.boat;
    (canals.scene).send_named("global_newgame_template", "ForceSpawn", "", 0.);
    canals.tick();
    assert!(
        canals.scene.states[boat].collides(),
        "the template spawned it"
    );
    canals.report("spawned");
    canals.run(4.);
    canals.report("rests");
    let rest = canals.boat();
    assert!(rest.up().z > 0.95 && rest.velocity.length() < 15.);

    assert!(canals.walk_to_boat());
    let feet = canals.player.eye - Vec3::Z * 64.;
    canals.scene.use_entity_at(&canals.world, boat, feet);
    assert!(matches!(canals.tick(), Some(Ride::Seated { .. })));
    canals.report("gets in");
    canals.run(3.);
    canals.report("sits");
    let vehicle = canals.scene.vehicles.get(boat).unwrap();
    assert!(vehicle.seat.drives());

    the_gun_fires_where_he_looks(&mut canals);

    canals.scene.vehicles.keys.forward = true;
    let start = canals.boat().origin;
    let mut fastest = 0f32;
    for second in 1..=8 {
        canals.run(1.);
        fastest = fastest.max(canals.boat().speed());
        canals.report(&format!("second {second}"));
        if second == 3 {
            drives_on_in_the_next_map(&canals);
        }
    }
    let way = canals.boat().origin.distance(start);
    println!("{way:.0} units, at most {fastest:.0} units/s");
    println!("crash damage {:?}", canals.scene.player_damage);
    assert!(way > 600. && fastest > 250.);

    canals.scene.vehicles.keys = Keys::default();
    for _ in 0..20 {
        canals.run(1.);
        let mph = canals.scene.vehicles.get(boat).unwrap().miles_per_hour();
        if mph <= airboat::LOCK_SPEED {
            break;
        }
    }
    canals.report("glides");
    assert!(canals.scene.vehicles.use_from_seat());
    let mut left = None;
    for _ in 0..400 {
        if let Some(Ride::Left { feet, angles }) = canals.tick() {
            left = Some((feet, angles));
            break;
        }
    }
    let (feet, angles) = left.expect("he got out");
    println!("out at {feet:.1}, looks {angles:.1}");
    assert!(!canals.scene.vehicles.occupied());
    assert!(feet.distance(canals.boat().origin) < 200.);
    let (mins, maxs) = (Vec3::new(-16., -16., 0.), Vec3::new(16., 16., 72.));
    assert!(
        !canals
            .physics
            .trace_hull(feet, feet, mins, maxs)
            .start_solid
    );
}
