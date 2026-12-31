//! A generator in a small room, its outputs counted, and the gravity gun before it.
use super::*;
use crate::gameplay::{Inventory, Weapon};
use crate::physics::Physics;
use crate::projectiles::{Damage, DamageTarget, EffectKind, Projectiles};
use modkit_core::{Brush, BrushModel, Entity, Plane};

const TICK: f32 = 0.015;
/// The generator's place; its box is 60 x 60 x 100 on the floor.
const GENERATOR: usize = 0;
/// Counters: [grabbed, last grabbed, put back, first put back, top, bottom].
const COUNTERS: usize = 1;
const OUTPUTS: [&str; 6] = [
    "OnBallGrabbed",
    "OnLastBallGrabbed",
    "OnBallReinserted",
    "OnFirstBallReinserted",
    "OnBallHitTopSide",
    "OnBallHitBottomSide",
];

fn slab(center: Vec3, half: Vec3) -> Brush {
    let planes = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|n| {
        [n, -n].map(|normal| Plane {
            normal,
            distance: normal.dot(center) + normal.abs().dot(half),
        })
    });
    Brush {
        planes: planes.collect(),
        contents: 1,
    }
}
fn entity(keys: &[(&str, &str)]) -> Entity {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    Entity {
        properties: keys.iter().map(own).collect(),
    }
}

struct Room {
    world: World,
    scene: Scene,
    physics: Physics,
    balls: Projectiles,
    gun: Inventory,
    weapons: BTreeMap<String, Weapon>,
    eye: Vec3,
    aim: Vec3,
    damage: Vec<Damage>,
}

impl Room {
    fn new(class: &str, keys: &[(&str, &str)], more: Vec<Entity>) -> Self {
        let half = Vec3::new(30., 30., 50.);
        let mut world = World {
            brushes: vec![
                slab(Vec3::Z * -8., Vec3::new(600., 600., 8.)),
                slab(Vec3::Z * 108., Vec3::new(600., 600., 8.)),
                slab(Vec3::new(-608., 0., 50.), Vec3::new(8., 600., 80.)),
                slab(Vec3::new(608., 0., 50.), Vec3::new(8., 600., 80.)),
            ],
            brush_models: vec![BrushModel {
                id: 1,
                surfaces: Vec::new(),
                brushes: vec![slab(Vec3::ZERO, half)],
                mins: -half,
                maxs: half,
            }],
            ..Default::default()
        };
        let mut spawner = entity(&[
            ("classname", class),
            ("targetname", "generator"),
            ("model", "*1"),
            ("origin", "0 0 50"),
            ("ballradius", "20.0"),
            ("ballcount", "1"),
            ("minspeed", "75"),
            ("maxspeed", "75"),
        ]);
        let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
        for (key, value) in keys.iter().map(own) {
            spawner.properties.retain(|(k, _)| *k != key);
            spawner.properties.push((key, value));
        }
        for output in OUTPUTS {
            let to = format!("{output},Add,1,0,-1");
            spawner.properties.push((output.into(), to));
        }
        world.entities.push(spawner);
        for output in OUTPUTS {
            let counter = [("classname", "math_counter"), ("targetname", output)];
            world.entities.push(entity(&counter));
        }
        world.entities.extend(more);
        let scene = Scene::new(&world);
        let physics = Physics::new(&world);
        let gun = Weapon {
            class: "weapon_physcannon".into(),
            magazine: -1,
            default_clip: -1,
            ammo_type: "None".into(),
            ..Default::default()
        };
        let weapons = BTreeMap::from([("weapon_physcannon".to_owned(), gun)]);
        let mut gun = Inventory::default();
        gun.give("weapon_physcannon", &weapons, 0.);
        Self {
            world,
            scene,
            physics,
            balls: Projectiles::default(),
            gun,
            weapons,
            eye: Vec3::new(-150., 0., 64.),
            aim: Vec3::X,
            damage: Vec::new(),
        }
    }
    fn generator(keys: &[(&str, &str)]) -> Self {
        let mut all = vec![("spawnflags", "8192"), ("ballrespawntime", "-1")];
        all.extend(keys);
        Self::new(SPAWNER, &all, Vec::new())
    }
    /// One tick in the game's order, with the gun's buttons.
    fn tick(&mut self, primary: bool, secondary: bool) {
        let feet = self.eye - Vec3::Z * 64.;
        self.scene.sounds.clear();
        self.scene.tick(&self.world, feet, TICK);
        self.gun.set_attack_input(primary, secondary);
        let (weapons, world) = (&self.weapons, &self.world);
        let pressed = primary || secondary;
        let scene = &mut self.scene;
        self.gun.tick(world, scene, weapons, feet, pressed, TICK);
        self.gun.physcannon_frame(
            weapons,
            world,
            scene,
            &mut self.physics,
            self.eye,
            self.aim,
            feet,
            false,
        );
        let physics = &mut self.physics;
        self.damage
            .extend(self.balls.tick(world, scene, physics, feet, false, TICK));
    }
    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / TICK) as usize {
            self.tick(false, false);
        }
    }
    fn counts(&self) -> [i32; 6] {
        std::array::from_fn(|i| self.scene.states[COUNTERS + i].value as i32)
    }
    fn ball(&self) -> &Seen {
        assert_eq!(self.scene.combine_balls.seen.len(), 1);
        &self.scene.combine_balls.seen[0]
    }
    fn aim_at_ball(&mut self) {
        self.aim = (self.ball().position - self.eye).normalize();
    }
    /// Looks at the ball and takes it.
    fn grab(&mut self) {
        self.run(1.);
        for _ in 0..40 {
            self.aim_at_ball();
            self.tick(false, true);
            if self.gun.physcannon.held.is_some() {
                break;
            }
        }
        self.tick(false, false);
        assert_eq!(self.ball().state, BallState::Held);
    }
    fn send(&mut self, target: &str, input: &str) {
        assert!(self.scene.send_named(target, input, "", 0.));
    }
}

#[test]
fn a_ball_bounces_in_its_generator_and_tells_each_end() {
    let mut room = Room::generator(&[]);
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for _ in 0..600 {
        room.tick(false, false);
        if let Some(ball) = room.scene.combine_balls.seen.first() {
            let at = ball.position;
            (low, high) = (low.min(at.z), high.max(at.z));
            assert!(at.x.abs() < 40. && at.y.abs() < 40., "{at}");
            assert_eq!((ball.radius, ball.state), (12., BallState::InField));
        }
    }
    assert!(low < 20. && high > 80., "{low} {high}");
    let [grabbed, _, _, _, top, bottom] = room.counts();
    // 9 s at 75 units a second over 76 units.
    assert!(top >= 3 && bottom >= 3 && (top - bottom).abs() <= 1);
    assert_eq!(grabbed, 0);
    let speed = room.balls.active[0].velocity.length();
    assert!((speed - 75.).abs() < 0.1, "{speed}");
}

#[test]
fn without_a_power_supply_a_ball_fades_at_the_end_and_another_comes() {
    let mut room = Room::generator(&[("spawnflags", "0"), ("ballrespawntime", "4")]);
    let mut ids = std::collections::BTreeSet::new();
    for _ in 0..400 {
        room.tick(false, false);
        ids.extend(room.scene.combine_balls.seen.iter().map(|b| b.entity));
    }
    assert!((4..=6).contains(&ids.len()), "{ids:?}");
    assert_eq!(room.counts(), [0; 6]);
}

#[test]
fn the_gun_takes_the_last_ball_and_the_generator_takes_it_back() {
    let mut room = Room::generator(&[]);
    room.grab();
    room.run(0.5);
    assert_eq!(room.counts()[..4], [1, 1, 0, 0]);
    // It hangs before the player, not in the generator.
    assert!(room.ball().position.distance(room.eye) < 100.);
    // Launched into the generator: caught, braked and on its way again.
    room.aim = (Vec3::new(0., 0., 50.) - room.eye).normalize();
    room.run(0.5);
    room.tick(true, false);
    room.run(1.5);
    assert_eq!(room.counts()[..4], [1, 1, 1, 1]);
    assert_eq!(room.ball().state, BallState::InField);
    assert!(room.ball().position.truncate().length() < 45.);
    // The same ball can be taken again.
    room.grab();
    room.run(0.1);
    assert_eq!(room.counts()[..4], [2, 2, 1, 1]);
}

#[test]
fn each_terminal_path_stops_the_held_loop_once() {
    use crate::sounds::{projectile_emitter, PatchOp};

    for order in [
        None,
        Some(Order::Kill),
        Some(Order::Explode),
        Some(Order::Fade),
        Some(Order::Dissolve),
    ] {
        let mut room = Room::generator(&[]);
        room.grab();
        let p = &mut room.balls.active[0];
        let emitter = Some(projectile_emitter(p.id));
        if let Some(order) = order {
            let orders = &mut room.scene.combine_balls.orders;
            orders.push((entity_of(p.id), order));
            if order == Order::Kill {
                // A second queued command for the same object is stale.
                orders.push((entity_of(p.id), order));
            }
        } else {
            p.position.x = 17000.;
        }
        let mut stops = 0;
        for _ in 0..200 {
            room.tick(false, false);
            stops += room
                .scene
                .sounds
                .iter()
                .filter(|s| {
                    s.emitter == emitter
                        && s.name.ends_with(".HoldingInPhysCannon")
                        && s.patch == Some(PatchOp::Destroy)
                })
                .count();
        }
        assert_eq!(stops, 1, "{order:?}");
        assert!(room.gun.physcannon.held.is_none(), "{order:?}");
    }
}

#[test]
fn a_held_ball_goes_off_after_eight_seconds_and_a_negative_time_brings_none() {
    for (time, balls) in [("-1", 0), ("4", 1)] {
        let mut room = Room::generator(&[("ballrespawntime", time)]);
        room.grab();
        room.run(7.5);
        assert_eq!(room.ball().state, BallState::Held);
        room.run(1.);
        assert!(room.scene.combine_balls.seen.is_empty());
        assert!(room.gun.physcannon.held.is_none());
        let burst = |e: &crate::projectiles::Effect| e.kind == EffectKind::BallExplosion;
        assert!(room.balls.effects.iter().any(burst));
        room.run(4.);
        assert_eq!(room.scene.combine_balls.seen.len(), balls);
    }
}

#[test]
fn a_launched_ball_leaves_at_700_and_comes_off_a_wall_at_1500() {
    let mut room = Room::generator(&[]);
    room.grab();
    room.aim = -Vec3::X;
    room.run(0.6);
    room.tick(true, false);
    let speed = |room: &Room| room.balls.active[0].velocity.length();
    assert!((speed(&room) - 700.).abs() < 1., "{}", speed(&room));
    assert_eq!(room.ball().state, BallState::Thrown);
    room.run(0.9);
    assert!((speed(&room) - 1500.).abs() < 1., "{}", speed(&room));
}

#[test]
fn a_punt_takes_a_ball_out_and_a_drop_throws_it_ahead() {
    let mut room = Room::generator(&[]);
    room.run(1.);
    room.aim_at_ball();
    room.tick(true, false);
    room.run(0.1);
    assert_eq!(room.counts()[..2], [1, 1]);
    assert_eq!(room.ball().state, BallState::Thrown);
    let speed = room.balls.active[0].velocity.length();
    assert!(speed > 600., "{speed}");

    let mut room = Room::generator(&[]);
    room.grab();
    room.aim = Vec3::Y;
    room.run(0.6);
    room.tick(false, true);
    let velocity = room.balls.active[0].velocity;
    assert!((velocity.length() - 1500.).abs() < 1.);
    assert!(velocity.normalize().dot(Vec3::Y) > 0.3, "{velocity}");
}

#[test]
fn a_disabled_generator_waits_and_a_launcher_shoots_when_told() {
    let mut room = Room::generator(&[("spawnflags", "12288")]);
    room.run(2.);
    assert!(room.scene.combine_balls.seen.is_empty());
    room.send("generator", "Enable");
    room.run(0.3);
    assert_eq!(room.ball().state, BallState::InField);

    let keys = [
        ("spawnflags", "4098"),
        ("angles", "0 180 0"),
        ("origin", "-20 0 40"),
        ("minspeed", "750"),
        ("maxspeed", "750"),
        ("maxballbounces", "-1"),
        ("ballrespawntime", "4.0f"),
    ];
    let mut room = Room::new(LAUNCHER, &keys, Vec::new());
    room.run(1.);
    assert!(room.scene.combine_balls.seen.is_empty());
    room.send("generator", "LaunchBall");
    room.run(0.06);
    assert_eq!(room.ball().state, BallState::Launched);
    // It flies at the player and ends there.
    room.run(0.5);
    assert!(room.scene.combine_balls.seen.is_empty());
    let [hit] = &room.damage[..] else {
        panic!("{:?}", room.damage);
    };
    assert_eq!((hit.target, hit.amount), (DamageTarget::Player, 15.));
}

/// The player's box is no obstacle to the balls of a launcher without flag 2.
#[test]
fn a_launcher_hurts_the_player_only_with_its_flag() {
    let keys = [
        ("spawnflags", "4096"),
        ("angles", "0 180 0"),
        ("origin", "-20 0 40"),
        ("minspeed", "750"),
        ("maxspeed", "750"),
        ("maxballbounces", "-1"),
    ];
    let mut room = Room::new(LAUNCHER, &keys, Vec::new());
    room.send("generator", "LaunchBall");
    room.run(0.4);
    assert!(room.ball().position.x < room.eye.x - 50.);
    assert!(room.damage.is_empty());
}

#[test]
fn the_first_balls_come_one_after_another() {
    let mut room = Room::generator(&[("ballcount", "3")]);
    room.run(0.25);
    assert_eq!(room.scene.combine_balls.seen.len(), 1);
    room.run(1.);
    assert_eq!(room.scene.combine_balls.seen.len(), 3);
}

/// Episode One on easy leaves a ball in the gun for 12 seconds.
#[test]
fn the_episodes_hold_a_ball_longer_on_easy() {
    for (level, held) in [(1, true), (2, false)] {
        let mut room = Room::generator(&[]);
        room.scene.combine_balls.episodic = true;
        room.scene.skill.level = level;
        room.grab();
        let hum = |own: &str| sounds(true).any(|name| name.contains(own));
        assert!(hum("Episodic.Holding") && !sounds(false).any(|n| n.contains("Episodic")));
        room.run(9.);
        assert_eq!(!room.scene.combine_balls.seen.is_empty(), held);
    }
}

/// The ball killers of Episode One's core: what they dissolve counts as taken there.
#[test]
fn a_trap_dissolves_a_ball_and_the_episodes_tell_its_generator() {
    for (episodic, counts) in [(true, [1, 1]), (false, [0, 0])] {
        let trap = entity(&[
            ("classname", "trigger_physics_trap"),
            ("targetname", "killer"),
            ("model", "*1"),
            ("origin", "0 0 50"),
            ("spawnflags", "11"),
            ("StartDisabled", "1"),
        ]);
        let keys = [("spawnflags", "8192"), ("ballrespawntime", "-1")];
        let mut room = Room::new(SPAWNER, &keys, vec![trap]);
        room.scene.combine_balls.episodic = episodic;
        room.run(1.);
        room.send("killer", "Enable");
        room.run(1.);
        let at = room.ball().position;
        assert!(!room.ball().solid, "out of reach for the gun");
        room.run(0.5);
        assert!(room.ball().position.distance(at) > 10., "it flies on");
        room.run(1.);
        assert!(room.scene.combine_balls.seen.is_empty());
        assert_eq!(room.counts()[..2], counts);
    }
}

#[test]
fn a_ball_filter_refuses_the_ball_of_an_npc() {
    let mut room = Room::generator(&[]);
    room.run(1.);
    let id = room.ball().entity;
    assert!(room.scene.ball_is_type(id, 0));
    room.scene.combine_balls.seen[0].from_npc = true;
    assert!(!room.scene.ball_is_type(id, 0));
}

#[test]
fn a_launched_ball_ends_after_its_bounces_without_a_bang() {
    let keys = [
        ("spawnflags", "4096"),
        ("angles", "0 90 0"),
        ("minspeed", "300"),
        ("maxspeed", "300"),
        ("maxballbounces", "2"),
        ("origin", "300 0 40"),
        ("launchconenoise", "0"),
    ];
    let mut room = Room::new(LAUNCHER, &keys, Vec::new());
    // Down onto the floor, up to the ceiling.
    room.scene.states[GENERATOR].rotation = Quat::from_rotation_y(1.2);
    room.send("generator", "LaunchBall");
    room.run(3.);
    assert!(room.scene.combine_balls.seen.is_empty());
    // Half a second after the second one, in which it meets a third surface.
    assert_eq!(room.balls.diagnostics.ball_bounces, 3);
    let banged = room.balls.diagnostics.ball_expirations;
    assert_eq!(banged, 1);
    let bang = |e: &crate::projectiles::Effect| e.kind == EffectKind::BallExplosion;
    assert!(!room.balls.effects.iter().any(bang));
}

/// The sockets of Episode One: a trigger for thrown balls that ends the one it meets.
#[test]
fn a_socket_takes_a_thrown_ball_only() {
    let half = Vec3::splat(40.);
    let socket = entity(&[
        ("classname", "trigger_multiple"),
        ("model", "*2"),
        ("origin", "-400 0 60"),
        ("spawnflags", "8"),
        ("filtername", "thrown"),
        ("OnTrigger", "!activator,Kill,,0,-1"),
        ("OnTrigger", "OnBallHitTopSide,Add,100,0,-1"),
    ]);
    let filter = entity(&[
        ("classname", "filter_combineball_type"),
        ("targetname", "thrown"),
        ("balltype", "2"),
    ]);
    let more = vec![socket, filter];
    let mut room = Room::new(SPAWNER, &[("spawnflags", "8192")], more);
    room.world.brush_models.push(BrushModel {
        id: 2,
        surfaces: Vec::new(),
        brushes: vec![slab(Vec3::ZERO, half)],
        mins: -half,
        maxs: half,
    });
    room.grab();
    // Held in the socket: nothing.
    let before = room.counts()[4];
    room.eye.x = -330.;
    room.aim = -Vec3::X;
    for _ in 0..40 {
        room.tick(false, false);
    }
    assert_eq!(room.counts()[4], before);
    room.eye.x = -250.;
    room.grab_again();
    room.aim = -Vec3::X;
    room.run(0.6);
    room.tick(true, false);
    room.run(0.6);
    assert_eq!(room.counts()[4], before + 100);
    assert!(room.scene.combine_balls.seen.is_empty());
}

impl Room {
    /// After a move of the eye that was too far for the hold.
    fn grab_again(&mut self) {
        if self.gun.physcannon.held.is_none() {
            self.grab();
        }
    }
}

#[test]
fn ball_filters_tell_balls_from_everything_else() {
    let filter =
        |class: &'static str, key: &'static str, value: &'static str, not: &'static str| {
            let name = ("targetname", "f");
            entity(&[("classname", class), name, (key, value), ("Negated", not)])
        };
    for (filter, player, ball) in [
        (
            filter("filter_activator_class", "filterclass", CLASS, "0"),
            false,
            true,
        ),
        (
            filter("filter_activator_class", "filterclass", CLASS, "1"),
            true,
            false,
        ),
        (
            filter("filter_combineball_type", "balltype", "0", "0"),
            false,
            true,
        ),
        (
            filter("filter_combineball_type", "balltype", "2", "0"),
            false,
            false,
        ),
        (
            filter("filter_activator_name", "filtername", "x", "0"),
            false,
            false,
        ),
    ] {
        let mut room = Room::new(SPAWNER, &[("spawnflags", "8192")], vec![filter]);
        room.run(1.);
        let id = room.ball().entity;
        let passes = |other| room.scene.passes_filter(&room.world, "f", other);
        assert_eq!((passes(usize::MAX), passes(id)), (player, ball));
    }
}
