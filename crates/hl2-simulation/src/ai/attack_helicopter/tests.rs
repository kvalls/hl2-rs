use super::super::track_pather::Paths;
use super::*;
use crate::skill::Skill;
use modkit_core::{Entity, World};

fn entity(pairs: &[(&str, &str)]) -> Entity {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    Entity {
        properties: pairs.iter().map(own).collect(),
    }
}

fn track(name: &str, target: &str, origin: &str) -> Entity {
    entity(&[
        ("classname", "path_track"),
        ("targetname", name),
        ("target", target),
        ("origin", origin),
    ])
}

fn chopper(flags: &str) -> Entity {
    entity(&[
        ("classname", "npc_helicopter"),
        ("spawnflags", flags),
        ("origin", "0 0 1000"),
        ("angles", "0 90 0"),
    ])
}

/// A path to the north, 1000 units up.
fn paths() -> Paths {
    Paths::new(&World {
        entities: vec![
            track("n1", "n2", "0 500 1000"),
            track("n2", "n3", "0 3000 1000"),
            track("n3", "", "0 6000 1000"),
        ],
        ..Default::default()
    })
}

/// A player on foot whose center is at `center`.
fn player(center: Vec3) -> Enemy {
    let half = Vec3::new(16., 16., 36.);
    Enemy {
        entity: usize::MAX,
        player: true,
        center,
        eyes: center + Vec3::Z * 28.,
        bounds: (center - half, center + half),
        velocity: Vec3::ZERO,
        visible: true,
        vehicle: None,
    }
}

struct Flight {
    chopper: Helicopter,
    paths: Paths,
    now: f64,
    passed: Vec<usize>,
    enemy: Option<Enemy>,
    health: f32,
    /// Its commands, each with its time.
    done: Vec<(f64, Command)>,
}

impl Flight {
    fn new(flags: &str) -> Self {
        Self {
            chopper: Helicopter::for_entity(0, &chopper(flags)).unwrap(),
            paths: paths(),
            now: 0.,
            passed: Vec::new(),
            enemy: None,
            health: 5600.,
            done: Vec::new(),
        }
    }
    fn started(flags: &str) -> Self {
        let mut f = Self::new(flags);
        f.chopper.start(0.);
        f
    }
    fn with<R>(
        &mut self,
        act: impl FnOnce(&mut Helicopter, &View, &Around, &mut Vec<Command>) -> R,
    ) -> R {
        let body = self.chopper.body;
        let turn = crate::physics::angles(body.angles);
        let gun = body.origin + turn * Vec3::new(130., 0., -85.);
        let aim = Vec3::new(self.chopper.gun.pitch, self.chopper.gun.yaw, 0.);
        let aim = turn * crate::physics::angles(aim) * Vec3::X;
        let view = View {
            now: self.now,
            paths: &self.paths,
            origin: body.origin,
            center: body.origin,
            velocity: body.velocity,
            enemy: self.enemy.map(|e| e.center),
            sees: &|_, _| true,
        };
        let around = Around {
            enemy: self.enemy,
            mounts: Mounts {
                gun,
                muzzle: gun + aim * 74.,
                bomb: body.origin + turn * Vec3::new(-63., 0., -21.),
            },
            health: (self.health, 5600.),
            numbers: gun::Numbers::of(&Skill::default()),
            spheres: &[],
            boxes: &[],
            props: &|_| Vec::new(),
            can_bomb: &|_| true,
        };
        let mut out = Vec::new();
        let result = act(&mut self.chopper, &view, &around, &mut out);
        self.done.extend(out.into_iter().map(|c| (self.now, c)));
        result
    }
    fn input(&mut self, input: &str, parameter: &str) {
        self.input_at(input, parameter, None);
    }
    fn input_at(&mut self, input: &str, parameter: &str, named: Option<Vec3>) {
        let message = Message {
            input,
            parameter,
            named,
        };
        let took = self.with(|h, view, around, out| h.input(view, &message, around, out));
        assert!(took, "{input}");
    }
    fn fly(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.015).round() as usize {
            self.now += 0.015;
            if self.chopper.started && self.now >= self.chopper.next_think {
                let passed = self.with(|h, view, around, out| h.think(view, around, out));
                self.passed.extend(passed);
            }
            self.chopper.body.origin += self.chopper.body.velocity * 0.015;
            self.chopper.body.turn(0.015);
        }
    }
    fn times(&self, of: impl Fn(&Command) -> bool) -> Vec<f64> {
        let done = self.done.iter().filter(|(_, c)| of(c));
        done.map(|(at, _)| *at).collect()
    }
}

#[test]
fn every_input_of_the_list_is_taken() {
    for input in INPUTS {
        Flight::new("0").input_at(input, "0", Some(Vec3::ZERO));
    }
}

#[test]
fn the_fly_by_passes_its_nodes_at_speed() {
    // As d1_canals_01's makers and relays send it.
    let mut f = Flight::new("192");
    f.fly(1.);
    assert_eq!(
        f.chopper.body.origin,
        Vec3::Z * 1000.,
        "it waits for Activate"
    );
    f.input("activate", "");
    f.input("flytospecifictrackviapath", "n3");
    f.input("startpatrol", "");
    f.fly(0.5);
    f.input("movetopspeed", "");
    assert!((f.chopper.body.velocity.length() - MAX_SPEED).abs() < 1.);
    f.fly(7.);
    assert_eq!(f.passed, [0, 1, 2]);
    let off = f.chopper.body.origin.x.abs();
    assert!(off < 300., "{off} units off its way");
}

#[test]
fn it_hovers_near_where_it_rests() {
    let mut f = Flight::started("0");
    f.fly(20.);
    let off = f.chopper.body.origin.distance(Vec3::Z * 1000.);
    assert!(off < 150., "{off}");
    assert!(f.chopper.body.angles.x.abs() < 25.);
}

#[test]
fn a_kill_silences_it_and_removes_it_three_seconds_later() {
    let mut f = Flight::new("0");
    f.input("kill", "");
    assert!(f.chopper.silent);
    assert_eq!(f.chopper.gone_at, Some(3.));
}

#[test]
fn it_charges_two_seconds_and_fires_twelve_bursts_or_more_of_five() {
    let mut f = Flight::started("0");
    f.enemy = Some(player(Vec3::new(0., 1500., 200.)));
    f.fly(30.);
    let charges = f.times(|c| *c == Command::Sound(CHARGE_GUN));
    let shots = f.times(|c| matches!(c, Command::Shots { .. }));
    // The grace period first, then the charge.
    assert!(charges[0] >= 2., "{charges:?}");
    let wait = shots[0] - charges[0];
    assert!((1.75..2.35).contains(&wait), "{wait}");
    // One firing: the bursts of each think, until a rest of about three seconds.
    let gap = |w: &&[f64]| w[1] - w[0] > 1.;
    let ends: Vec<_> = shots.windows(2).filter(gap).map(|w| (w[0], w[1])).collect();
    let first = shots.iter().filter(|t| **t <= ends[0].0).count();
    assert!((12..=24).contains(&first), "{first} bursts");
    let rest = ends[0].1 - ends[0].0;
    assert!(rest > 2.7 + 1.75, "{rest}");
    for (_, command) in &f.done {
        if let Command::Shots { directions, .. } = command {
            assert_eq!(directions.len(), 5);
        }
    }
    let loops = f.times(|c| matches!(c, Command::GunLoop(true)));
    assert_eq!(loops.len(), ends.len() + 1, "one loop a firing");
}

#[test]
fn a_firing_hits_the_player_six_to_nine_times_and_then_spares_him() {
    let mut f = Flight::started("0");
    f.enemy = Some(player(Vec3::new(0., 1500., 200.)));
    f.fly(6.);
    let h = &mut f.chopper;
    assert!((6..=9).contains(&h.gun.most_hits), "{}", h.gun.most_hits);
    for _ in 0..h.gun.most_hits {
        assert!(!h.spares_player());
        h.struck_player();
    }
    assert!(h.spares_player());
    f.input("enabledeadlyshooting", "");
    assert!(!f.chopper.spares_player());
}

#[test]
fn it_does_not_shoot_beyond_its_reach_or_with_the_gun_off() {
    for (at, input) in [(3000., "gunon"), (1500., "gunoff")] {
        let mut f = Flight::started("0");
        f.input(input, "");
        f.enemy = Some(player(Vec3::new(0., at, 200.)));
        f.fly(10.);
        assert!(f.times(|c| matches!(c, Command::Shots { .. })).is_empty());
    }
}

#[test]
fn it_forgets_an_enemy_it_has_not_seen_for_a_minute() {
    let mut f = Flight::started("0");
    f.enemy = Some(player(Vec3::new(0., 1500., 200.)));
    f.fly(1.);
    let seen = f.now;
    f.enemy = Some(Enemy {
        visible: false,
        ..player(Vec3::new(0., 1500., 200.))
    });
    f.fly(1.);
    assert!(f.chopper.remembers(seen + 59.) && !f.chopper.remembers(seen + 61.));
    f.input("disablepathvisibilitytests", "");
    assert!(f.chopper.remembers(seen + 600.));
}

/// A vehicle at `y` on the path, going north.
fn driver(y: f32, speed: f32) -> Enemy {
    let velocity = Vec3::Y * speed;
    let center = Vec3::new(0., y, 0.);
    Enemy {
        velocity,
        vehicle: Some(Vehicle {
            center,
            velocity,
            turning: 0.,
            radius: 80.,
        }),
        ..player(center)
    }
}

#[test]
fn bombing_a_vehicle_it_leads_it_and_drops_six_bombs_in_a_row() {
    let mut f = Flight::started("0");
    f.paths = Paths::new(&World {
        entities: vec![
            track("n1", "n2", "0 500 1000"),
            track("n2", "", "0 14000 1000"),
        ],
        ..Default::default()
    });
    // At the start of the path, which it has reached when he comes.
    f.chopper.body.origin = Vec3::new(0., 500., 1000.);
    f.input("settrack", "n1");
    f.fly(0.2);
    f.input("startbombingvehicle", "");
    let speed = 400.;
    for i in 0..240 {
        f.enemy = Some(driver(600. + speed * 0.105 * i as f32, speed));
        f.fly(0.105);
    }
    // 400 units a second: halfway from 1000 to 2000 ahead.
    assert!((f.chopper.pather.lead_distance - 1500.).abs() < 1.);
    // A bomb about every second, and a longer pause after six (those that would not have been
    // fair count too).
    let bombs = f.times(|c| matches!(c, Command::Bomb { mega: false, .. }));
    let mut rows = vec![1];
    for pair in bombs.windows(2) {
        let gap = pair[1] - pair[0];
        if gap > 2.2 {
            rows.push(1);
        } else {
            assert!((0.75..1.25).contains(&gap), "{bombs:?}");
            *rows.last_mut().unwrap() += 1;
        }
    }
    assert!(rows.len() >= 3 && rows[1] == 6, "{rows:?} {bombs:?}");
}

#[test]
fn a_bomb_at_a_target_falls_on_it() {
    let mut f = Flight::started("0");
    let target = Vec3::new(700., 0., 0.);
    f.input_at("dropbombattargetalways", "spot", Some(target));
    let [(_, Command::Bomb { velocity, .. })] = f.done[..] else {
        panic!("{:?}", f.done);
    };
    // From the bay, 979 units up, under 600 units a second squared.
    let time = (2. * 979f32 / 600.).sqrt();
    let from = Vec3::new(0., -63., 979.);
    let lands = from + velocity * time - Vec3::Z * 979.;
    assert!(lands.distance(target) < 1., "{lands}");
    // A second trigger in the same frame drops nothing, and a delay holds the next.
    f.input_at("dropbombattargetalways", "spot", Some(target));
    f.input("dropbombdelay", "3");
    f.now = 2.;
    f.input_at("dropbombattargetalways", "spot", Some(target));
    assert_eq!(f.done.len(), 1);
    f.now = 3.1;
    f.input_at("dropbombattargetalways", "spot", Some(target));
    assert_eq!(f.done.len(), 2);
}

#[test]
fn a_bullrush_takes_distance_shoots_and_bombs_him_past_his_place() {
    let mut f = Flight::started("0");
    f.paths = Paths::new(&World {
        entities: vec![
            track("n1", "n2", "0 -9000 1000"),
            track("n2", "n3", "0 0 1000"),
            track("n3", "", "0 9000 1000"),
        ],
        ..Default::default()
    });
    f.input("settrack", "n2");
    f.input("startbullrushbehavior", "");
    f.enemy = Some(driver(500., 260.));
    f.fly(60.);
    let first = |c: fn(&Command) -> bool| f.times(c).first().copied().expect("done");
    let shots = first(|c| matches!(c, Command::Shots { .. }));
    let bombs = first(|c| matches!(c, Command::Bomb { mega: false, .. }));
    assert!(shots < bombs, "it shoots on its way in: {shots} {bombs}");
    assert!(f.times(|c| *c == Command::Sound(MEGABOMB_ALERT)).is_empty());
    // A quarter of its health gone, it drops rows on its next way in.
    f.health = 4000.;
    f.done.clear();
    f.fly(60.);
    assert_eq!(f.times(|c| *c == Command::Sound(MEGABOMB_ALERT)).len(), 1);
    assert!(!f
        .times(|c| matches!(c, Command::Bomb { mega: true, .. }))
        .is_empty());
}
