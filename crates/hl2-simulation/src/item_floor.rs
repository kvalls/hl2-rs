//! Items whose model has no physics stand on the floor instead of tumbling (Source SDK
//! server/item_world.cpp CItem::CreateItemVPhysicsObject, server/util.cpp UTIL_DropToFloor). Of
//! the installed pickups only the suit is one.
use crate::{
    entities::Scene,
    npc_probe::{Hull, NpcCollisionWorld, Query, SOLID_MASK},
    physics::Physics,
};
use glam::Vec3;
use modkit_core::{ModelInstance, World};

/// How far down an item looks for its floor.
const DROP: f32 = 256.;

/// The standing items that still are where their map or their maker put them.
#[derive(Default)]
pub struct Placed {
    /// How many of the world's model instances were looked at (some are added while the game runs).
    seen: usize,
    waiting: Vec<(usize, Hull)>,
}

/// Whether this is an item that no physics moves.
pub(crate) fn stands(world: &World, instance: &ModelInstance) -> bool {
    instance.kind.starts_with("item_")
        && source_assets::models::physical_pickup(&instance.kind)
        && !world.model_physics.contains_key(&instance.asset_key())
}

/// The box a model gives its entity (UTIL_SetModel).
fn model_box(world: &World, instance: &ModelInstance) -> Hull {
    let rig = world.rigs.get(&instance.asset_key());
    let (mins, maxs) = rig.map_or_else(Default::default, |rig| rig.view_bounds);
    Hull { mins, maxs }
}

/// Puts the standing items that came into the world on the floor below them. One that starts in
/// something solid stays where it is; one with no floor below it is out of the level and goes.
pub fn drop_items(world: &World, scene: &mut Scene, physics: &Physics) {
    let mut placed = std::mem::take(&mut scene.aftermath.placed);
    let added = world.model_instances.iter().skip(placed.seen);
    let added = added.filter(|instance| stands(world, instance));
    (placed.waiting).extend(added.filter_map(|i| Some((i.entity?, model_box(world, i)))));
    placed.seen = world.model_instances.len();
    placed.waiting.retain(|&(id, hull)| {
        // One that is not in the world waits on: a point_template may still spawn it.
        if scene.states[id].killed {
            return true;
        }
        let from = scene.states[id].origin;
        let query = Query {
            contents_mask: SOLID_MASK,
            excluded_entities: &[id],
            ..Default::default()
        };
        let floor = physics.npc_trace_hull(from, from - Vec3::Z * DROP, hull, query);
        if floor.trace.start_solid {
            return false;
        }
        if floor.trace.fraction < 1. {
            scene.states[id].origin.z -= DROP * floor.trace.fraction;
        } else {
            scene.remove_entity(id);
        }
        false
    });
    scene.aftermath.placed = placed;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::awakening::physics_step;
    use modkit_core::{animation::Rig, Entity, PhysicsSolid};

    /// A floor whose top is at 0 and two items over it: a suit at `suit` and a battery 40 up.
    fn world(suit: Vec3) -> World {
        let mut world = crate::physics::tests::native_prop_world();
        let mut battery = world.model_instances.remove(0);
        battery.angles = Vec3::ZERO;
        battery.kind = "item_battery".into();
        battery.origin = Vec3::new(200., 0., 40.);
        battery.entity = Some(0);
        let mut standing = battery.clone();
        standing.kind = "item_suit".into();
        standing.model = "synthetic_suit.mdl".into();
        standing.origin = suit;
        standing.entity = Some(1);
        let (from, to) = (battery.asset_key(), standing.asset_key());
        world
            .model_assets
            .insert(to.clone(), world.model_assets[&from].clone());
        world.model_physics.insert(from, PhysicsSolid::default());
        let rig = Rig {
            view_bounds: (Vec3::new(-8., -12., -0.5), Vec3::new(8., 12., 64.)),
            ..Default::default()
        };
        world.rigs.insert(to, rig);
        world.entities = [&battery, &standing]
            .map(|i| Entity {
                properties: vec![
                    ("classname".into(), i.kind.clone()),
                    (
                        "origin".into(),
                        format!("{} {} {}", i.origin.x, i.origin.y, i.origin.z),
                    ),
                ],
            })
            .to_vec();
        world.model_instances = vec![battery, standing];
        world.brushes = vec![crate::physics::tests::bounds_brush(
            Vec3::new(-500., -500., -16.),
            Vec3::new(500., 500., 0.),
        )];
        world
    }

    #[test]
    fn an_item_without_physics_is_put_on_the_floor_and_stays() {
        let world = world(Vec3::new(0., 0., 9.));
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        assert!(physics.entity_body(0).is_some());
        assert!(physics.entity_body(1).is_none());
        // A point_template holds it back at first.
        scene.states[1].killed = true;
        physics_step(&world, &mut scene, &mut physics, 0.015);
        assert_eq!(scene.states[1].origin.z, 9.);
        scene.states[1].killed = false;
        for _ in 0..20 {
            physics_step(&world, &mut scene, &mut physics, 0.015);
            // Its box reaches 0.5 below its origin.
            assert!((scene.states[1].origin - Vec3::Z * 0.5).length() < 0.05);
        }
        assert!(!scene.states[1].killed);
    }

    #[test]
    fn a_standing_item_with_no_floor_goes_and_one_inside_the_ground_stays() {
        for (at, killed) in [(Vec3::new(900., 0., 9.), true), (Vec3::Z * -8., false)] {
            let world = world(at);
            let mut scene = Scene::new(&world);
            let mut physics = Physics::new(&world);
            physics_step(&world, &mut scene, &mut physics, 0.015);
            assert_eq!(scene.states[1].killed, killed, "{at}");
            assert_eq!(scene.states[1].origin, at);
        }
    }
}
