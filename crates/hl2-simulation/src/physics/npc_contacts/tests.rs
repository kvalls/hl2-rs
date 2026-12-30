use super::super::tests::{bounds_brush, native_prop_world, npc_config, npc_floor_world};
use super::*;
use crate::npc_probe::{ground_move, ActorHull, BlockReason, GroundMove};
use crate::physics::{pose, SCALE};
use glam::Quat;
use modkit_core::World;
use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder, SharedShape};

const NPC: usize = 1;

/// Physics of `world` with an NPC's box at `feet`.
fn with_npc(world: &World, feet: Vec3) -> Physics {
    let hull = npc_config().hull;
    let mut physics = Physics::new(world);
    physics.add_npc_shadow(NPC, "npc_citizen", feet, (hull.mins, hull.maxs));
    physics
}

fn walk(physics: &Physics, from: Vec3, to: Vec3, transients: &[ActorHull]) -> GroundMove {
    let query = Query {
        excluded_entities: &[NPC],
        transients,
        ..Default::default()
    };
    ground_move(physics, from, to, npc_config(), query)
}

/// What the NPC is told to have stopped at after a walk.
fn stopped_at(world: &World, (from, to): (Vec3, Vec3), transients: &[ActorHull]) -> Option<Solid> {
    let physics = with_npc(world, from);
    if let Some(stop) = walk(&physics, from, to, transients).stop {
        physics.npc_stopped(NPC, &stop);
    }
    assert_eq!(physics.npc_stop(NPC, physics.time + 1.), None, "too old");
    physics.npc_stop(NPC, 0.).map(|stop| stop.solid)
}

/// The floor with the prop of `native_prop_world` on it, a static one or an entity's.
fn prop_world(entity: Option<usize>) -> World {
    let mut world = native_prop_world();
    world.brushes = npc_floor_world().brushes;
    world.model_instances[0].origin = Vec3::new(100., 0., 0.);
    if let Some(id) = entity {
        world.model_instances[0].entity = Some(id);
        world.model_instances[0].kind = "prop_physics".into();
        let properties = vec![("classname".into(), "prop_physics".into())];
        world.entities.push(modkit_core::Entity { properties });
    }
    world
}

#[test]
fn what_ends_a_move_is_named() {
    let ahead = (Vec3::ZERO, Vec3::X * 150.);
    let mut wall = npc_floor_world();
    let block = |x: f32| bounds_brush(Vec3::new(x, -50., 0.), Vec3::new(x + 10., 50., 100.));
    wall.brushes.extend([block(120.), block(60.)]);
    assert_eq!(stopped_at(&wall, ahead, &[]), Some(Solid::Brush(2)));
    let prop = stopped_at(&prop_world(None), ahead, &[]);
    assert_eq!(prop, Some(Solid::StaticProp(0)));
    let prop = stopped_at(&prop_world(Some(0)), ahead, &[]);
    assert_eq!(prop, Some(Solid::Entity(0)));

    let hull = npc_config().hull;
    for (entity, solid) in [(Some(5), Solid::Entity(5)), (None, Solid::Player)] {
        let feet = Vec3::X * 60.;
        let actor = ActorHull { entity, feet, hull };
        assert_eq!(stopped_at(&npc_floor_world(), ahead, &[actor]), Some(solid));
    }
}

#[test]
fn a_walk_that_gets_there_or_ends_at_an_edge_stops_at_nothing() {
    let floor = npc_floor_world();
    assert_eq!(stopped_at(&floor, (Vec3::ZERO, Vec3::X * 150.), &[]), None);
    let physics = with_npc(&floor, Vec3::ZERO);
    let edge = walk(&physics, Vec3::ZERO, Vec3::X * 300., &[]);
    assert!(!edge.completed);
    assert!(matches!(
        edge.reason,
        Some(BlockReason::NoGround | BlockReason::UnsupportedGround)
    ));
    assert!(edge.stop.is_none());
}

/// Past x 40 the world lets a hull move, but not stand still.
struct Tight(Physics);
impl NpcCollisionWorld for Tight {
    fn npc_trace_hull(&self, start: Vec3, end: Vec3, hull: Hull, query: Query<'_>) -> HullTrace {
        let mut hit = self.0.npc_trace_hull(start, end, hull, query);
        if start.x > 40. && start.x == end.x && end.z > start.z {
            hit.trace.start_solid = true;
            hit.entity = Some(9);
        }
        hit
    }
}

#[test]
fn a_place_the_hull_does_not_fit_names_the_obstacle_not_the_floor() {
    let world = Tight(Physics::new(&npc_floor_world()));
    let query = Query::default();
    let moved = ground_move(&world, Vec3::ZERO, Vec3::X * 100., npc_config(), query);
    assert_eq!(moved.reason, Some(BlockReason::Obstructed));
    let stop = moved.stop.unwrap();
    assert!(stop.hit.trace.start_solid);
    assert_eq!((moved.blocker, stop.hit.entity), (None, Some(9)));
}

#[test]
fn an_npc_stands_on_what_is_under_its_feet() {
    let hull = npc_config().hull;
    let physics = with_npc(&prop_world(None), Vec3::ZERO);
    let under = |feet| physics.npc_footing(NPC, feet, hull);
    assert_eq!(under(Vec3::ZERO), Some(Solid::Brush(0)));
    assert_eq!(under(Vec3::Z * 30.), None, "in the air");
    let top = physics.npc_trace_hull(
        Vec3::new(100., 0., 90.),
        Vec3::X * 100.,
        hull,
        Query::default(),
    );
    let top = Vec3::new(100., 0., 90. * (1. - top.trace.fraction));
    assert_eq!(under(top), Some(Solid::StaticProp(0)));
}

#[test]
fn physics_objects_against_the_box_touch_it() {
    let world = prop_world(Some(0));
    let touching = |feet: Vec3| {
        let mut physics = with_npc(&world, feet);
        (0..3).for_each(|_| physics.tick(0.015));
        physics.npc_touching(NPC).collect::<Vec<_>>()
    };
    let near = touching(Vec3::new(100., 0., 0.));
    assert!(near.contains(&Solid::Entity(0)), "{near:?}");
    assert!(touching(Vec3::X * -100.).is_empty());
    let nobody = Physics::new(&world);
    assert_eq!(nobody.npc_touching(NPC).count(), 0);
    assert_eq!(nobody.npc_stop(NPC, 0.), None);
}

/// Somebody on the floor and a box of 40 units, in one piece or two, that reaches `depth` units
/// into their side.
fn leaning(depth: f32, loose: bool, pieces: usize) -> Physics {
    let mut physics = with_npc(&npc_floor_world(), Vec3::ZERO);
    let body = match loose {
        true => RigidBodyBuilder::dynamic(),
        false => RigidBodyBuilder::fixed(),
    };
    let at = Vec3::new(33. - depth, 0., 20.);
    let body = physics.bodies.insert(body.translation(at * SCALE));
    let half = 20. / pieces as f32;
    let piece = |i: usize| {
        let z = half * (2 * i + 1) as f32 - 20.;
        let shape = SharedShape::cuboid(20. * SCALE, 20. * SCALE, half * SCALE);
        (pose(Vec3::Z * z, Quat::IDENTITY), shape)
    };
    let shape = match pieces {
        1 => ColliderBuilder::new(piece(0).1),
        _ => ColliderBuilder::new(SharedShape::compound((0..pieces).map(piece).collect())),
    };
    physics
        .colliders
        .insert_with_parent(shape, body, &mut physics.bodies);
    physics.refresh_queries();
    physics
}

#[test]
fn a_prop_that_leans_on_somebody_does_not_hold_them() {
    let feet = Vec3::Z * 0.0625;
    let way = |physics: &Physics, to: Vec3| walk(physics, feet, feet + to * 60., &[]);
    for pieces in [1, 2] {
        // As deep as the solver leaves a resting contact.
        let physics = leaning(0.04, true, pieces);
        for to in [Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y] {
            let moved = way(&physics, to);
            assert!(moved.completed, "{pieces} {to}: {:?}", moved.reason);
        }
        let into = way(&physics, Vec3::X);
        assert_eq!(into.reason, Some(BlockReason::Obstructed), "{pieces}");
        assert!(into.end.x.abs() < 0.01, "{pieces}: {}", into.end);
        // Well inside one, or in the face of something that never gives way, there is no way out.
        for (depth, loose) in [(2., true), (0.04, false)] {
            let held = way(&leaning(depth, loose, pieces), Vec3::NEG_X);
            assert_eq!(
                held.reason,
                Some(BlockReason::StartSolid),
                "{pieces} {depth}"
            );
        }
    }
}
