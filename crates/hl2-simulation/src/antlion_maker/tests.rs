use super::{Cost, GroundHit, HintCandidate, Mode, Placement, Pool};
use glam::Vec3;
use modkit_core::Entity;

fn maker<const N: usize>(keys: [(&str, &str); N]) -> Entity {
    Entity {
        properties: keys.map(|(key, value)| (key.into(), value.into())).into(),
    }
}

fn dock_pool() -> Pool {
    let e = maker([
        ("pool_start", "3"),
        ("pool_max", "3"),
        ("pool_regen_amount", "2"),
        ("pool_regen_time", "23"),
    ]);
    Pool::from_entity(&e, 10.)
}

#[test]
fn live_limits_and_infinite_children_do_not_spend_credits() {
    let mut pool = dock_pool();
    assert_eq!(pool.reserve(0, 0, false), None);
    assert_eq!(pool.reserve(3, 3, false), None);
    assert_eq!(pool.reserve(2, 3, true), Some(Cost::Infinite));
    assert_eq!(pool.credits, 3);
    assert_eq!(pool.reserve(3, -1, false), Some(Cost::PoolCredit));
    assert_eq!(pool.credits, 2);
}

#[test]
fn a_pool_can_recover_from_zero_without_permanent_depletion() {
    let mut pool = dock_pool();
    for _ in 0..3 {
        assert_eq!(pool.reserve(0, 3, false), Some(Cost::PoolCredit));
    }
    assert_eq!(pool.reserve(0, 3, true), None);
    pool.tick(32.99);
    assert!(pool.empty());
    pool.tick(33.);
    assert_eq!(pool.credits, 2);
    pool.tick(56.);
    assert_eq!(pool.credits, 3);
}

#[test]
fn disabling_and_retiming_replace_the_regeneration_deadline() {
    let mut pool = dock_pool();
    pool.add_to_pool(-5);
    pool.set_enabled(false, 12.);
    pool.tick(40.);
    assert!(pool.empty());
    pool.set_enabled(true, 40.);
    pool.regen_amount = 1;
    pool.set_interval(3., 41.);
    pool.tick(43.99);
    assert!(pool.empty());
    pool.tick(44.);
    assert_eq!(pool.credits, 1);
    pool.tick(100.);
    assert_eq!(pool.credits, 2);
    pool.set_interval(0., 101.);
    pool.tick(120.);
    assert_eq!(pool.credits, 2);
}

#[test]
fn a_fresh_disabled_pool_uses_the_activation_default_on_enable() {
    let e = maker([
        ("StartDisabled", "1"),
        ("pool_max", "2"),
        ("pool_regen_amount", "1"),
    ]);
    let mut pool = Pool::from_entity(&e, 0.);
    pool.tick(1.);
    assert!(pool.empty());
    pool.set_enabled(true, 1.);
    pool.tick(1.09);
    assert!(pool.empty());
    pool.tick(1.11);
    assert_eq!(pool.credits, 1);
}

#[test]
fn reduced_capacity_clamps_and_zero_returns_to_the_total_count() {
    let mut pool = dock_pool();
    pool.set_maximum(2);
    assert_eq!(pool.credits, 2);
    pool.add_to_pool(i32::MAX);
    assert_eq!(pool.credits, 2);
    pool.set_maximum(0);
    assert!(!pool.active());
    assert_eq!(pool.reserve(0, 3, false), Some(Cost::TotalCount));
    pool.set_maximum(2);
    pool.tick(40.);
    assert!(pool.empty());
}

fn node(entity: usize, x: f32) -> HintCandidate {
    HintCandidate {
        entity,
        origin: Vec3::X * x,
        yaw: 0.,
        hint_type: 400,
        group: "Sand".into(),
        activity: String::new(),
        disabled: false,
        min_state: 0,
        max_state: 0,
    }
}

#[test]
fn target_placement_takes_priority_over_random_nodes_and_the_group() {
    let mut placement = Placement::from_entity(&maker([("spawnflags", "3072")]));
    assert_eq!(placement.mode(), Mode::NearTarget);
    placement.group = "sand".into();
    assert_eq!(placement.mode(), Mode::NearTarget);
    let mut fallback = Placement::from_entity(&maker([("spawnflags", "16")]));
    assert_eq!(fallback.mode(), Mode::Template);
    fallback.group = "sand".into();
    assert_eq!(fallback.mode(), Mode::Burrow);
}

#[test]
fn nearest_burrow_uses_only_enabled_group_members_strictly_inside_the_radius() {
    let mut placement =
        Placement::from_entity(&maker([("spawngroup", "sand"), ("spawnradius", "10")]));
    let mut nodes = [
        node(1, 21.),
        node(2, 22.),
        node(3, 23.),
        node(4, 30.),
        node(5, 28.),
    ];
    nodes[0].disabled = true;
    nodes[1].hint_type = 0;
    nodes[2].group = "other".into();
    let center = Vec3::X * 20.;
    let nearest =
        placement.choose_hint(center, nodes.iter(), |_| panic!("unexpected random choice"));
    assert_eq!(nearest.unwrap().entity, 5);
    placement.radius = 8.;
    assert!(placement.choose_hint(center, nodes.iter(), |_| 0).is_none());
}

#[test]
fn random_choice_counts_only_the_available_nodes_in_range() {
    let placement = Placement::from_entity(&maker([
        ("spawnflags", "1024"),
        ("spawngroup", "sand"),
        ("spawnradius", "1200"),
    ]));
    let nodes = [node(1, 90.), node(2, 400.), node(3, 500.), node(4, 1200.)];
    let available = nodes.iter().filter(|h| h.entity != 2);
    let picked = placement.choose_hint(Vec3::ZERO, available, |count| {
        assert_eq!(count, 2);
        1
    });
    assert_eq!(picked.unwrap().entity, 3);
}

#[test]
fn near_target_checks_water_surface_repulsion_and_hull_clearance() {
    let sand = GroundHit {
        water: false,
        material: Some('N'),
        repelled: false,
        clear_hull_end: Some(Vec3::Z * 5.),
    };
    assert_eq!(sand.spawn_origin(), Some(Vec3::Z * 10.));
    assert_eq!(
        GroundHit {
            material: None,
            ..sand
        }
        .spawn_origin(),
        sand.spawn_origin()
    );
    for rejected in [
        GroundHit {
            water: true,
            ..sand
        },
        GroundHit {
            material: Some('D'),
            ..sand
        },
        GroundHit {
            repelled: true,
            ..sand
        },
        GroundHit {
            clear_hull_end: None,
            ..sand
        },
    ] {
        assert!(rejected.spawn_origin().is_none());
    }
}
