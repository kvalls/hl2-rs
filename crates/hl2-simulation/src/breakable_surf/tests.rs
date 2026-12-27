use super::grid::Grid;
use super::*;
use crate::player_damage::{DMG_BURN, DMG_CRUSH, DMG_SLASH};

/// An upright window in the plane x = 0, facing +x: `width` along +y, `height` along +z, its
/// lower-left corner at the origin.
fn upright(width: f32, height: f32) -> Window {
    let corners = [
        Vec3::ZERO,
        Vec3::new(0., width, 0.),
        Vec3::new(0., 0., height),
        Vec3::new(0., width, height),
    ];
    let bounds = (Vec3::new(-1., 0., 0.), Vec3::new(1., width, height));
    Window::new(corners, 100., 0, bounds)
}

/// Runs a rule with draws from `rolls` (then 0.9: RandomInt(0, 1) = 1) and returns its events.
fn run(window: &mut Window, rolls: &[f32], rule: impl FnOnce(&mut Window, &mut Ctx)) -> Vec<Event> {
    let mut events = Vec::new();
    let mut rolls = rolls.iter().copied();
    let mut random = || rolls.next().unwrap_or(0.9);
    let mut ctx = Ctx {
        id: 7,
        activator: Some(usize::MAX),
        events: &mut events,
        random: &mut random,
    };
    rule(window, &mut ctx);
    events
}

/// A bullet at pane position (w, h) of an upright window with 12-unit panes.
fn shoot(window: &mut Window, rolls: &[f32], (w, h): (f32, f32)) -> Vec<Event> {
    let point = Vec3::new(0., w * 12., h * 12.);
    run(window, rolls, |win, ctx| {
        win.trace_attack(ctx, DMG_BULLET, (point, Vec3::NEG_X))
    })
}

fn shattered(events: &[Event]) -> Vec<(usize, usize)> {
    let mut panes: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::Shatter { pane, .. } | Event::Drop { pane, .. } => Some(*pane),
            _ => None,
        })
        .collect();
    panes.sort_unstable();
    panes
}

#[test]
fn grid_is_len_over_12_per_axis_clamped_and_stretched() {
    let grid = upright(100., 50.).frame();
    assert_eq!((grid.wide, grid.high), (8, 4));
    assert!((grid.panel_width - 12.5).abs() < 1e-4);
    assert!((grid.panel_height - 12.5).abs() < 1e-4);
    // Wider than 16 panes: the panes stretch; narrower than one: one pane.
    let grid = upright(300., 6.).frame();
    assert_eq!((grid.wide, grid.high), (16, 1));
    assert!((grid.panel_width - 18.75).abs() < 1e-4);
    assert!((grid.panel_height - 6.).abs() < 1e-4);
    // The frame: facing +x, width along +y, height up, from the lower-left corner.
    let grid = upright(48., 36.).frame();
    assert!(grid.normal.abs_diff_eq(Vec3::X, 1e-5));
    assert!(grid.width_dir.abs_diff_eq(Vec3::Y, 1e-5));
    assert!(grid.height_dir.abs_diff_eq(Vec3::Z, 1e-5));
    assert_eq!(grid.corner, Vec3::ZERO);
    let (w, h) = grid.pane_pos(Vec3::new(3., 30., 18.));
    assert!((w - 2.5).abs() < 1e-4 && (h - 1.5).abs() < 1e-4);
}

#[test]
fn skylight_frame_swaps_axes_as_the_sdk() {
    // Lying flat, facing up: VectorAngles(-Z) is pitch 90, so the height direction is +x and
    // the width direction (-y) is across the lower edge: the axes swap and the corner is UL.
    let grid = Grid::new(
        Vec3::ZERO,
        Vec3::new(48., 0., 0.),
        Vec3::new(0., 24., 0.),
        Vec3::new(48., 24., 0.),
    );
    assert!(grid.normal.abs_diff_eq(Vec3::Z, 1e-5));
    assert!(grid.width_dir.abs_diff_eq(Vec3::NEG_Y, 1e-5));
    assert!(grid.height_dir.abs_diff_eq(Vec3::X, 1e-5));
    assert_eq!((grid.wide, grid.high), (2, 4));
    assert_eq!(grid.corner, Vec3::new(0., 24., 0.));
    let (w, h) = grid.pane_pos(Vec3::new(30., 6., 0.));
    assert!((w - 1.5).abs() < 1e-4 && (h - 2.5).abs() < 1e-4);
}

#[test]
fn first_hit_cracks_fires_on_break_and_shatters_the_hit_pane() {
    let mut window = upright(48., 48.);
    let events = shoot(&mut window, &[], (1.5, 1.5));
    assert!(window.cracked());
    assert_eq!(events[0], Event::Cracked(7));
    assert!(matches!(events[1], Event::BreakSound(7, _)));
    assert_eq!(events[2], Event::Output(7, "OnBreak", usize::MAX));
    assert_eq!(shattered(&events), [(1, 1)]);
    let Event::Shatter {
        position, force, ..
    } = &events[3]
    else {
        panic!("{events:?}");
    };
    assert!(position.abs_diff_eq(Vec3::new(0., 12., 12.), 1e-4));
    assert_eq!(*force, Vec3::NEG_X * 500.);
    assert_eq!(
        events[4],
        Event::PaneSound("Breakable.MatGlass", window.center())
    );
    // A second shot does not crack again; the broken pane stays broken.
    let events = shoot(&mut window, &[], (1.5, 1.5));
    assert!(events.is_empty(), "{events:?}");
    let events = shoot(&mut window, &[], (2.5, 1.5));
    assert_eq!(shattered(&events), [(2, 1)]);
}

#[test]
fn hit_near_a_side_breaks_the_neighbour_across_it() {
    let mut window = upright(48., 48.);
    assert_eq!(
        shattered(&shoot(&mut window, &[], (1.9, 1.5))),
        [(1, 1), (2, 1)]
    );
    let mut window = upright(48., 48.);
    assert_eq!(
        shattered(&shoot(&mut window, &[], (1.1, 1.5))),
        [(0, 1), (1, 1)]
    );
    let mut window = upright(48., 48.);
    assert_eq!(
        shattered(&shoot(&mut window, &[], (1.5, 1.9))),
        [(1, 1), (1, 2)]
    );
    // The window edge has no neighbour past it.
    let mut window = upright(48., 48.);
    assert_eq!(shattered(&shoot(&mut window, &[], (3.9, 0.1))), [(3, 0)]);
}

#[test]
fn half_the_hits_break_the_pane_above_and_half_of_those_the_next() {
    let mut window = upright(48., 48.);
    let panes = shattered(&shoot(&mut window, &[0.1, 0.1], (1.5, 0.5)));
    assert_eq!(panes, [(1, 0), (1, 1), (1, 2)]);
    let mut window = upright(48., 48.);
    let panes = shattered(&shoot(&mut window, &[0.1, 0.9], (1.5, 0.5)));
    assert_eq!(panes, [(1, 0), (1, 1)]);
}

#[test]
fn support_weights_count_window_edges_as_fixed() {
    let mut grid = upright(36., 36.).frame();
    // Every pane whole: 0.01 + 1 + 1.25 + 1 + 1 + 1 + 1 + 0.25 + 0.25 everywhere.
    for (w, h) in [(0, 0), (1, 1), (2, 2), (0, 2)] {
        assert!((grid.recalc_support(w, h) - 6.76).abs() < 1e-4);
    }
    grid.break_pane(1, 1);
    // Below the hole: its top (1) is gone; above it: its bottom (1.25); beside it: a side (1);
    // diagonal to it: an upper (0.25) or lower (1) diagonal.
    assert!((grid.recalc_support(1, 0) - 5.76).abs() < 1e-4);
    assert!((grid.recalc_support(1, 2) - 5.51).abs() < 1e-4);
    assert!((grid.recalc_support(0, 1) - 5.76).abs() < 1e-4);
    assert!((grid.recalc_support(0, 0) - 6.51).abs() < 1e-4);
    assert!((grid.recalc_support(2, 2) - 5.76).abs() < 1e-4);
    assert_eq!(grid.support(1, 1), 0.);
}

#[test]
fn unsupported_panes_fall_in_the_same_tick_half_dropped() {
    // Fragility 500: a pane goes below 1.0 of its support. One pane wide, three high.
    let mut window = upright(12., 36.);
    window.fragility = 500.;
    // The shot breaks the bottom pane; nothing above (0.9); the next pass drops (0,1)
    // (0.9: RandomInt 1), the one after shatters (0,2) (0.1).
    let events = shoot(&mut window, &[0.9, 0.9, 0.1], (0.5, 0.5));
    assert_eq!(shattered(&events), [(0, 0), (0, 1), (0, 2)]);
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Drop { pane: (0, 1), .. })));
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Shatter { pane: (0, 2), force, .. } if *force == Vec3::ZERO)));
    // Fragility 100 keeps the rest of an ordinary window.
    let mut window = upright(12., 36.);
    assert_eq!(shattered(&shoot(&mut window, &[0.9], (0.5, 0.5))), [(0, 0)]);
}

#[test]
fn shatter_input_breaks_panes_whose_centres_are_in_the_radius() {
    let mut window = upright(120., 120.);
    let events = run(&mut window, &[], |w, ctx| {
        w.shatter_input(ctx, Vec3::new(0.5, 0.5, 12.))
    });
    // A NULL breaker: OnBreak with the window as activator.
    assert!(events.contains(&Event::Output(7, "OnBreak", 7)));
    assert_eq!(shattered(&events), [(4, 4), (4, 5), (5, 4), (5, 5)]);
    let events = run(&mut window, &[], |w, ctx| {
        w.shatter_input(ctx, Vec3::new(0., 0., 0.))
    });
    assert!(shattered(&events).is_empty());
}

#[test]
fn touch_breaks_the_panes_under_the_box_and_random_edges() {
    let mut window = upright(96., 48.);
    run(&mut window, &[], |w, ctx| w.die(ctx, None));
    let bounds = (Vec3::new(-16., 24., 0.), Vec3::new(16., 48., 24.));
    let events = run(&mut window, &[0.1; 8], |w, ctx| {
        w.touch(ctx, bounds, Vec3::X * 100.)
    });
    assert_eq!(shattered(&events), [(2, 0), (2, 1), (3, 0), (3, 1)]);
    let Event::Shatter { force, .. } = &events[0] else {
        panic!("{events:?}");
    };
    assert_eq!(*force, Vec3::X * 500.);
    // RandomInt 1 adds the pane before and the SDK's "max + 1" after each row.
    let mut window = upright(96., 48.);
    run(&mut window, &[], |w, ctx| w.die(ctx, None));
    let events = run(&mut window, &[0.9; 8], |w, ctx| {
        w.touch(ctx, bounds, Vec3::ZERO)
    });
    let panes = shattered(&events);
    assert_eq!(
        panes,
        [
            (1, 0),
            (1, 1),
            (2, 0),
            (2, 1),
            (3, 0),
            (3, 1),
            (5, 0),
            (5, 1)
        ]
    );
    // A whole window is solid and takes no touch.
    let mut window = upright(96., 48.);
    assert!(run(&mut window, &[], |w, ctx| w.touch(ctx, bounds, Vec3::ZERO)).is_empty());
}

#[test]
fn blast_clears_the_window_without_pane_sounds() {
    let mut window = upright(48., 24.);
    let events = run(&mut window, &[], |w, ctx| {
        w.trace_attack(ctx, DMG_BLAST, (Vec3::ZERO, Vec3::NEG_X))
    });
    assert_eq!(shattered(&events).len(), 8);
    assert_eq!(window.grid.as_ref().unwrap().broken_count(), 8);
    assert!(!events.iter().any(|e| matches!(e, Event::PaneSound(..))));
    // Shards fly along the normal away from the blast.
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::Shatter { force, .. } if *force == Vec3::NEG_X * 3000.)));
    let events = run(&mut window, &[], |w, ctx| {
        w.trace_attack(ctx, DMG_BLAST, (Vec3::ZERO, Vec3::NEG_X))
    });
    assert!(events.is_empty());
}

#[test]
fn crush_slash_and_blast_crack_through_on_take_damage_and_burn_does_not() {
    for kind in [DMG_CRUSH, DMG_SLASH, DMG_BLAST] {
        let mut window = upright(48., 24.);
        let events = run(&mut window, &[], |w, ctx| w.take_damage(ctx, kind));
        assert!(window.cracked(), "{kind}");
        assert!(shattered(&events).is_empty());
    }
    let mut window = upright(48., 24.);
    run(&mut window, &[], |w, ctx| w.take_damage(ctx, DMG_BURN));
    assert!(!window.cracked());
}

fn surf(keys: &[(&str, &str)]) -> Entity {
    let mut properties: Vec<(String, String)> = vec![
        ("classname".into(), "func_breakable_surf".into()),
        ("lowerleft".into(), "0 0 0".into()),
        ("lowerright".into(), "0 48 0".into()),
        ("upperleft".into(), "0 0 48".into()),
        ("upperright".into(), "0 48 48".into()),
    ];
    properties.extend(keys.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    Entity { properties }
}

fn scene(entities: Vec<Entity>) -> (World, Scene) {
    let world = World {
        entities,
        ..Default::default()
    };
    let scene = Scene::new(&world);
    (world, scene)
}

#[test]
fn spawn_removes_rejected_faces_and_keeps_windows_solid_until_cracked() {
    let (_, mut scene) = scene(vec![surf(&[("error", "1")]), surf(&[("error", "0")])]);
    assert!(scene.states[0].killed);
    assert!(scene.breakable_surfs.get(0).is_none());
    assert!(scene.breakable_surfs.get(1).is_some());
    assert!(crate::brush_solidity::solid(&surf(&[])));
    assert!(scene.states[1].collides());
    let mut damage = vec![Damage {
        target: DamageTarget::Entity(1),
        amount: 8.,
        kind: DMG_BULLET,
        dissolve: false,
        direction: Vec3::NEG_X,
        origin: Vec3::new(0., 18., 18.),
        attacker: Attacker::Player,
    }];
    scene.breakable_surf_damage(&mut damage);
    assert!(damage.is_empty());
    assert!(!scene.states[1].collides());
    let summary = &scene.breakable_surfs.summaries()[0];
    assert_eq!((summary.cracked, summary.grid), (true, Some((4, 4))));
    assert!(summary.broken >= 1);
    assert!(scene.sounds.iter().any(|s| s.name == "Breakable.MatGlass"));
}

#[test]
fn shots_cross_a_cracked_window_where_they_pass_it() {
    let (_, mut scene) = scene(vec![surf(&[])]);
    // A whole window takes no trigger attack (the solid trace hits it instead).
    scene.attack_breakable_surfs(
        (Vec3::new(50., 18., 18.), Vec3::new(-50., 18., 18.)),
        DMG_BULLET,
        0,
    );
    assert!(!scene.breakable_surfs.any_cracked());
    let mut damage = vec![Damage {
        target: DamageTarget::Entity(0),
        amount: 1.,
        kind: DMG_CRUSH,
        dissolve: false,
        direction: Vec3::ZERO,
        origin: Vec3::ZERO,
        attacker: Attacker::None,
    }];
    scene.breakable_surf_damage(&mut damage);
    assert_eq!(scene.breakable_surfs.summaries()[0].broken, 0);
    // Crossing: the pane at the crossing goes; a shot that stops short or passes beside
    // the window does nothing.
    let segment = (Vec3::new(50., 18., 18.), Vec3::new(-50., 18., 18.));
    scene.attack_breakable_surfs(segment, DMG_BULLET, 0);
    let broken = scene.breakable_surfs.summaries()[0].broken;
    assert!(broken >= 1);
    scene.attack_breakable_surfs(
        (Vec3::new(50., 30., 30.), Vec3::new(5., 30., 30.)),
        DMG_BULLET,
        0,
    );
    scene.attack_breakable_surfs(
        (Vec3::new(50., 90., 18.), Vec3::new(-50., 90., 18.)),
        DMG_BULLET,
        0,
    );
    assert_eq!(scene.breakable_surfs.summaries()[0].broken, broken);
}

#[test]
fn shatter_and_break_inputs_reach_the_window() {
    let (world, mut scene) = scene(vec![surf(&[]), surf(&[])]);
    scene.send(0, "Shatter", "0.5 0.5 12");
    scene.send(1, "Break", "");
    scene.tick(&world, Vec3::ZERO, 0.015);
    let summaries = scene.breakable_surfs.summaries();
    assert!(
        summaries[0].cracked && summaries[0].broken == 4,
        "{summaries:?}"
    );
    let mut particles = crate::explosion_particles::Particles::default();
    for _ in 0..2 {
        particles.glass_bursts(&scene.breakable_surfs);
        assert_eq!(
            particles.diagnostics.emitted[&crate::explosion_particles::Kind::Debris],
            36
        );
    }
    assert!(scene.states[1].killed);
    assert!(scene.sounds.iter().any(|s| s.name == "Breakable.Glass"));
}

#[test]
fn touch_through_scene_needs_overlap_with_the_window() {
    let (_, mut scene) = scene(vec![surf(&[])]);
    scene.breakable_surf_input(0, "shatter", "0 0 0", usize::MAX);
    let far = (
        (Vec3::new(40., 0., 0.), Vec3::new(72., 32., 72.)),
        Vec3::ZERO,
    );
    scene.touch_breakable_surfs(far.0, far.1);
    assert_eq!(scene.breakable_surfs.summaries()[0].broken, 0);
    let near = (
        (Vec3::new(-16., 0., 0.), Vec3::new(16., 32., 72.)),
        Vec3::ZERO,
    );
    scene.touch_breakable_surfs(near.0, near.1);
    assert!(scene.breakable_surfs.summaries()[0].broken >= 8);
}

#[test]
#[ignore = "requires an owned installation"]
fn owned_windows_build_grids_of_one_to_sixteen_panes_per_axis() {
    let root = source_assets::install::discover().expect("owned installation");
    let vfs = source_assets::vpk::Vfs::mount(&root).unwrap();
    let surface_materials = source_assets::surfaceprops::read(&vfs).unwrap();
    let mut total = 0;
    for map in [
        "d1_canals_01",
        "d3_c17_10a",
        "d1_trainstation_04",
        "d1_town_01a",
    ] {
        let data = vfs.read(&format!("maps/{map}.bsp")).unwrap().unwrap();
        let mut world = source_assets::bsp::Bsp::parse(&data)
            .unwrap()
            .world(map)
            .unwrap();
        world.surface_materials = surface_materials.clone();
        let mut windows = BreakableSurfs::default();
        let removed = windows.spawn(&world);
        let count = world
            .entities
            .iter()
            .filter(|e| e.class() == "func_breakable_surf")
            .count();
        assert_eq!(windows.windows.len() + removed.len(), count, "{map}");
        for (id, window) in &windows.windows {
            let grid = window.frame();
            assert!(
                (1..=16).contains(&grid.wide) && (1..=16).contains(&grid.high),
                "{map} {id}"
            );
            assert!(
                grid.panel_width >= 1. && grid.panel_height >= 1.,
                "{map} {id} {grid:?}"
            );
            assert!(grid.normal.length() > 0.99, "{map} {id}");
            assert!(window.break_sound.is_some(), "{map} {id}");
            let (min, max) = window.bounds;
            let inside = |p: Vec3| p.cmpge(min - 1.).all() && p.cmple(max + 1.).all();
            assert!(window.corners.iter().all(|c| inside(*c)), "{map} {id}");
        }
        println!(
            "{map}: {} windows, {} removed",
            windows.windows.len(),
            removed.len()
        );
        total += windows.windows.len();
    }
    assert!(total > 0);
}

#[test]
fn falling_piece_spins_then_shatters_once_on_the_floor() {
    use rapier3d::prelude::ColliderBuilder;
    let (world, mut scene) = scene(vec![surf(&[])]);
    scene.breakable_surf_input(0, "shatter", "0 0 0", usize::MAX);
    let windows = &mut scene.breakable_surfs;
    windows.drop_piece(0, (0, 1), Vec3::Z * 12., 0.);
    let first = windows.pieces[0].rotation;
    let mut physics = Physics::new(&world);
    physics
        .colliders
        .insert(ColliderBuilder::cuboid(1., 1., 0.01));
    physics.tick(0.015);
    windows.tick_pieces(&physics, 0.015, 0.015);
    assert!(windows.pieces[0].position.z < 12.);
    assert_ne!(windows.pieces[0].rotation, first);
    let serial = windows.serial;
    for step in 2..30 {
        windows.tick_pieces(&physics, step as f64 * 0.015, 0.015);
    }
    assert!(windows.pieces.is_empty());
    assert_eq!(windows.serial, serial + 1);
    assert!(matches!(windows.breaks.last().unwrap().2,Event::Shatter{force,..} if force.z < -100.));
}

#[test]
fn edges_follow_holes_and_continue_at_the_frame() {
    let mut grid = upright(36., 36.).frame();
    assert_eq!(grid.edge_columns(1, 1), [None; 4]);
    grid.break_pane(0, 0);
    assert_eq!(grid.edge_columns(0, 0), [Some(0); 4]);
    grid.break_pane(1, 0);
    assert_eq!(grid.edge_columns(0, 0), [Some(3), None, Some(2), Some(0)]);
    grid.break_pane(2, 0);
    assert_eq!(grid.edge_columns(1, 0), [Some(1), None, Some(1), None]);
    grid.break_pane(2, 1);
    assert_eq!(grid.edge_columns(1, 0)[0], Some(2));
}
