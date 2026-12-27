use super::*;
use crate::entities::Scene;
use crate::gameplay::Inventory;
use modkit_core::{Brush, BrushModel, PhysicsSolid, Plane};

mod machines;
mod owned;

pub(in crate::physics) fn entity(keys: &[(&str, &str)]) -> Entity {
    let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
    Entity {
        properties: keys.iter().map(own).collect(),
    }
}

/// A cube of 12 units around the entity's origin.
fn cube(id: usize) -> BrushModel {
    let side = |normal: Vec3| Plane {
        normal,
        distance: 6.,
    };
    BrushModel {
        id,
        surfaces: Vec::new(),
        brushes: vec![Brush {
            planes: (Vec3::AXES.iter())
                .flat_map(|n| [side(*n), side(-*n)])
                .collect(),
            contents: 1,
        }],
        mins: Vec3::splat(-6.),
        maxs: Vec3::splat(6.),
    }
}

/// A map without a floor and without air: entity 0 is the box "load" of 10 kg at height 100,
/// entity 1 the box "other" of 10 kg 40 units beside it, entity 2 the device "device", entity 3
/// hears its output (Enable on "seen"), the rest is the test's.
pub(in crate::physics) struct Map {
    pub world: World,
    pub scene: Scene,
    pub physics: Physics,
    inventory: Inventory,
}

impl Map {
    pub fn new(device: &[(&str, &str)]) -> Self {
        Self::with(device, &[])
    }

    pub fn with(device: &[(&str, &str)], more: &[&[(&str, &str)]]) -> Self {
        let mut keys = vec![("targetname", "device"), ("OnBreak", "seen,Enable,,0,-1")];
        keys.extend_from_slice(device);
        let object = |name: &str, model: &str, origin: &str| {
            entity(&[
                ("classname", "func_physbox"),
                ("targetname", name),
                ("model", model),
                ("origin", origin),
            ])
        };
        let mut world = World {
            entities: vec![
                object("load", "*1", "0 0 100"),
                object("other", "*2", "40 0 100"),
                entity(&keys),
                entity(&[
                    ("classname", "func_brush"),
                    ("targetname", "seen"),
                    ("StartDisabled", "1"),
                ]),
            ],
            brush_models: (1..=4).map(cube).collect(),
            ..Default::default()
        };
        world.entities.extend(more.iter().map(|keys| entity(keys)));
        for id in 1..=4 {
            let solid = PhysicsSolid {
                mass: 10.,
                surfaceprop: "metal".into(),
                damping: 0.,
                rotdamping: 0.,
                ..Default::default()
            };
            world.brush_model_physics.insert(id, solid);
        }
        let (scene, mut physics) = (Scene::new(&world), Physics::new(&world));
        physics.air_density = 0.;
        Self {
            world,
            scene,
            physics,
            inventory: Inventory::default(),
        }
    }

    pub fn run(&mut self, ticks: usize) {
        for _ in 0..ticks {
            let (scene, physics) = (&mut self.scene, &mut self.physics);
            scene.follow_objects(physics);
            scene.tick(&self.world, Vec3::new(0., 0., -5000.), TICK);
            let weapons = Default::default();
            (self.inventory).carry_out_orders(&weapons, &self.world, scene, physics);
            for (id, state) in scene.states.iter().enumerate() {
                physics.set_entity(id, state.origin, state.rotation, state.collides());
            }
            physics.refresh_entity_queries();
            physics.tick(TICK);
        }
    }

    pub fn at(&self, id: usize) -> Vec3 {
        self.physics.entity_pose(id).unwrap().0
    }

    pub fn body(&mut self, id: usize) -> &mut RigidBody {
        let body = self.physics.object_body(id).unwrap();
        &mut self.physics.bodies[body]
    }

    /// Whether the device's output came.
    pub fn told(&self) -> bool {
        self.scene.states[3].enabled
    }
}

const SOCKET: [(&str, &str); 3] = [
    ("classname", "phys_ballsocket"),
    ("attach1", "load"),
    ("origin", "0 0 100"),
];

#[test]
fn break_frees_the_load_with_its_sound_and_output() {
    let mut keys = SOCKET.to_vec();
    keys.push(("breaksound", "Wood.Break"));
    let mut map = Map::new(&keys);
    assert_eq!(map.physics.constraint_errors, Vec::<String>::new());
    map.run(60);
    assert!((map.at(0).z - 100.).abs() < 0.5, "{}", map.at(0));
    assert!(map.at(1).z < 0., "the free box fell");
    map.scene.send(2, "Break", "");
    map.run(4);
    assert!(map.told());
    assert!(map.scene.states[2].killed, "it is gone");
    let sound = map.scene.sounds.iter().find(|s| s.name == "Wood.Break");
    assert!(sound.unwrap().origin.unwrap().distance(Vec3::Z * 100.) < 2.);
    map.run(60);
    assert!(map.at(0).z < 0., "{}", map.at(0));
}

#[test]
fn turn_off_lets_go_and_turn_on_holds_again() {
    let mut keys = SOCKET.to_vec();
    // SF_CONSTRAINT_START_INACTIVE.
    keys.push(("spawnflags", "4"));
    let mut map = Map::new(&keys);
    map.run(5);
    let fallen = map.at(0).z;
    assert!(fallen < 99.9, "it starts off: {fallen}");
    map.scene.send(2, "TurnOn", "");
    map.run(100);
    assert!((map.at(0).z - 100.).abs() < 0.5, "{}", map.at(0));
    map.scene.send(2, "TurnOff", "");
    map.run(40);
    assert!(map.at(0).z < 50., "{}", map.at(0));
    assert!(!map.told() && !map.scene.states[2].killed);
}

#[test]
fn a_constraint_that_connects_late_holds_things_as_they_stand_then() {
    let mut keys = SOCKET.to_vec();
    // SF_CONSTRAINT_NO_CONNECT_UNTIL_ACTIVATED.
    keys.push(("spawnflags", "16"));
    let mut map = Map::new(&keys);
    assert_eq!(map.physics.constraints, 0);
    map.run(10);
    let fallen = map.at(0).z;
    map.scene.send(2, "TurnOn", "");
    map.run(60);
    let held = map.at(0).z;
    assert!(held <= fallen && held > fallen - 6., "{fallen} {held}");
}

#[test]
fn kill_lets_go_without_an_output() {
    let mut map = Map::new(&SOCKET);
    map.run(20);
    map.scene.send(2, "Kill", "");
    map.run(40);
    assert!(map.at(0).z < 50. && !map.told());
}

/// Retail compares the root of the mass times the speed a step takes from it (3.162 x 0.2286) with
/// the pounds as kg meters: 10 kg break up to 62.7 pounds.
#[test]
fn a_constraint_breaks_when_its_load_is_over_its_limit() {
    for (limit, holds) in [("70", true), ("55", false)] {
        let mut keys = SOCKET.to_vec();
        keys.push(("forcelimit", limit));
        let mut map = Map::new(&keys);
        map.run(40);
        assert_eq!(!map.told(), holds, "{limit} pounds");
        assert_eq!(map.at(0).z > 99., holds, "{limit} pounds: {}", map.at(0));
    }
}

/// A box that hangs still beside the joint is not turned by it, whatever its weight: a sign on a
/// post of d2_coast_04 stays there. A blow that spins it with 10 or 30 radians/s takes 1.5 or 4.6
/// kg m^2/s to stop; 330 pounds as kg degrees are 2.6.
#[test]
fn a_constraint_breaks_when_a_blow_turns_its_load_over_its_limit() {
    for (limit, blow, holds) in [("30", 0., true), ("330", 10., true), ("330", 30., false)] {
        let mut map = Map::new(&[
            ("classname", "phys_constraint"),
            ("attach1", "load"),
            ("origin", "40 0 100"),
            ("torquelimit", limit),
        ]);
        map.run(40);
        assert!(!map.told(), "{limit} at rest");
        map.body(0).set_angvel(Vec3::X * blow, true);
        map.run(4);
        assert_eq!(!map.told(), holds, "{limit} {blow}");
    }
}

/// The blow of a crowbar: the speed it gives the box times the root of its mass counts.
#[test]
fn a_constraint_breaks_under_a_blow() {
    for (speed, holds) in [(0.2, true), (1., false)] {
        let mut keys = SOCKET.to_vec();
        // 0.8 kg m/s.
        keys.push(("forcelimit", "70"));
        let mut map = Map::new(&keys);
        map.run(10);
        map.body(0).set_linvel(Vec3::X * speed, true);
        map.run(4);
        assert_eq!(!map.told(), holds, "{speed} m/s");
    }
}

#[test]
fn an_object_that_is_removed_frees_the_other() {
    let mut map = Map::new(&[
        ("classname", "phys_constraint"),
        ("attach1", "load"),
        ("attach2", "other"),
        ("origin", "20 0 100"),
    ]);
    map.run(20);
    let apart = map.at(1) - map.at(0);
    assert!(apart.distance(Vec3::X * 40.) < 0.5, "{apart}");
    map.scene.send(0, "Kill", "");
    map.run(20);
    let (gone, free) = (map.at(0).z, map.at(1).z);
    map.run(20);
    assert_eq!(map.at(0).z, gone);
    assert!(map.at(1).z < free - 20.);
}

#[test]
fn a_slide_moves_its_load_along_the_axis_and_stops_at_the_ends() {
    let mut map = Map::new(&[
        ("classname", "phys_slideconstraint"),
        ("attach2", "load"),
        ("origin", "0 0 100"),
        ("slideaxis", "0 0 70"),
        // SF_SLIDE_LIMIT_ENDS.
        ("spawnflags", "2"),
    ]);
    map.run(200);
    let at = map.at(0);
    assert!(at.distance(Vec3::Z * 70.) < 0.5, "{at}");
    map.body(0).set_linvel(Vec3::new(3., 3., 0.), true);
    map.run(20);
    assert!(map.at(0).truncate().length() < 0.2, "{}", map.at(0));
}

/// 10 kg press with 6000 kg in/s^2 on a slide straight down: more friction than that holds them.
#[test]
fn slide_friction_holds_what_is_lighter() {
    for (friction, stays) in [("10000", true), ("3000", false)] {
        let mut map = Map::new(&[
            ("classname", "phys_slideconstraint"),
            ("attach1", "load"),
            ("origin", "0 0 100"),
            ("slideaxis", "0 0 70"),
            ("slidefriction", friction),
        ]);
        map.run(100);
        let fell = 100. - map.at(0).z;
        assert_eq!(fell < 2., stays, "{friction}: {fell}");
    }
}

/// d1_town_01's trap: the ballast goes up its rail at the speed the map gives it.
#[test]
fn a_slide_takes_a_speed() {
    let mut map = Map::new(&[
        ("classname", "phys_slideconstraint"),
        ("attach2", "load"),
        ("origin", "0 0 100"),
        ("slideaxis", "0 0 200"),
        ("systemloadscale", "3"),
    ]);
    map.scene.send(2, "SetVelocity", "50");
    map.run(5);
    let from = map.at(0).z;
    map.run(100);
    let speed = (map.at(0).z - from) / 1.5;
    assert!((speed - 50.).abs() < 3., "{speed}");
}

/// d1_canals_05's puzzle: the box hangs on a rope that is shorter than where it stands once the
/// map turns it on.
#[test]
fn a_rope_pulls_its_load_up_to_its_length() {
    for keys in [
        [
            ("attach2", "load"),
            ("origin", "0 0 200"),
            ("attachpoint", "0 0 100"),
        ],
        [
            ("attach1", "load"),
            ("origin", "0 0 100"),
            ("attachpoint", "0 0 200"),
        ],
    ] {
        let mut all = keys.to_vec();
        all.extend([
            ("classname", "phys_lengthconstraint"),
            ("spawnflags", "4"),
            ("addlength", "-32"),
        ]);
        let mut map = Map::new(&all);
        map.run(1);
        map.scene.send(2, "TurnOn", "");
        map.run(300);
        assert!((map.at(0).z - 132.).abs() < 2., "{}", map.at(0));
    }
}

/// d1_canals_05's dock gate: a box fixed to a func_movelinear goes with it until the map breaks
/// the constraint.
#[test]
fn a_box_fixed_to_a_gate_goes_up_with_it() {
    let gate: &[(&str, &str)] = &[
        ("classname", "func_movelinear"),
        ("targetname", "gate"),
        ("model", "*3"),
        ("origin", "0 0 130"),
        ("movedir", "-90 0 0"),
        ("movedistance", "60"),
        ("speed", "30"),
    ];
    let keys = [
        ("classname", "phys_constraint"),
        ("attach1", "gate"),
        ("attach2", "load"),
        ("origin", "0 0 115"),
        ("spawnflags", "1"),
    ];
    let mut map = Map::with(&keys, &[gate]);
    map.run(30);
    assert!((map.at(0).z - 100.).abs() < 0.5, "{}", map.at(0));
    map.scene.send(4, "Open", "");
    map.run(200);
    assert!((map.scene.states[4].origin.z - 190.).abs() < 0.1);
    assert!((map.at(0).z - 160.).abs() < 1., "{}", map.at(0));
    map.scene.send(2, "Break", "");
    map.run(60);
    assert!(map.at(0).z < 100., "{}", map.at(0));
}

/// PhysTeleportConstrainedEntity: a train that is put on its track takes along what hangs on it.
#[test]
fn what_hangs_on_a_mover_goes_with_its_teleport() {
    let train: &[(&str, &str)] = &[
        ("classname", "func_brush"),
        ("targetname", "train"),
        ("model", "*3"),
        ("origin", "0 0 130"),
    ];
    let keys = [
        ("classname", "phys_ballsocket"),
        ("attach1", "load"),
        ("attach2", "train"),
        ("origin", "0 0 115"),
    ];
    let mut map = Map::with(&keys, &[train]);
    map.run(10);
    map.scene.states[4].origin = Vec3::new(500., 0., 430.);
    map.run(1);
    let at = map.at(0);
    assert!(at.distance(Vec3::new(500., 0., 400.)) < 1., "{at}");
    assert!(map.body(0).linvel().length() < 1.);
}

/// A constraint in a point_template is made when the template spawns.
#[test]
fn a_template_keeps_its_constraint_back() {
    let template: &[(&str, &str)] = &[("classname", "point_template"), ("Template01", "device")];
    let mut map = Map::with(&SOCKET, &[template]);
    map.run(10);
    let fallen = map.at(0).z;
    assert!(fallen < 99., "{fallen}");
    map.scene.send(4, "ForceSpawn", "");
    map.run(60);
    let held = map.at(0).z;
    assert!(held <= fallen && held > fallen - 6., "{fallen} {held}");
}

/// d1_canals_06's gear: its hinge is made while its motion is off, and holds it when the map sets
/// it moving.
#[test]
fn a_box_whose_motion_starts_later_stays_on_its_hinge() {
    let held: &[(&str, &str)] = &[
        ("classname", "func_physbox"),
        ("targetname", "gear"),
        ("model", "*3"),
        ("origin", "0 100 100"),
        // SF_PHYSBOX_MOTIONDISABLED.
        ("spawnflags", "32768"),
    ];
    let keys = [
        ("classname", "phys_hinge"),
        ("attach1", "gear"),
        ("origin", "0 80 100"),
        ("hingeaxis", "0 100 100"),
    ];
    let mut map = Map::with(&keys, &[held]);
    map.run(10);
    map.scene.send(4, "EnableMotion", "");
    map.run(2);
    map.body(4).set_angvel(Vec3::Y * 5., true);
    map.run(100);
    let at = map.at(4);
    assert!(at.distance(Vec3::new(0., 100., 100.)) < 0.5, "{at}");
    assert!((map.body(4).angvel().y - 5.).abs() < 0.2);
}

/// d1_canals_06's gear carries props of its own, which are solid and stand inside it: they turn
/// with it and do not touch it.
#[test]
fn what_hangs_on_an_object_does_not_touch_it() {
    let wheel: &[(&str, &str)] = &[
        ("classname", "func_brush"),
        ("model", "*3"),
        ("origin", "0 2 100"),
        ("parentname", "load"),
    ];
    let mut map = Map::with(&[("classname", "phys_hinge")], &[wheel]);
    map.body(0).set_angvel(Vec3::Z * 5., true);
    map.run(60);
    let (spin, at) = (map.body(0).angvel(), map.at(0));
    assert!(spin.distance(Vec3::Z * 5.) < 0.1, "{spin}");
    assert!(at.truncate().length() < 0.1, "{at}");
    // It hangs on: a quarter turn further it stands on another side.
    let beside = (map.scene.states[4].origin - at).truncate();
    assert!(
        (beside.length() - 2.).abs() < 0.2 && beside.y < 1.9,
        "{beside}"
    );
}

/// d2_coast_04's road signs: the constraint at the foot of the post bears less than the sign
/// weighs, which nobody notices until something wakes the sleeping sign.
#[test]
fn an_overloaded_constraint_holds_what_sleeps() {
    let sign: &[(&str, &str)] = &[
        ("classname", "func_physbox"),
        ("targetname", "sign"),
        ("model", "*3"),
        ("origin", "0 100 100"),
        // SF_PHYSBOX_ASLEEP.
        ("spawnflags", "4096"),
    ];
    let keys = [
        ("classname", "phys_constraint"),
        ("attach1", "sign"),
        ("origin", "0 100 90"),
        ("forcelimit", "30"),
    ];
    let mut map = Map::with(&keys, &[sign]);
    for tick in 0..60 {
        map.run(1);
        let (told, sleeps) = (map.told(), map.body(4).is_sleeping());
        assert!(!told && sleeps, "{tick}: told {told}, sleeps {sleeps}");
    }
    map.scene.send(4, "Wake", "");
    map.run(5);
    assert!(map.told());
}

/// The gate over the pit of ep1_citadel_00: a box on two ball sockets, whose edge turns inside a
/// bracket of the world.
fn gate(bracket: &str) -> Map {
    let socket: &[(&str, &str)] = &[
        ("classname", "phys_ballsocket"),
        ("targetname", "far"),
        ("attach1", "load"),
        ("origin", "-6 6 106"),
    ];
    let world: &[(&str, &str)] = &[
        ("classname", "func_brush"),
        ("model", "*3"),
        ("origin", bracket),
    ];
    let near = [
        ("classname", "phys_ballsocket"),
        ("attach1", "load"),
        ("origin", "-6 -6 106"),
    ];
    Map::with(&near, &[socket, world])
}

#[test]
fn a_box_on_two_ball_sockets_turns_inside_what_holds_it() {
    let mut map = gate("-9 0 109");
    let body = map.physics.dynamic[&0];
    let (at, along) = map.physics.world_sides.hung[&body];
    assert!(along.y.abs() > 0.999, "{along}");
    let off = at / SCALE - Vec3::new(-6., 0., 106.);
    assert!(off.reject_from(Vec3::Y).length() < 0.01, "{off}");
    let lowest = (0..60).fold(100f32, |low, _| {
        map.run(1);
        low.min(map.at(0).z)
    });
    // Down on its arm of 8.49 units, and not torn off the sockets by the bracket.
    assert!((lowest - 97.51).abs() < 0.3, "it fell to {lowest}");
    map.scene.send(4, "Break", "");
    map.run(3);
    assert!(map.physics.world_sides.hung.is_empty());
}

/// The same gate, pulled up against its sockets: let go, it moves on as it moved, not as the hold
/// told it to.
#[test]
fn a_hinged_body_is_let_go_at_the_speed_it_had() {
    let mut map = gate("0 0 -500");
    let mut hold = crate::grab::GrabController::attach(&mut map.physics, 0, Vec3::X, true, None)
        .expect("a load");
    let (eye, feet) = (Vec3::new(-60., 0., 300.), Vec3::new(-60., 0., 236.));
    for _ in 0..60 {
        hold.update(&mut map.physics, eye, Vec3::X, feet, false, 1e6);
        map.run(1);
    }
    hold.update(&mut map.physics, eye, Vec3::X, feet, false, 1e6);
    let told = map.body(0).linvel().length() / SCALE;
    hold.detach(&mut map.physics, false);
    let left = map.body(0).linvel().length() / SCALE;
    assert!(told > 200. && left < 20., "told {told}, let go at {left}");
}
