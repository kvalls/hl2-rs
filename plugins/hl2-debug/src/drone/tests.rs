use super::survey::Kinds;
use super::*;

/// Where a drone hovers in the open.
fn open(player: Pose, index: usize) -> Pose {
    player.beside(index, &|_, length| length)
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

fn order_of(line: &str) -> Order {
    match parse(&words(line)) {
        Ok(Command::Order(name, order)) if name == "claude" => order,
        other => panic!("{line}: {other:?}"),
    }
}

#[test]
fn a_name_gives_the_colour_unless_an_agent_is_named() {
    let spawned = |line: &str| match parse(&words(line)) {
        Ok(Command::Spawn { name, theme, at }) => (name, theme, at),
        other => panic!("{line}: {other:?}"),
    };
    assert_eq!(
        spawned("spawn Claude"),
        ("claude".into(), Theme::Claude, None)
    );
    assert_eq!(spawned("spawn agy-2").1, Theme::Agy);
    assert_eq!(spawned("spawn antigravity").1, Theme::Agy);
    assert_eq!(
        spawned("spawn scout codex 1 -2 3.5"),
        ("scout".into(), Theme::Codex, Some([1., -2., 3.5]))
    );
    assert_eq!(spawned("spawn opencode 1 2 3").1, Theme::Opencode);
    for wrong in [
        "spawn scout",
        "spawn scout gpt",
        "spawn claude 1 2",
        "spawn claude 1 2 nan",
        "spawn all claude",
        "spawn cl;aude claude",
        "spawn",
        "dance claude",
    ] {
        assert!(parse(&words(wrong)).is_err(), "{wrong}");
    }
}

#[test]
fn every_order_reads_its_arguments_and_refuses_others() {
    let to = [1., 2., 3.];
    assert_eq!(order_of("go claude 1 2 3"), Order::Go { to, angles: None });
    let angles = Some([10., -90.]);
    assert_eq!(order_of("go claude 1 2 3 10 -90"), Order::Go { to, angles });
    assert_eq!(order_of("turn claude 10 -90"), Order::Turn([10., -90.]));
    assert_eq!(order_of("map claude"), Order::Map(RADIUS));
    assert_eq!(order_of("npc claude 90"), Order::Npc(90.));
    let Order::Geometry(256., kinds) = order_of("geometry claude 256 props decals") else {
        panic!("geometry");
    };
    assert!(kinds.props && kinds.decals && !kinds.brushes && !kinds.colliders);
    assert_eq!(
        order_of("geometry claude"),
        Order::Geometry(RADIUS, Kinds::named(&[]).unwrap())
    );
    let (quality, force) = (Quality::Low, false);
    assert_eq!(
        order_of("picture claude"),
        Order::Picture { quality, force }
    );
    let (quality, force) = (Quality::Full, true);
    assert_eq!(
        order_of("picture claude force full"),
        Order::Picture { quality, force }
    );
    for wrong in [
        "go claude 1 2",
        "go claude 1 2 3 4",
        "look claude",
        "map claude -5",
        "geometry claude walls",
        "picture claude huge",
        "follow claude me",
        "spawn player claude",
        "pos",
    ] {
        assert!(parse(&words(wrong)).is_err(), "{wrong}");
    }
    assert_eq!(parse(&[]), Ok(Command::List));
    assert_eq!(parse(&words("list")), Ok(Command::List));
    assert_eq!(parse(&words("remove all")), Ok(Command::RemoveAll));
    assert_eq!(parse(&words("watch off")), Ok(Command::WatchOff));
}

#[test]
fn a_command_survives_the_way_to_the_game() {
    let command = parse(&words("geometry claude 64 brushes")).unwrap();
    let sent = serde_json::to_value(Request::Drone(command.clone())).unwrap();
    let got: Request = serde_json::from_value(sent).unwrap();
    assert_eq!(got, Request::Drone(command));
}

#[test]
fn facing_a_point_turns_as_setang_does() {
    let here = Pose::new(Vec3::ZERO, [0., 30.]);
    let near = |pose: Pose, pitch: f32, yaw: f32| {
        assert!((pose.pitch - pitch).abs() < 1e-3, "{pose:?}");
        assert!((pose.yaw - yaw).abs() < 1e-3, "{pose:?}");
    };
    near(here.facing(Vec3::new(0., 10., 0.)), 0., 90.);
    // Positive pitch looks down.
    near(here.facing(Vec3::new(10., 0., -10.)), 45., 0.);
    near(here.facing(Vec3::Z), -89., 30.);
    near(here.facing(Vec3::ZERO), 0., 30.);
    let point = Vec3::new(40., -70., 25.);
    assert!(here.facing(point).forward().distance(point.normalize()) < 1e-3);
}

#[test]
fn the_pictures_camera_looks_along_the_pose() {
    let pose = Pose::new(Vec3::new(1., 2., 3.), [0., 90.]);
    let camera = survey::camera(pose, [1280, 720]);
    let ahead = camera.project(Vec3::new(1., 102., 3.)).unwrap();
    assert!(ahead.distance(glam::Vec2::new(640., 360.)) < 0.01);
    // Facing +y, +x is on the right and +z up.
    let corner = camera.project(Vec3::new(11., 102., 13.)).unwrap();
    assert!(corner.x > 640. && corner.y < 360., "{corner}");
    assert!(camera.sees((Vec3::new(0., 50., 0.), Vec3::new(2., 60., 5.))));
    assert!(!camera.sees((Vec3::new(0., -60., 0.), Vec3::new(2., -50., 5.))));
}

#[test]
fn an_order_counts_at_once_and_the_body_flies_after_it() {
    let mut roster = Roster::default();
    let place = |i: usize| open(Pose::default(), i);
    let spawn = |roster: &mut Roster| roster.spawn(("claude", Theme::Claude), None, &place, false);
    spawn(&mut roster).unwrap();
    let far = Pose::new(Vec3::new(5000., 0., 0.), [0., 170.]);
    let drone = roster.get_mut("claude").unwrap();
    (drone.pose, drone.follow) = (far, false);
    roster.fly(&place, 0.016);
    let drone = roster.get("claude").unwrap();
    assert_eq!(drone.pose, far);
    let left = drone.body.pose.origin.distance(far.origin);
    assert!(left > 100. && left <= TRAIL, "{left}");
    for _ in 0..200 {
        roster.fly(&place, 0.016);
    }
    let body = roster.get("claude").unwrap().body.pose;
    assert!(body.origin.distance(far.origin) < 0.1 && (body.yaw - 170.).abs() < 0.1);
    // Through the half turn, not all the way round.
    roster.get_mut("claude").unwrap().pose.yaw = -170.;
    roster.fly(&place, 0.1);
    let yaw = roster.get("claude").unwrap().body.pose.yaw;
    assert!(yaw.abs() > 169., "{yaw}");
}

#[test]
fn the_roster_keeps_names_apart_and_ends_temporary_ones() {
    let mut roster = Roster::default();
    let place = |i: usize| open(Pose::default(), i);
    let mut spawn =
        |name: &str, temporary| roster.spawn((name, Theme::Codex), None, &place, temporary);
    let places: Vec<Vec3> = (0..LIMIT)
        .map(|i| spawn(&format!("d{i}"), i == 1).unwrap().origin)
        .collect();
    for (i, a) in places.iter().enumerate() {
        assert!(
            places[..i].iter().all(|b| b.distance(*a) > 30.),
            "{places:?}"
        );
    }
    assert!(spawn("one-more", false).is_err());
    // The same name is the same drone.
    spawn("d3", false).unwrap();
    assert_eq!(roster.drones.len(), LIMIT);
    roster.watch(Some("d1"));
    assert_eq!(roster.watched().unwrap().name, "d1");
    assert_eq!(roster.remove(|d| d.temporary), ["d1"]);
    assert!(roster.watched().is_none() && roster.get("d1").is_err());
    roster.get_mut("d3").unwrap().follow = true;
    let moved = Pose::new(Vec3::X * 900., [0., 0.]);
    roster.leave();
    roster.arrive(&|i| open(moved, i));
    let near = |d: &Drone| d.pose.origin.distance(moved.origin) < 400.;
    assert!(roster.drones.iter().all(near));
}

#[test]
fn a_survey_lists_only_the_kinds_and_range_asked_for() {
    let brush =
        |x: f32| modkit_core::Brush::cuboid(Vec3::new(x, -8., -8.), Vec3::new(x + 16., 8., 8.), 1);
    let world = modkit_core::World {
        brushes: vec![brush(100.), brush(-120.), brush(3000.)],
        ..Default::default()
    };
    let pose = Pose::default();
    let solid = || survey::Solid {
        what: serde_json::json!({"id": 7}),
        bounds: (Vec3::splat(10.), Vec3::splat(20.)),
    };
    let ask = |kinds: &str| {
        let asked = (pose, 512., Kinds::named(&words(kinds)).unwrap());
        let more = (vec![solid()], Vec::new());
        survey::around(&mut Default::default(), &world, asked, &|_| None, more)
    };
    let brushes = ask("brushes");
    assert_eq!(brushes["brushes"]["count"], 2);
    let nearest = &brushes["brushes"]["nearest"];
    assert_eq!(
        (&nearest[0]["id"], &nearest[0]["in_view"]),
        (&0.into(), &true.into())
    );
    assert_eq!(nearest[1]["in_view"], false);
    assert!(brushes["colliders"].is_null());
    let colliders = ask("colliders");
    assert_eq!(colliders["colliders"]["nearest"][0]["id"], 7);
    assert!(colliders["brushes"].is_null());
}

#[test]
fn the_file_of_a_picture_is_found_in_what_the_console_printed() {
    let drawing = r#"drone picture {"drawing":true,"name":"claude","path":"/t/a.png"}"#;
    let done = r#"drone picture {"done":true,"name":"claude","path":"/t/a.png"}"#;
    let same = r#"drone picture {"name":"claude","path":"/t/b.png","unchanged":true}"#;
    let found = |lines: &[&str]| picture_file(&lines.join("\n"));
    assert_eq!(
        found(&["] x", drawing, "other", done]),
        Ok("/t/a.png".into())
    );
    assert_eq!(found(&[same]), Ok("/t/b.png".into()));
    assert!(found(&[drawing]).is_err());
    assert_eq!(
        found(&["drone: no drone x"]),
        Err("drone: no drone x".into())
    );
}

#[test]
fn the_outline_is_the_contour_and_far_away_a_ring() {
    let corner = |i: usize| Vec3::new((i & 1) as f32, (i >> 1 & 1) as f32, (i >> 2) as f32);
    let corner = |i: usize| (corner(i) - 0.5) * 20.;
    // A cube: two triangles a side, all facing outwards.
    let sides = [
        [0, 4, 6, 2],
        [1, 3, 7, 5],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 2, 3, 1],
        [4, 5, 7, 6],
    ];
    let triangles: Vec<[Vec3; 3]> = (sides.iter())
        .flat_map(|[a, b, c, d]| [[*a, *b, *c], [*a, *c, *d]])
        .map(|t| t.map(corner))
        .collect();
    let mut cube = silhouette::Silhouette::new(&triangles);
    let camera = survey::camera(Pose::default(), [1280, 720]);
    let at = |x: f32, y: f32| (Vec3::new(x, y, 0.), Quat::IDENTITY);
    // Face on, only the near face's four edges; never a diagonal.
    let near = cube.seen(&camera, at(200., 0.), &mut Default::default());
    assert_eq!(near.len(), 4, "{near:?}");
    // From an edge's side two faces show, and six edges run around them.
    let turned = (Vec3::X * 200., Quat::from_rotation_z(0.785));
    let outer = cube.seen(&camera, turned, &mut Default::default());
    assert_eq!(outer.len(), 6, "{outer:?}");
    // What stands before the middle of a body is no line of its own.
    let mut fold = triangles.clone();
    fold.extend(triangles.iter().map(|t| t.map(|p| p * 0.2 - Vec3::X * 15.)));
    let mut folded = silhouette::Silhouette::new(&fold);
    assert_eq!(
        folded.seen(&camera, at(200., 0.), &mut Default::default()),
        near
    );
    let far = cube.seen(&camera, at(30000., 5000.), &mut Default::default());
    let centre = camera.project(Vec3::new(30000., 5000., 0.)).unwrap();
    assert!(
        far.iter()
            .flatten()
            .all(|p| (p.distance(centre) - 9.).abs() < 0.01)
    );
    assert!(far.len() > 8);
    assert!(
        cube.seen(&camera, at(-200., 0.), &mut Default::default())
            .is_empty()
    );
}

#[test]
fn an_answer_has_no_digits_that_say_nothing() {
    let value = serde_json::json!({"at": [261.2f32, -314.8f32], "id": 7, "name": "a"});
    let line = r#"drone pos {"at":[261.2,-314.8],"id":7,"name":"a"}"#;
    assert_eq!(told("pos", value), line);
}

#[test]
fn a_new_drone_follows_and_keeps_out_of_the_players_face() {
    let mut roster = Roster::default();
    let place = |i: usize| open(Pose::default(), i);
    (roster.spawn(("a", Theme::Agy), None, &place, false)).unwrap();
    assert!(roster.get("a").unwrap().follow);
    (roster.spawn(("a", Theme::Agy), Some(Vec3::X), &place, false)).unwrap();
    assert!(!roster.get("a").unwrap().follow);

    let player = Pose::default();
    let ahead = |pose: Pose| pose.origin.x > 0.;
    // A wall on the right (-y), where the first one goes: it takes the left.
    let right = |along: Vec3, length: f32| if along.y < 0. { 30. } else { length };
    let there = player.beside(0, &right);
    assert!(ahead(there) && there.origin.y > 0., "{there:?}");
    // Nose to a wall: behind the shoulder.
    let front = |along: Vec3, length: f32| if along.x > 0. { 25. } else { length };
    assert!(!ahead(player.beside(0, &front)));
    // In a cupboard it takes the most room there is.
    let cupboard = |along: Vec3, _: f32| if along.x > 0. { 12. } else { 33. };
    let there = player.beside(0, &cupboard);
    assert!((there.origin.length() - 33.).abs() < 0.01 && !ahead(there));
}

#[test]
fn a_drone_made_after_a_map_change_is_not_part_of_it() {
    let mut roster = Roster::default();
    let place = |i: usize| open(Pose::default(), i);
    // The first map loads long before the first drone.
    roster.leave();
    let own = Some(Vec3::splat(500.));
    (roster.spawn(("claude", Theme::Claude), own, &place, true)).unwrap();
    roster.arrive(&place);
    assert_eq!(roster.get("claude").unwrap().pose.origin, Vec3::splat(500.));
    // Its request's map ends, and with it the drone.
    roster.leave();
    assert!(roster.drones.is_empty());
}

#[test]
fn a_status_stands_under_the_drone_it_speaks_for() {
    let mut roster = Roster::default();
    let place = |i: usize| open(Pose::default(), i);
    for name in ["claude-2", "claude", "codex-1", "codex-2"] {
        let theme = Theme::of_name(name).unwrap();
        roster.spawn((name, theme), None, &place, false).unwrap();
    }
    let told = |roster: &Roster, name: &str, line| roster.status(roster.get(name).unwrap(), line);
    let line = Some("Claude: Thinking...");
    assert_eq!(told(&roster, "claude", line).unwrap(), "Thinking...");
    assert_eq!(told(&roster, "claude-2", line), None);
    assert_eq!(told(&roster, "codex-1", line), None);
    // No drone has just the agent's name: its first one.
    let line = Some("Codex: Building: hl2-debug");
    assert_eq!(
        told(&roster, "codex-1", line).unwrap(),
        "Building: hl2-debug"
    );
    assert_eq!(told(&roster, "codex-2", line), None);
    // Some other live line, as a tuning readout, speaks for none.
    assert_eq!(told(&roster, "claude", Some("fov: 54")), None);

    let Order::Status(status) = order_of("status claude measuring the door") else {
        panic!("status");
    };
    roster.get_mut("claude-2").unwrap().status = status;
    assert_eq!(
        told(&roster, "claude-2", None).unwrap(),
        "measuring the door"
    );
    assert_eq!(order_of("status claude"), Order::Status(String::new()));
}
