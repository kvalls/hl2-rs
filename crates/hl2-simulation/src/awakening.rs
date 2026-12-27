//! OnAwakened: a prop made asleep tells once when something first moves it (Source SDK
//! server/props.cpp CPhysicsProp::VPhysicsUpdate and physobj.cpp CPhysBox::VPhysicsUpdate).
//! Not modeled: a func_physbox also uses its `target`.
use crate::{entities::Scene, physics::Physics};
use modkit_core::{Entity, World};

/// The props that have not told yet.
#[derive(Default)]
pub struct Asleep {
    /// How many of the world's entities were looked at (some are added while the game runs).
    seen: usize,
    waiting: Vec<usize>,
}

/// Whether the entity starts asleep (SF_PHYSPROP_START_ASLEEP, SF_PHYSBOX_ASLEEP) and tells.
fn tells(entity: &Entity) -> bool {
    let flag = match entity.class() {
        "func_physbox" => 0x1000,
        class if class.starts_with("prop_physics") => 1,
        _ => return false,
    };
    let flags = entity.get("spawnflags").and_then(|f| f.trim().parse().ok());
    flags.unwrap_or(0u32) & flag != 0
        && (entity.properties.iter()).any(|(key, _)| key.eq_ignore_ascii_case("OnAwakened"))
}

/// A physics step with what drives the vehicles; the props it wakes tell.
pub fn physics_step(world: &World, scene: &mut Scene, physics: &mut Physics, dt: f32) {
    scene.drive_vehicles(world, physics, dt);
    scene.haul_loads(physics);
    crate::item_floor::drop_items(world, scene, physics);
    physics.tick(dt);
    scene.crash_vehicles(world, physics);
    let mut asleep = std::mem::take(&mut scene.aftermath.asleep);
    let added = world.entities.iter().enumerate().skip(asleep.seen);
    asleep
        .waiting
        .extend(added.filter(|(_, e)| tells(e)).map(|(id, _)| id));
    asleep.seen = world.entities.len();
    asleep.waiting.retain(|&id| {
        // One that is not in the world waits on: a point_template may still spawn it.
        let woke = !scene.states[id].killed
            && (physics.entity_rest_state(id))
                .is_some_and(|(_, sleeping, moves)| moves && !sleeping);
        if woke {
            scene.fire(id, "OnAwakened", id);
        }
        !woke
    });
    scene.aftermath.asleep = asleep;
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn a_prop_made_asleep_tells_once_when_it_first_moves() {
        let mut world = crate::physics::tests::native_prop_world();
        world.model_instances[0].kind = "prop_physics".into();
        world.model_instances[0].entity = Some(0);
        let prop = |flags: &str| Entity {
            properties: vec![
                ("classname".into(), "prop_physics".into()),
                ("spawnflags".into(), flags.into()),
                ("OnAwakened".into(), "clip,Kill,,0,-1".into()),
            ],
        };
        // The second is awake from the start: it never tells.
        world.entities = vec![prop("1"), prop("0")];
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        let step = |scene: &mut Scene, physics: &mut Physics| {
            physics_step(&world, scene, physics, 0.015);
            scene.diagnostics.outputs_fired
        };
        // A point_template holds it back at first (d1_trainstation_01's second suitcase).
        scene.states[0].killed = true;
        for tick in 0..20 {
            scene.states[0].killed &= tick < 10;
            assert_eq!(step(&mut scene, &mut physics), 0);
        }
        physics.add_entity_velocity(0, Vec3::X * 60., Vec3::ZERO);
        for _ in 0..20 {
            assert_eq!(step(&mut scene, &mut physics), 1);
        }
    }
}
