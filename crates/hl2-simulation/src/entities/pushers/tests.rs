//! Every kind of door against a player and NPCs in its way.
use super::*;
use modkit_core::{
    movement::{CollisionWorld, Input, TICK},
    Brush, BrushModel, Entity, ModelInstance,
};

fn entity(class: &str, keys: &[(&str, &str)]) -> Entity {
    let own = [("classname", class)];
    let all = own.iter().chain(keys);
    Entity {
        properties: all.map(|(k, v)| ((*k).into(), (*v).into())).collect(),
    }
}

fn counter(name: &str) -> Entity {
    entity("math_counter", &[("targetname", name)])
}

fn boxed(id: usize, mins: Vec3, maxs: Vec3) -> BrushModel {
    BrushModel {
        id,
        surfaces: Vec::new(),
        brushes: vec![Brush::cuboid(mins, maxs, 1)],
        mins,
        maxs,
    }
}

fn floor() -> Brush {
    Brush::cuboid(Vec3::new(-400., -400., -16.), Vec3::new(400., 400., 0.), 1)
}

/// A model that is one box.
fn model(name: &str, kind: &str, entity: usize, at: Vec3, (lo, hi): (Vec3, Vec3)) -> Model {
    let pick = |bit: usize, low: f32, high: f32| if bit == 0 { low } else { high };
    let vertices = (0..8).map(|i| modkit_core::Vertex {
        position: Vec3::new(
            pick(i & 1, lo.x, hi.x),
            pick(i & 2, lo.y, hi.y),
            pick(i & 4, lo.z, hi.z),
        ),
        uv: Default::default(),
        color: [255; 4],
        light_uv: Default::default(),
        skin: None,
        normal: Vec3::ZERO,
    });
    let surface = modkit_core::Surface {
        flex_source: None,
        background: false,
        material: "box".into(),
        lightmap: None,
        vertices: vertices.collect(),
        indices: vec![
            0, 2, 3, 0, 3, 1, 4, 5, 7, 4, 7, 6, 0, 1, 5, 0, 5, 4, 2, 6, 7, 2, 7, 3, 0, 4, 6, 0, 6,
            2, 1, 3, 7, 1, 7, 5,
        ],
    };
    let instance = ModelInstance {
        model: name.into(),
        kind: kind.into(),
        entity: Some(entity),
        origin: at,
        solid: true,
        scale: 1.,
        ..Default::default()
    };
    Model { instance, surface }
}

struct Model {
    instance: ModelInstance,
    surface: modkit_core::Surface,
}

impl Model {
    fn place(self, world: &mut World) {
        let key = self.instance.asset_key();
        let triangles = self.surface.indices.as_chunks::<3>().0;
        let piece = modkit_core::ConvexPiece {
            vertices: self.surface.vertices.iter().map(|v| v.position).collect(),
            indices: triangles.to_vec(),
        };
        world.model_collision.insert(key.clone(), vec![piece]);
        world.model_assets.insert(key, vec![self.surface]);
        world.model_instances.push(self.instance);
    }
}

/// The parts of the host's tick that move the player and the doors.
struct Game {
    world: World,
    scene: Scene,
    physics: Physics,
    player: Player,
    input: Input,
}

impl Game {
    fn new(world: World, feet: Vec3) -> Self {
        let mut player = Player::new(feet + Vec3::Z * 64.);
        player.grounded = true;
        Self {
            scene: Scene::new(&world),
            physics: Physics::new(&world),
            world,
            player,
            input: Input::default(),
        }
    }

    fn tick(&mut self) {
        for &id in self.physics.dynamic.keys() {
            if let Some((origin, rotation)) = self.physics.entity_pose(id) {
                (self.scene.states[id].origin, self.scene.states[id].rotation) = (origin, rotation);
            }
        }
        let (scene, physics) = (&mut self.scene, &mut self.physics);
        scene.clear_the_way(&self.world, physics, &self.player, TICK);
        scene.tick(&self.world, self.player.feet, TICK);
        for (id, s) in scene.states.iter().enumerate() {
            physics.set_entity(id, s.origin, s.rotation, s.collides());
        }
        physics.refresh_entity_queries();
        physics.tick(TICK);
        if let Some(push) = scene.pushers.player.take() {
            self.player.feet += push.moved;
            self.input.yaw += push.yaw.to_radians();
        }
        self.player.step(self.input, physics, TICK);
    }

    fn send(&mut self, id: usize, input: &str) {
        self.scene.send(id, input, "");
    }

    fn player_stuck(&self) -> bool {
        let height = if self.player.crouched { 36. } else { 72. };
        let (mins, maxs) = (Vec3::new(-16., -16., 0.), Vec3::new(16., 16., height));
        let feet = self.player.feet;
        (self.physics.trace_hull(feet, feet, mins, maxs)).start_solid
    }

    fn count(&self, name: &str) -> f32 {
        let named = |e: &Entity| e.get("targetname") == Some(name);
        let id = self.world.entities.iter().position(named);
        self.scene.states[id.expect("a counter")].value
    }
}

/// The kinds of doors, each in the frame x 0..48 at y 0, 108 high.
const KINDS: [&str; 10] = [
    "panelled",
    "prop",
    "rotating",
    "sliding",
    "lift",
    "tilting",
    "attached",
    "double prop",
    "double rotating",
    "double sliding",
];

fn door_world(kind: &str, walls: &[Brush]) -> World {
    let leaf = |id| boxed(id, Vec3::new(0., -2., 1.), Vec3::new(48., 2., 108.));
    let base = [
        ("origin", "0 0 0"),
        ("model", "*1"),
        ("wait", "-1"),
        ("speed", "100"),
    ];
    let door = |class: &str, keys: &[(&str, &str)]| entity(class, &[&base[..], keys].concat());
    let mut world = World {
        brushes: std::iter::once(floor()).chain(walls.to_vec()).collect(),
        brush_models: vec![leaf(1), leaf(2)],
        ..Default::default()
    };
    let single = kind.strip_prefix("double ").unwrap_or(kind);
    world.entities = match single {
        "prop" => vec![entity(
            "prop_door_rotating",
            &[
                ("origin", "0 0 0"),
                ("returndelay", "-1"),
                ("speed", "100"),
                ("distance", "90"),
            ],
        )],
        "rotating" => vec![door("func_door_rotating", &[("distance", "90")])],
        // Slides across the frame in x, from beside it.
        "sliding" => vec![door("func_door", &[("movedir", "0 0 0"), ("lip", "-20")])],
        "lift" => {
            world.brush_models[0] = boxed(1, Vec3::new(-48., -48., 1.), Vec3::new(48., 48., 9.));
            vec![door(
                "func_movelinear",
                &[("movedir", "-90 0 0"), ("movedistance", "60")],
            )]
        }
        // Turns about x: the panel comes down on the floor in y.
        "tilting" => vec![door(
            "func_door_rotating",
            &[("distance", "80"), ("spawnflags", "64")],
        )],
        // A model hangs on the door.
        "panelled" => {
            world.brush_models[0].brushes.clear();
            let mut frame = door("func_door_rotating", &[("distance", "90")]);
            frame.properties.push(("targetname".into(), "frame".into()));
            let keys = [("origin", "0 0 0"), ("parentname", "frame"), ("solid", "6")];
            let size = (Vec3::new(0., -2., 1.), Vec3::new(48., 2., 108.));
            model("panel.mdl", "prop_dynamic", 1, Vec3::ZERO, size).place(&mut world);
            vec![frame, entity("prop_dynamic", &keys)]
        }
        "attached" => {
            // The door itself has no solid brush; what moves with it has.
            world.brush_models[0].brushes.clear();
            let mut frame = door("func_door_rotating", &[("distance", "90")]);
            frame.properties.push(("targetname".into(), "frame".into()));
            let keys = [
                ("origin", "0 0 0"),
                ("model", "*2"),
                ("parentname", "frame"),
            ];
            vec![frame, entity("func_brush", &keys)]
        }
        _ => unreachable!(),
    };
    if single != kind {
        second_leaf(&mut world, single);
    }
    if single == "prop" {
        let size = (Vec3::new(0., -2., 1.), Vec3::new(48., 2., 108.));
        model("door.mdl", "prop_door_rotating", 0, Vec3::ZERO, size).place(&mut world);
    }
    world
}

/// The other half of a door of the same name, across a frame x 0..96.
fn second_leaf(world: &mut World, single: &str) {
    let mut leaf = world.entities[0].clone();
    for (key, value) in &mut leaf.properties {
        *value = match (key.as_str(), single) {
            ("model", _) => "*2".into(),
            ("movedir", _) => "0 180 0".into(),
            ("origin", "sliding") => "48 0 0".into(),
            ("origin", _) => "96 0 0".into(),
            _ => continue,
        };
    }
    if single == "sliding" {
        // Shut in the middle, open at the sides.
        let first = &mut world.entities[0].properties;
        (first.iter_mut().filter(|(key, _)| key == "movedir"))
            .for_each(|(_, value)| *value = "0 180 0".into());
        (leaf
            .properties
            .iter_mut()
            .filter(|(key, _)| key == "movedir"))
        .for_each(|(_, value)| *value = "0 0 0".into());
    } else {
        leaf.properties.push(("angles".into(), "0 180 0".into()));
    }
    if single == "rotating" {
        // Both to the same side.
        leaf.properties.push(("spawnflags".into(), "2".into()));
    }
    world.entities.push(leaf);
    for leaf in &mut world.entities {
        leaf.properties.push(("targetname".into(), "pair".into()));
    }
    if single == "prop" {
        let size = (Vec3::new(0., -2., 1.), Vec3::new(48., 2., 108.));
        let mut leaf = model("door.mdl", "prop_door_rotating", 1, Vec3::X * 96., size);
        leaf.instance.angles = Vec3::new(0., 180., 0.);
        leaf.place(world);
    }
}

/// Opens and closes a door with the player at `feet`; the reason when he ends up inside
/// something, or the door neither arrives nor is held by him.
fn run_door(kind: &'static str, walls: &[Brush], feet: Vec3, input: Input) -> Result<(), String> {
    let mut game = Game::new(door_world(kind, walls), feet);
    if input.crouch {
        (game.player.crouched, game.player.eye_height) = (true, 28.);
    }
    let leaves = if kind.starts_with("double") { 2 } else { 1 };
    let in_the_frame = game.player_stuck();
    if in_the_frame {
        // He comes when it is open.
        game.player.feet = Vec3::new(-300., 0., 0.1);
        (0..leaves).for_each(|leaf| game.send(leaf, "Open"));
        (0..160).for_each(|_| game.tick());
        game.player.feet = feet;
        if game.player_stuck() {
            return Ok(());
        }
    }
    game.input = input;
    for (order, end) in [("Open", 1.), ("Close", 0.)] {
        if in_the_frame && order == "Open" {
            continue;
        }
        (0..leaves).for_each(|leaf| game.send(leaf, order));
        for tick in 0..160 {
            game.tick();
            if game.player_stuck() {
                let at = game.player.feet;
                return Err(format!(
                    "{kind} {order} from {feet}: inside at {at}, tick {tick}"
                ));
            }
        }
        let there = |s: &State| (s.fraction - end).abs() < 1e-4;
        let arrived = game.scene.states[..leaves].iter().all(there);
        let blocked = game.scene.pushers.blocked.values();
        let blocked = blocked.into_iter().any(|by| *by == Blocker::Player);
        // Nothing keeps him from giving way in an empty room.
        let room = walls.is_empty() && !matches!(kind, "tilting" | "lift") && leaves == 1;
        let still = input.forward == 0.;
        if arrived == blocked || room && still && !arrived {
            let share = game.scene.states[0].fraction;
            return Err(format!(
                "{kind} {order} from {feet}: at {share}, blocked {blocked}"
            ));
        }
    }
    Ok(())
}

#[test]
fn no_door_leaves_the_player_inside_it() {
    let far = 60.;
    let wall = |lo: Vec3, hi: Vec3| Brush::cuboid(lo, hi, 1);
    // Beside the hinge, across the way of the leaf on both sides, and a low ceiling.
    let rooms = [
        vec![],
        vec![
            wall(Vec3::new(-20., 6., 0.), Vec3::new(-8., 200., 128.)),
            wall(Vec3::new(-20., -200., 0.), Vec3::new(-8., -6., 128.)),
        ],
        vec![
            wall(Vec3::new(-200., far, 0.), Vec3::new(200., far + 8., 128.)),
            wall(Vec3::new(-200., -far - 8., 0.), Vec3::new(200., -far, 128.)),
        ],
        vec![wall(
            Vec3::new(-100., -100., 100.),
            Vec3::new(100., 100., 110.),
        )],
    ];
    let still = Input::default();
    let crouched = Input {
        crouch: true,
        ..still
    };
    // Into the doorway from both sides, without letting go.
    let walks = [90f32, -90.].map(|yaw| Input {
        forward: 1.,
        yaw: yaw.to_radians(),
        ..still
    });
    let mut failures = Vec::new();
    for kind in KINDS {
        for room in &rooms {
            for input in [still, crouched, walks[0], walks[1]] {
                for x in [-24., 0., 24., 48., 52., 72.] {
                    for y in [-42., -19., -1., 0., 19., 42.] {
                        let feet = Vec3::new(x, y, if kind == "lift" { 9.1 } else { 0.1 });
                        failures.extend(run_door(kind, room, feet, input).err());
                    }
                }
            }
        }
    }
    let of_kind = |kind| failures.iter().filter(move |f| f.starts_with(kind)).take(3);
    let first: Vec<_> = KINDS.into_iter().flat_map(of_kind).collect();
    assert!(failures.is_empty(), "{} runs: {first:#?}", failures.len());
}

/// A door with counters on its blocked outputs.
fn telling_door(class: &str, keys: &[(&str, &str)]) -> World {
    let kind = if class == "prop_door_rotating" {
        "prop"
    } else {
        "rotating"
    };
    let mut world = door_world(kind, &[]);
    let door = &mut world.entities[0].properties;
    door.retain(|(key, _)| !keys.iter().any(|(k, _)| k == key));
    door.extend(keys.iter().map(|(k, v)| ((*k).into(), (*v).into())));
    for name in [
        "BlockedOpening",
        "BlockedClosing",
        "UnblockedOpening",
        "UnblockedClosing",
    ] {
        let output = (format!("On{name}"), format!("{name},Add,1,0,-1"));
        world.entities[0].properties.push(output);
        world.entities.push(counter(name));
    }
    world
}

fn with_npc(mut world: World, at: Vec3) -> (World, usize) {
    let id = world.entities.len();
    let origin = format!("{} {} {}", at.x, at.y, at.z);
    world
        .entities
        .push(entity("npc_citizen", &[("origin", &origin)]));
    let size = (Vec3::new(-13., -13., 0.), Vec3::new(13., 13., 72.));
    model("citizen.mdl", "npc_citizen", id, at, size).place(&mut world);
    (world, id)
}

/// Against a wall behind the leaf's open side (-y).
fn pinned(world: &mut World) -> Vec3 {
    let wall = Brush::cuboid(Vec3::new(-200., -60., 0.), Vec3::new(200., -52., 128.), 1);
    world.brushes.push(wall);
    Vec3::new(20., -35., 0.1)
}

#[test]
fn a_prop_door_waits_for_the_player_and_goes_on_when_he_leaves() {
    let mut world = telling_door("prop_door_rotating", &[]);
    let feet = pinned(&mut world);
    let mut game = Game::new(world, feet);
    game.send(0, "Open");
    (0..200).for_each(|_| game.tick());
    let share = game.scene.states[0].fraction;
    assert!(share > 0.1 && share < 0.9, "it stops on the way: {share}");
    assert_eq!(game.scene.states[0].target, 1., "it does not turn back");
    assert_eq!(game.count("BlockedOpening"), 1., "once, not every tick");
    assert_eq!(game.count("UnblockedOpening"), 0.);
    assert!(
        game.scene.player_damage.is_empty(),
        "a prop door does not hurt"
    );
    game.player.feet = Vec3::new(-100., 100., 0.1);
    (0..100).for_each(|_| game.tick());
    assert!(game.scene.states[0].fraction > 0.99);
    assert_eq!(game.count("UnblockedOpening"), 1.);
}

#[test]
fn a_prop_door_turns_back_from_an_npc_without_room() {
    let mut world = telling_door("prop_door_rotating", &[]);
    let at = pinned(&mut world);
    let (world, npc) = with_npc(world, at);
    let mut game = Game::new(world, Vec3::new(-300., 0., 0.1));
    game.send(0, "Open");
    (0..200).for_each(|_| game.tick());
    let s = &game.scene.states[0];
    assert_eq!(
        (s.target, s.fraction.abs() < 1e-4),
        (0., true),
        "closed again"
    );
    assert_eq!(game.count("BlockedOpening"), 1.);
    assert!(game.scene.states[npc].origin.y > -40., "not in the wall");
}

#[test]
fn a_door_moves_an_npc_that_has_room() {
    for class in ["prop_door_rotating", "func_door_rotating"] {
        let (world, npc) = with_npc(telling_door(class, &[]), Vec3::new(24., -20., 0.1));
        let mut game = Game::new(world, Vec3::new(-300., 0., 0.1));
        let opens_to_the_npc = if class == "prop_door_rotating" {
            1.
        } else {
            -1.
        };
        game.scene.states[0].angle = opens_to_the_npc * game.scene.states[0].angle.abs();
        game.scene.states[0].angle *= if class == "prop_door_rotating" {
            -1.
        } else {
            1.
        };
        game.send(0, "Open");
        (0..100).for_each(|_| game.tick());
        assert!(game.scene.states[0].fraction > 0.99, "{class}");
        assert!(
            game.scene.states[npc].origin.x < 24.,
            "{class}: pushed along"
        );
        assert_eq!(game.count("BlockedOpening"), 0., "{class}");
    }
}

#[test]
fn a_brush_door_hurts_and_turns_back_unless_it_never_returns() {
    // (wait, forceclosed): (turns back, keeps pressing).
    for (wait, forced, turns_back) in [("1", "0", true), ("-1", "0", false), ("1", "1", false)] {
        let keys = [
            ("wait", wait),
            ("forceclosed", forced),
            ("dmg", "2"),
            ("spawnflags", "2"),
        ];
        let mut world = telling_door("func_door_rotating", &keys);
        let feet = pinned(&mut world);
        let mut game = Game::new(world, feet);
        game.send(0, "Open");
        let mut hits = 0;
        let mut turned = false;
        for _ in 0..60 {
            game.tick();
            hits += game.scene.player_damage.drain(..).count();
            turned |= game.scene.states[0].target == 0.;
        }
        assert_eq!(turned, turns_back, "wait {wait}, forceclosed {forced}");
        assert!(game.count("BlockedOpening") >= 1.);
        assert_eq!(hits > 5, !turns_back, "{hits} hits, wait {wait}");
        assert!(hits > 0);
    }
}

#[test]
fn a_door_that_closes_by_itself_waits_until_the_way_is_clear() {
    let world = telling_door("prop_door_rotating", &[("returndelay", "1")]);
    let mut game = Game::new(world, Vec3::new(24., 30., 0.1));
    game.send(0, "Open");
    (0..500).for_each(|_| game.tick());
    assert_eq!(
        game.scene.states[0].target, 1.,
        "somebody is in the doorway"
    );
    game.player.feet = Vec3::new(-100., 100., 0.1);
    (0..200).for_each(|_| game.tick());
    assert_eq!(game.scene.states[0].target, 0.);
    // The Close input does not look.
    let world = telling_door("prop_door_rotating", &[]);
    let mut game = Game::new(world, Vec3::new(24., 30., 0.1));
    game.send(0, "Open");
    (0..100).for_each(|_| game.tick());
    game.send(0, "Close");
    (0..2).for_each(|_| game.tick());
    assert_eq!(game.scene.states[0].target, 0.);
}

#[test]
fn using_a_door_that_closes_on_the_player_opens_it_and_uses_open_toward_him_without_room() {
    let mut game = Game::new(
        telling_door("prop_door_rotating", &[]),
        Vec3::new(24., 40., 0.1),
    );
    game.scene.use_entity_at(&game.world, 0, game.player.feet);
    (0..30).for_each(|_| game.tick());
    game.send(0, "Close");
    (0..10).for_each(|_| game.tick());
    assert_eq!(game.scene.states[0].target, 0.);
    game.scene.use_entity_at(&game.world, 0, game.player.feet);
    // To the side he is not on, through the frame if need be.
    (0..200).for_each(|_| game.tick());
    let s = &game.scene.states[0];
    let (share, blocked) = (s.fraction, &game.scene.pushers.blocked);
    let state = (s.target, s.angle, game.player.feet, blocked);
    assert!(share > 0.99, "{share}: {state:?}");

    // The door has X ahead of it, so the player ahead of it has it open to +y; an NPC there
    // makes it open the other way.
    let user = Vec3::new(40., -30., 0.1);
    let (world, _) = with_npc(
        telling_door("prop_door_rotating", &[]),
        Vec3::new(24., 30., 0.1),
    );
    for (world, side) in [(telling_door("prop_door_rotating", &[]), 1.), (world, -1.)] {
        let mut game = Game::new(world, user);
        game.scene.use_entity_at(&game.world, 0, user);
        (0..3).for_each(|_| game.tick());
        assert_eq!(game.scene.states[0].angle.signum(), side);
    }
}

#[test]
fn a_pinned_prop_stops_a_door_and_a_loose_one_does_not() {
    for (pinned_by_wall, arrives) in [(false, true), (true, false)] {
        let mut world = telling_door("func_door_rotating", &[("spawnflags", "2")]);
        if pinned_by_wall {
            // In a corner on both sides: it cannot slide out.
            pinned(&mut world);
            for x in [2., 42.] {
                let (low, high) = (Vec3::new(x, -60., 0.), Vec3::new(x + 4., -8., 128.));
                world.brushes.push(Brush::cuboid(low, high, 1));
            }
        }
        let id = world.entities.len();
        let at = Vec3::new(24., -30., 16.1);
        world
            .entities
            .push(entity("prop_physics", &[("origin", "24 -30 16.1")]));
        let size = (Vec3::splat(-16.), Vec3::splat(16.));
        model("crate.mdl", "prop_physics", id, at, size).place(&mut world);
        let mut game = Game::new(world, Vec3::new(-300., 0., 0.1));
        game.send(0, "Open");
        (0..300).for_each(|_| game.tick());
        let share = game.scene.states[0].fraction;
        assert_eq!(share > 0.99, arrives, "pinned {pinned_by_wall}: {share}");
        assert_eq!(game.count("BlockedOpening") > 0., !arrives);
    }
}

/// The debris of `ep1_citadel_00` and the wreck below its edge.
#[test]
fn a_fast_mover_takes_the_prop_it_hits_along_and_a_slow_one_lets_it_fall_behind() {
    let fall_after = |speed: &str| {
        let mut world = World::default();
        let keys = [
            ("origin", "0 0 9000"),
            ("movedir", "90 0 0"),
            ("speed", speed),
        ];
        let mut mover = entity("func_movelinear", &keys);
        for (key, value) in [("movedistance", "9000"), ("model", "*1")] {
            mover.properties.push((key.into(), value.into()));
        }
        world.entities.push(mover);
        let (low, high) = (Vec3::new(-128., -128., -64.), Vec3::new(128., 128., 64.));
        world.brush_models.push(boxed(1, low, high));
        // Its middle is outside of the edge: the shortest way out is sideways.
        let at = Vec3::new(140., 0., 8900.);
        let keys = [("origin", "140 0 8900"), ("spawnflags", "4")];
        world.entities.push(entity("prop_physics", &keys));
        let size = (Vec3::splat(-16.), Vec3::splat(16.));
        model("wreck.mdl", "prop_physics", 1, at, size).place(&mut world);
        let mut game = Game::new(world, Vec3::new(-3000., 0., 0.1));
        game.send(0, "Open");
        (0..20).for_each(|_| game.tick());
        let wreck = game.physics.entity_pose(1).expect("the wreck").0;
        (8900. - wreck.z, wreck.x)
    };
    let (fell, x) = fall_after("2850");
    assert!(fell > 600. && x < 160., "fell {fell}, at x {x}");
    let (fell, _) = fall_after("100");
    assert!(fell < 60., "fell {fell}");
}

/// A rig with a door's two handle animations; the door starts at the event of the first.
fn handle_rig() -> modkit_core::animation::Rig {
    use modkit_core::animation::{Clip, ClipEvent, Rig, Sequence};
    let clip = |events| Clip {
        events,
        fps: 30.,
        looping: false,
        frames: vec![Vec::new(); 13],
        layer: Default::default(),
    };
    let opens = ClipEvent {
        cycle: 0.667,
        id: 1,
        flags: 0,
        name: String::new(),
        options: String::new(),
    };
    let clips = [("open", clip(vec![opens])), ("locked", clip(Vec::new()))];
    Rig {
        clips: clips.map(|(name, clip)| (name.to_owned(), clip)).into(),
        sequences: vec![
            Sequence::new("open", "ACT_DOOR_OPEN", 1, 0),
            Sequence::new("locked", "ACT_DOOR_LOCKED", 1, 1),
        ],
        ..Default::default()
    }
}

#[test]
fn using_a_door_turns_its_handle_before_it_opens() {
    let game = |locked: &str| {
        let mut world = telling_door("prop_door_rotating", &[("locked", locked)]);
        let output = ("OnLockedUse".into(), "BlockedOpening,Add,5,0,-1".into());
        world.entities[0].properties.push(output);
        let key = world.model_instances[0].asset_key();
        world.rigs.insert(key, handle_rig());
        Game::new(world, Vec3::new(-300., 0., 0.1))
    };
    let mut open = game("0");
    open.scene.use_entity_at(&open.world, 0, Vec3::ZERO);
    let turned = open.scene.states[0].animation.clone();
    let ticks = (0..60).take_while(|_| {
        open.tick();
        open.scene.states[0].target == 0.
    });
    // 0.667 of 12 frames at 30 a second: 0.267 s, seen by the third think of 0.1 s.
    let waited = ticks.count();
    assert_eq!(
        (turned.as_str(), (20..=22).contains(&waited)),
        ("open", true),
        "{waited}"
    );

    let mut locked = game("1");
    locked.scene.use_entity_at(&locked.world, 0, Vec3::ZERO);
    (0..40).for_each(|_| locked.tick());
    let s = &locked.scene.states[0];
    assert_eq!((s.animation.as_str(), s.target), ("locked", 0.));
    assert_eq!(locked.count("BlockedOpening"), 5., "OnLockedUse");

    // The map's own Open does not touch the handle.
    let mut sent = game("0");
    sent.send(0, "Open");
    (0..2).for_each(|_| sent.tick());
    let s = &sent.scene.states[0];
    assert!(s.target == 1. && s.animation != "open");
}

#[test]
fn a_passable_door_is_not_solid() {
    let world = telling_door("func_door_rotating", &[("spawnflags", "8")]);
    assert!(!Scene::new(&world).states[0].collides());
}

#[test]
fn a_locker_door_passes_the_player_and_pushes_an_npc() {
    let world = telling_door("func_door_rotating", &[("spawnflags", "6")]);
    let at = Vec3::new(24., -20., 0.1);
    let (world, npc) = with_npc(world, at);
    let mut game = Game::new(world, Vec3::new(24., 0., 0.1));
    let start = game.player.feet;
    game.send(0, "Open");
    (0..100).for_each(|_| game.tick());
    assert!(game.scene.states[0].fraction > 0.99);
    assert!(game.player.feet.truncate().distance(start.truncate()) < 0.1);
    assert!(game.scene.states[npc].origin.x < 24., "pushed along");
}

#[test]
fn two_leaves_that_meet_on_the_player_both_turn_back() {
    let mut world = door_world("double sliding", &[]);
    for door in &mut world.entities {
        (door.properties.iter_mut().filter(|(key, _)| key == "wait"))
            .for_each(|(_, value)| *value = "2".into());
        door.properties.push(("dmg".into(), "1".into()));
    }
    let mut game = Game::new(world, Vec3::new(48., -60., 0.1));
    (0..2).for_each(|leaf| game.send(leaf, "Open"));
    (0..100).for_each(|_| game.tick());
    game.player.feet = Vec3::new(48., 0., 0.1);
    (0..2).for_each(|leaf| game.send(leaf, "Close"));
    let mut hits = 0;
    let turned = (0..100).any(|_| {
        game.tick();
        hits += game.scene.player_damage.drain(..).count();
        hits > 0
    });
    assert!(turned, "they meet him");
    (0..30).for_each(|_| game.tick());
    let targets = [0, 1].map(|leaf| game.scene.states[leaf].target);
    assert_eq!((hits, targets), (1, [1., 1.]));
    assert!(game.scene.states[..2].iter().all(|s| s.fraction > 0.5));
    assert!(game.scene.player_damage.is_empty());
}

#[test]
fn the_door_with_a_slavename_is_the_master() {
    // (names, slavenames) of two leaves, and the master.
    for (names, slaves, master) in [
        (["a", "b"], ["b", ""], 0),
        (["b", "a"], ["", "b"], 1),
        (["a", "b"], ["b", "a"], 0),
        (["a", "a"], ["", ""], 0),
    ] {
        let mut world = door_world("double prop", &[]);
        for (leaf, door) in world.entities.iter_mut().enumerate() {
            door.properties.retain(|(key, _)| key != "targetname");
            let keys = [("targetname", names[leaf]), ("slavename", slaves[leaf])];
            (door.properties).extend(keys.map(|(k, v)| (k.to_owned(), v.to_owned())));
        }
        for used in [0, 1] {
            let mut game = Game::new(world.clone(), Vec3::new(-300., 0., 0.1));
            assert_eq!(game.scene.door_master(&game.world, used), master);
            game.scene.use_entity_at(&game.world, used, Vec3::ZERO);
            (0..100).for_each(|_| game.tick());
            let open = game.scene.states[..2].iter().all(|s| s.fraction > 0.99);
            assert!(open, "{names:?} {slaves:?}, use of {used}");
        }
    }
}

#[test]
fn an_npc_leaves_a_closing_door_alone_and_a_used_door_opened_by_the_map_stays_open() {
    let mut game = Game::new(
        telling_door("prop_door_rotating", &[]),
        Vec3::new(-300., 0., 0.1),
    );
    game.send(0, "Open");
    (0..100).for_each(|_| game.tick());
    game.send(0, "Close");
    (0..10).for_each(|_| game.tick());
    game.scene.npc_open_door(&game.world, 0, (9, Vec3::ZERO));
    (0..3).for_each(|_| game.tick());
    assert_eq!(game.scene.states[0].target, 0.);

    let mut world = telling_door("prop_door_rotating", &[]);
    let key = world.model_instances[0].asset_key();
    world.rigs.insert(key, handle_rig());
    let mut game = Game::new(world, Vec3::new(-300., 0., 0.1));
    game.scene.use_entity_at(&game.world, 0, Vec3::ZERO);
    game.send(0, "Open");
    (0..100).for_each(|_| game.tick());
    assert!(game.scene.states[0].fraction > 0.99);
}

#[test]
fn a_prop_the_map_lets_through_never_stops_a_door() {
    let mut world = telling_door("func_door_rotating", &[("spawnflags", "2")]);
    pinned(&mut world);
    for x in [2., 42.] {
        let (low, high) = (Vec3::new(x, -60., 0.), Vec3::new(x + 4., -8., 128.));
        world.brushes.push(Brush::cuboid(low, high, 1));
    }
    let id = world.entities.len();
    world
        .entities
        .push(entity("prop_physics", &[("origin", "24 -30 16.1")]));
    let size = (Vec3::splat(-16.), Vec3::splat(16.));
    let at = Vec3::new(24., -30., 16.1);
    model("crate.mdl", "prop_physics", id, at, size).place(&mut world);
    let mut game = Game::new(world, Vec3::new(-300., 0., 0.1));
    game.physics.set_pair_passes(0, id, true);
    game.scene.spare(0, id);
    game.send(0, "Open");
    (0..400).for_each(|_| game.tick());
    assert!(game.scene.states[0].fraction > 0.99);
    assert!(
        game.physics.pair_passes(0, id),
        "the map's pair outlasts the 4 s"
    );
}

#[test]
fn a_body_inside_another_is_not_pushed_through_a_wall() {
    let mut world = telling_door("func_door_rotating", &[("spawnflags", "2"), ("wait", "-1")]);
    let at = pinned(&mut world);
    let (world, first) = with_npc(world, at);
    let (world, second) = with_npc(world, at + Vec3::X * 5.);
    let mut game = Game::new(world, Vec3::new(-300., 0., 0.1));
    game.send(0, "Open");
    (0..200).for_each(|_| game.tick());
    for npc in [first, second] {
        let y = game.scene.states[npc].origin.y;
        assert!(y > -40., "in or behind the wall: {y}");
    }
}

#[test]
fn a_part_whose_pieces_were_not_read_stays_solid() {
    let mut world = door_world("panelled", &[]);
    world.model_collision.clear();
    let game = Game::new(world, Vec3::new(24., 0., 0.1));
    assert!(game.player_stuck());
}
