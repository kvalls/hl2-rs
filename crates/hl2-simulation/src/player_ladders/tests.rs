//! Climbing in a small hall: a floor at z 0 and, behind the ladder at x 0, a landing 100 up.
use super::*;
use modkit_core::{Brush, Plane, World};
use std::f32::consts::PI;

const UP: &str = "0 0 100";

fn block(mins: Vec3, maxs: Vec3) -> Brush {
    let planes = [Vec3::X, Vec3::Y, Vec3::Z]
        .into_iter()
        .flat_map(|axis| {
            let side = |normal: Vec3, distance| Plane { normal, distance };
            [side(axis, maxs.dot(axis)), side(-axis, -mins.dot(axis))]
        })
        .collect();
    Brush {
        planes,
        contents: 1,
    }
}

fn entity(keys: &[(&str, &str)]) -> Entity {
    Entity {
        properties: keys.iter().map(|&(k, v)| (k.into(), v.into())).collect(),
    }
}

fn ladder(extra: &[(&str, &str)]) -> Entity {
    let mut keys = vec![
        ("classname", "func_useableladder"),
        ("point0", "0 0 0"),
        ("point1", UP),
    ];
    keys.extend(extra);
    entity(&keys)
}

fn exit(origin: &str) -> Entity {
    entity(&[("classname", "info_ladder_dismount"), ("origin", origin)])
}

struct Climber<W> {
    ladders: PlayerLadders,
    player: Player,
    hall: W,
    /// Where the entities are that ladders and dismount points hang on.
    places: Vec<(Vec3, Quat)>,
    seen: Vec<(usize, &'static str)>,
}

impl Climber<World> {
    fn new(entities: &[Entity], feet: Vec3) -> Self {
        let mut ladders = PlayerLadders::default();
        ladders.spawn(entities);
        let mut player = Player::new(feet);
        player.feet = feet;
        let hall = World {
            brushes: vec![
                block(Vec3::new(-500., -500., -16.), Vec3::new(500., 500., 0.)),
                block(Vec3::new(17., -500., 0.), Vec3::new(500., 500., 100.)),
            ],
            ..World::default()
        };
        Self {
            ladders,
            player,
            hall,
            places: Vec::new(),
            seen: Vec::new(),
        }
    }
}

impl<W: CollisionWorld> Climber<W> {
    fn tick(&mut self, input: Input, pitch: f32) {
        let places = &self.places;
        (self.ladders).follow(&self.hall, |id| places.get(id).copied().unwrap_or_default());
        let player = &mut self.player;
        if !(self.ladders).step(player, &self.hall, &input, pitch) {
            player.step(input, &self.hall, TICK);
        }
        self.seen.append(&mut self.ladders.outputs);
    }
    fn uses(&mut self, forward: Vec3) -> bool {
        self.ladders.press_use(&self.player, &self.hall, forward)
    }
    /// Ticks until `done`, at most ten seconds' worth.
    fn until(&mut self, input: Input, pitch: f32, done: impl Fn(&Self) -> bool) -> usize {
        for tick in 0..667 {
            if done(self) {
                return tick;
            }
            self.tick(input, pitch);
        }
        panic!("never happened: {:?}", self.player);
    }
    /// `until`, but tells whether it happened.
    fn gets(&mut self, input: Input, pitch: f32, done: impl Fn(&Self) -> bool) -> bool {
        (0..667).any(|_| {
            self.tick(input, pitch);
            done(self)
        })
    }
}

fn ahead(yaw: f32) -> Input {
    Input {
        forward: 1.,
        yaw,
        ..Input::default()
    }
}

fn hall_with_exits() -> Vec<Entity> {
    vec![ladder(&[]), exit("40 0 100"), exit("-40 0 0")]
}

#[test]
fn walks_onto_the_ladder_up_it_and_off_at_the_top() {
    let mut climber = Climber::new(&hall_with_exits(), Vec3::new(-90., 0., 0.));
    climber.until(ahead(0.), 0., |c| c.ladders.climbing());
    assert_eq!(climber.seen, [(0, ON)]);
    assert!(climber.player.feet.distance(Vec3::ZERO) < 4.);
    let ticks = climber.until(ahead(0.), 0., |c| !c.ladders.climbing());
    // 97 units at 200 a second: the last three are the dismount's.
    assert!((32..=34).contains(&ticks), "{ticks}");
    assert_eq!(climber.seen, [(0, ON), (0, OFF)]);
    climber.until(ahead(0.), 0., |c| c.player.feet.x > 60.);
    assert!(climber.player.grounded);
    assert!((climber.player.feet.z - 100.).abs() < 0.1);
}

#[test]
fn climbs_down_when_the_view_leads_down_and_steps_off_at_the_bottom() {
    let mut climber = Climber::new(&hall_with_exits(), Vec3::new(70., 0., 100.));
    let pitch = -50_f32.to_radians();
    climber.until(ahead(PI), pitch, |c| c.ladders.climbing());
    assert!(climber.player.feet.distance(Vec3::Z * 100.) < 4.);
    climber.until(ahead(PI), pitch, |c| !c.ladders.climbing());
    climber.until(ahead(PI), pitch, |c| c.player.feet.x < -60.);
    assert!(climber.player.grounded);
    assert!(climber.player.feet.z < 0.1);
}

#[test]
fn only_who_goes_forward_at_a_ladder_gets_on() {
    let start = Vec3::new(-24., 0., 0.);
    let cases = [
        ("backs into it", PI, -1., 0.),
        ("strafes into it", PI / 2., 0., 1.),
        ("goes past it", 40_f32.to_radians(), 1., 0.),
        ("strafes and goes forward", 0., 1., 1.),
    ];
    for (what, yaw, forward, side) in cases {
        let mut climber = Climber::new(&hall_with_exits(), start);
        let input = Input {
            forward,
            side,
            yaw,
            ..Input::default()
        };
        for _ in 0..3 {
            climber.tick(input, 0.);
        }
        assert!(climber.seen.is_empty(), "{what}");
    }
    // Who looks along it from its end gets on though something else is in the way.
    let mut climber = Climber::new(&hall_with_exits(), Vec3::new(-10., 0., 0.));
    climber.until(ahead(PI / 2.), 0.6, |c| c.ladders.climbing());
}

#[test]
fn use_gets_on_lets_go_midway_and_uses_nothing_else() {
    let mut climber = Climber::new(&hall_with_exits(), Vec3::new(-50., 0., 0.));
    let away = Input {
        yaw: PI,
        ..Input::default()
    };
    assert!(!climber.uses(-Vec3::X));
    climber.tick(away, 0.);
    assert!(climber.seen.is_empty());
    assert!(climber.uses(Vec3::X));
    climber.until(Input::default(), 0., |c| c.ladders.climbing());
    climber.until(ahead(0.), 0., |c| c.player.feet.z > 40.);
    // No key: he hangs where he is.
    let hung = climber.player.feet;
    climber.tick(Input::default(), 0.);
    assert_eq!(climber.player.feet, hung);
    // Looking past the exits he lets go; an exit he looks at takes him from here too.
    let mut other = Climber::new(&hall_with_exits(), hung);
    (other.ladders, other.player) = (climber.ladders.clone(), climber.player.clone());
    let aside = Input {
        yaw: PI / 2.,
        ..Input::default()
    };
    assert!(climber.uses(Vec3::Y));
    climber.tick(aside, 0.);
    assert!(!climber.ladders.climbing());
    assert!((climber.player.velocity - Vec3::new(0., LET_GO, LIFT)).length() < 0.01);
    assert!(other.uses(-Vec3::X));
    other.until(away, 0., |c| c.player.grounded);
    assert!(other.player.feet.distance(Vec3::X * -40.) < 1.);
}

#[test]
fn a_jump_leaves_along_the_view() {
    let leap = |forward: f32, pitch: f32| {
        let mut climber = Climber::new(&hall_with_exits(), Vec3::new(-24., 0., 0.));
        climber.until(ahead(0.), 0., |c| c.player.feet.z > 40.);
        let input = Input {
            forward,
            jump: true,
            yaw: PI,
            ..Input::default()
        };
        let player = &mut climber.player;
        assert!(!climber.ladders.step(player, &climber.hall, &input, pitch));
        assert!(!climber.ladders.climbing());
        climber.player.velocity
    };
    assert!((leap(1., 0.) - Vec3::new(-CLIMB, 0., LIFT)).length() < 0.01);
    assert!((leap(-1., 0.) - Vec3::new(CLIMB, 0., LIFT)).length() < 0.01);
    let down = leap(0., -PI / 4.);
    let flat = CLIMB * (PI / 4.).cos();
    assert!((down - Vec3::new(-flat, 0., -flat)).length() < 0.01);
}

#[test]
fn a_ladder_without_a_way_off_holds_him_at_its_end() {
    let mut climber = Climber::new(&[ladder(&[])], Vec3::new(-24., 0., 0.));
    climber.until(ahead(0.), 0.6, |c| c.player.feet.z > 98.);
    for _ in 0..40 {
        climber.tick(ahead(0.), 0.6);
    }
    assert!(climber.ladders.climbing());
    let top = climber.player.feet.z;
    assert!((99. ..=101.1).contains(&top), "{top}");
    // Use lets go there only when he is about to climb past it.
    climber.uses(Vec3::X);
    climber.tick(ahead(0.), 0.6);
    assert_eq!(climber.ladders.climbing(), top + CLIMB * TICK <= 101.);
}

#[test]
fn ducking_draws_the_feet_up_and_keeps_the_view() {
    let mut climber = Climber::new(&hall_with_exits(), Vec3::new(-24., 0., 0.));
    climber.until(ahead(0.), 0., |c| c.player.feet.z > 40.);
    let (feet, eye) = (climber.player.feet, climber.player.eye());
    climber.tick(
        Input {
            crouch: true,
            ..Input::default()
        },
        0.,
    );
    assert!(climber.player.crouched && climber.ladders.climbing());
    assert!((climber.player.feet.z - feet.z - 36.).abs() < 0.01);
    assert!((climber.player.eye() - eye).length() < 0.01);
}

#[test]
fn inputs_flags_and_pairs_of_the_maps() {
    let near = Vec3::new(-24., 0., 0.);
    let mut off = Climber::new(&[ladder(&[("StartDisabled", "1")])], near);
    off.tick(ahead(0.), 0.);
    assert!(off.seen.is_empty());
    assert!(off.ladders.input(0, "enable"));
    assert!(!off.ladders.input(0, "toggle") && !off.ladders.input(1, "enable"));
    off.until(ahead(0.), 0., |c| c.ladders.climbing());
    off.ladders.input(0, "disable");
    off.tick(ahead(0.), 0.);
    assert!(!off.ladders.climbing());

    // SF_LADDER_DONTGETON: it only tells, and Use stays free for something else.
    let mut told = Climber::new(&[ladder(&[("spawnflags", "1")])], near);
    assert!(!told.uses(Vec3::X));
    told.tick(ahead(0.), 0.);
    told.tick(ahead(0.), 0.);
    assert_eq!(told.seen, [(0, ON), (0, ON)]);
    assert!(!told.ladders.climbing() && told.player.feet.x > near.x);

    let point = |name, target, origin| {
        entity(&[
            ("classname", "func_ladderendpoint"),
            ("targetname", name),
            ("target", target),
            ("origin", origin),
        ])
    };
    let mut other = exit("-40 0 0");
    let name = |e: &mut Entity, to: &str| e.properties.push(("target".into(), to.into()));
    name(&mut other, "elsewhere");
    let mut own = exit("40 0 100");
    name(&mut own, "top");
    let pair = [
        point("top", "base", UP),
        point("base", "top", "0 0 0"),
        point("alone", "nowhere", "50 0 0"),
        own,
        other,
    ];
    let mut paired = Climber::new(&pair, near);
    assert_eq!(paired.ladders.ladders.len(), 1);
    assert_eq!(paired.ladders.ladders[0].exits.len(), 1);
    paired.until(ahead(0.), 0., |c| c.ladders.climbing());
    assert_eq!(paired.seen, [(0, ON)]);
}

#[test]
fn a_ladder_goes_where_its_parent_goes() {
    let mut ladders = PlayerLadders::default();
    ladders.spawn(&[ladder(&[("parentname", "crane")]), exit("40 0 100")]);
    let hall = World::default();
    let turned = Quat::from_rotation_z(PI / 2.);
    ladders.follow(&hall, |_| (Vec3::X * 10., Quat::IDENTITY));
    ladders.follow(&hall, |_| (Vec3::new(10., 0., 50.), turned));
    let ladder = &ladders.ladders[0];
    assert!((ladder.bottom - Vec3::new(10., -10., 50.)).length() < 0.01);
    assert!((ladder.top - Vec3::new(10., -10., 150.)).length() < 0.01);
    assert_eq!(ladder.exits[0].place, Vec3::new(40., 0., 100.));
}

/// Gets onto a ladder at the dismount point `from`, climbs it to its other end and leaves it there:
/// what went wrong, if anything did.
fn climbs_from<W: CollisionWorld>(
    climber: &mut Climber<W>,
    ladder: &Ladder,
    (from, up): (Vec3, bool),
) -> Result<(), String> {
    let yaw_to = |feet: Vec3, to: Vec3| (to.y - feet.y).atan2(to.x - feet.x);
    climber.ladders.cancel();
    climber.player = Player::new(from + Vec3::Z * 65.);
    for _ in 0..30 {
        climber.tick(Input::default(), 0.);
    }
    let feet = climber.player.feet;
    let yaw = yaw_to(feet, ladder.closest(feet));
    // Steeply, or he goes on over the end to a dismount point he faces.
    let pitch = if up { 1.2 } else { -1.2 };
    if !climber.gets(ahead(yaw), pitch, |c| c.ladders.climbing()) {
        // Something keeps him from it: he presses Use as soon as that reaches it.
        climber.player.feet = feet;
        climber.player.velocity = Vec3::ZERO;
        let forward = Vec3::new(yaw.cos(), yaw.sin(), 0.);
        let got_on = (0..200).any(|_| {
            if climber.ladders.way.is_none() {
                climber.uses(forward);
            }
            climber.tick(ahead(yaw), 0.);
            climber.ladders.climbing()
        });
        if !got_on {
            return Err("does not get on".into());
        }
    }
    // Two ladders may be in reach there.
    let i = climber.ladders.current.unwrap();
    let ladder = climber.ladders.ladders[i].clone();
    let (start, end) = if up {
        (ladder.bottom, ladder.top)
    } else {
        (ladder.top, ladder.bottom)
    };
    let last = std::cell::Cell::new(Vec3::INFINITY);
    climber.gets(ahead(yaw), pitch, |c| {
        last.replace(c.player.feet) == c.player.feet || !c.ladders.climbing()
    });
    if let Some(way) = climber.ladders.way {
        let there = way.goal.distance(end) < way.goal.distance(start);
        return there.then_some(()).ok_or("gets off too early".into());
    }
    let left = (end - climber.player.feet).round();
    if left.length() > AT_END {
        return Err(format!("does not reach the other end, {left} to go"));
    }
    if !climber.ladders.climbing() {
        // A slanted one let him down where he stands.
        return Ok(());
    }
    let hanging = climber.player.clone();
    let mut blocked = Vec::new();
    for exit in &ladder.exits {
        let to = exit.place;
        if to.distance(end) > to.distance(start) {
            continue;
        }
        (climber.player, climber.ladders.current) = (hanging.clone(), Some(i));
        let yaw = yaw_to(hanging.feet, to);
        climber.uses(Vec3::new(yaw.cos(), yaw.sin(), 0.));
        climber.tick(
            Input {
                yaw,
                ..Input::default()
            },
            0.,
        );
        if climber.ladders.way.is_some() {
            return Ok(());
        }
        blocked.push((to - end).round().to_array());
    }
    Err(format!("has no way off there: {blocked:?}"))
}

/// The maps with ways that do not lead anywhere at a map's start: how many, and why.
const CLOSED: [(&str, usize, &str); 9] = [
    ("d1_canals_13", 3, "door_craneladder holds it up"),
    ("d1_eli_01", 1, "pclip_ladder lies over it"),
    ("d1_eli_02", 2, "ladder_cover leans against it"),
    (
        "d1_town_01",
        1,
        "the dismount point below is another ladder's",
    ),
    ("d1_town_02", 4, "buildingD_roofhatch is shut"),
    ("d2_coast_04", 3, "the crane holds it up"),
    ("d2_coast_08", 1, "a drum stands on that dismount point"),
    (
        "d2_coast_12",
        1,
        "not the map: thumpers have no body here yet",
    ),
    ("d2_prison_01", 3, "no dismount point below"),
];

/// Every ladder of the campaign, from each dismount point at its ends to the other end.
#[test]
#[ignore = "needs an owned installation"]
fn the_campaigns_ladders_lead_from_end_to_end() {
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let mut names: Vec<_> = (std::fs::read_dir(game.join("hl2/maps")).unwrap())
        .filter_map(|file| file.ok()?.file_name().into_string().ok())
        .filter_map(|file| Some(file.strip_suffix(".bsp")?.to_owned()))
        .filter(|name| {
            ["d1_", "d2_", "d3_"]
                .iter()
                .any(|act| name.starts_with(act))
        })
        .collect();
    names.sort();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let told = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|threads| {
        for _ in 0..4 {
            threads.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(name) = names.get(i) else { break };
                let ways = climb_map(&game, &vfs, name);
                told.lock().unwrap().extend(ways);
            });
        }
    });
    let mut told = told.into_inner().unwrap();
    told.sort();
    let wrong: Vec<_> = told.iter().filter(|way| way.1.is_some()).collect();
    println!("{} ways, {} of them wrong:", told.len(), wrong.len());
    for (way, why) in &wrong {
        println!("  {way}: {}", why.as_deref().unwrap_or_default());
    }
    let mut closed: Vec<_> = CLOSED.iter().map(|&(name, n, _)| (name, n)).collect();
    for (way, _) in &wrong {
        let name = way.split(' ').next().unwrap();
        match closed.iter_mut().find(|(map, _)| *map == name) {
            Some((_, left)) if *left > 0 => *left -= 1,
            _ => panic!("another way that leads nowhere: {way}"),
        }
    }
    assert!(told.len() > 400 && closed.iter().all(|(_, left)| *left == 0));
}

/// Each way along the ladders of one map, and what went wrong on it.
fn climb_map(
    game: &std::path::Path,
    vfs: &source_assets::vpk::Vfs,
    name: &str,
) -> Vec<(String, Option<String>)> {
    let data = std::fs::read(game.join(format!("hl2/maps/{name}.bsp"))).unwrap();
    // d2_coast_02 is an empty file; the campaign skips it.
    let Ok(bsp) = source_assets::bsp::Bsp::parse(&data) else {
        return Vec::new();
    };
    let mut world = bsp.world(name).unwrap();
    if !(world.entities.iter())
        .any(|e| e.class().starts_with("func_") && e.class().contains("ladder"))
    {
        return Vec::new();
    }
    source_assets::models::append_models(&mut world, vfs);
    let scene = Scene::new(&world);
    let mut physics = crate::physics::Physics::new(&world);
    for (id, s) in scene.states.iter().enumerate() {
        physics.set_entity(id, s.origin, s.rotation, s.collides());
    }
    physics.refresh_queries();
    let mut climber = Climber {
        ladders: scene.trains.player_ladders.clone(),
        player: Player::new(Vec3::ZERO),
        hall: physics,
        places: (scene.states.iter())
            .map(|s| (s.origin, s.rotation))
            .collect(),
        seen: Vec::new(),
    };
    climber.tick(Input::default(), 0.);
    let mut told = Vec::new();
    for i in 0..climber.ladders.ladders.len() {
        let ladder = &mut climber.ladders.ladders[i];
        ladder.enabled = true;
        if ladder.dont_get_on {
            continue;
        }
        let ladder = ladder.clone();
        for exit in &ladder.exits {
            let [top, bottom] = [ladder.top, ladder.bottom].map(|end| end.distance(exit.place));
            let up = bottom < top;
            let way = format!(
                "{name} {:?} -> {:?} from {:?}",
                if up { ladder.bottom } else { ladder.top }
                    .round()
                    .to_array(),
                if up { ladder.top } else { ladder.bottom }
                    .round()
                    .to_array(),
                exit.place.round().to_array(),
            );
            told.push((
                way,
                climbs_from(&mut climber, &ladder, (exit.place, up)).err(),
            ));
        }
    }
    told
}
