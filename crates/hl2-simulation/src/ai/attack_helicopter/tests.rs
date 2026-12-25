use super::super::track_pather::Paths;
use super::*;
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

struct Flight {
    chopper: Helicopter,
    paths: Paths,
    now: f64,
    passed: Vec<usize>,
}

impl Flight {
    fn new(flags: &str) -> Self {
        Self {
            chopper: Helicopter::for_entity(0, &chopper(flags)).unwrap(),
            paths: paths(),
            now: 0.,
            passed: Vec::new(),
        }
    }
    fn input(&mut self, input: &str, parameter: &str) {
        let body = self.chopper.body;
        let view = View {
            now: self.now,
            paths: &self.paths,
            origin: body.origin,
            center: body.origin,
            velocity: body.velocity,
            enemy: None,
            sees: &|_, _| true,
        };
        assert!(self.chopper.input(&view, input, parameter), "{input}");
    }
    fn fly(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.015) as usize {
            self.now += 0.015;
            let body = self.chopper.body;
            if self.chopper.started && self.now >= self.chopper.next_think {
                let view = View {
                    now: self.now,
                    paths: &self.paths,
                    origin: body.origin,
                    center: body.origin,
                    velocity: body.velocity,
                    enemy: None,
                    sees: &|_, _| true,
                };
                self.passed.extend(self.chopper.think(&view, None, &[]));
            }
            self.chopper.body.origin += self.chopper.body.velocity * 0.015;
            self.chopper.body.turn(0.015);
        }
    }
}

#[test]
fn the_fly_by_passes_its_nodes_at_speed() {
    // As d1_canals_01's makers and relays send it.
    let mut f = Flight::new("192");
    f.fly(1.);
    assert_eq!(f.chopper.body.origin, Vec3::Z * 1000., "it waits for Activate");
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
    let mut f = Flight::new("0");
    f.chopper.start(0.);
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
