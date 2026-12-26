//! Queue only class-specific inputs for the physics stage. Common inputs such
//! as Kill and SetParent must still pass through the shared dispatcher.
use super::{Delivery, Scene};

fn target(scene: &Scene, d: &Delivery) -> Option<usize> {
    let mut lookup = d.pending.clone();
    lookup.target = d.pending.parameter.trim().to_owned();
    if lookup.target.is_empty() {
        return None;
    }
    scene
        .targets(d.world, &lookup)
        .into_iter()
        .find(|&id| id == usize::MAX || scene.states.get(id).is_some_and(|state| !state.killed))
}

pub(super) fn entity_maker(scene: &mut Scene, d: &Delivery) -> bool {
    match d.input {
        "forcespawn" => scene.entity_maker_inputs.push((d.id, None)),
        "forcespawnatentityorigin" => {
            if let Some(id) = target(scene, d) {
                scene.entity_maker_inputs.push((d.id, Some(id)));
            }
        }
        _ => return false,
    }
    true
}

pub(super) fn canister(scene: &mut Scene, d: &Delivery) -> bool {
    match d.input {
        "firecanister" | "opencanister" | "stopsmoke" | "spawnheadcrabs" => {
            scene.canister_inputs.push((d.id, d.input.into()));
            true
        }
        _ => false,
    }
}

pub(super) fn launcher(scene: &mut Scene, d: &Delivery) -> bool {
    let enemy = match d.input {
        "setenemyentity" => target(scene, d),
        "turnon" | "turnoff" | "loscheckon" | "loscheckoff" | "clearenemyentity" | "fireonce" => {
            None
        }
        _ => return false,
    };
    scene.launcher_inputs.push((d.id, d.input.into(), enemy));
    true
}

/// A combine ball generator's or launcher's Enable, Disable and LaunchBall.
pub(super) fn combine_balls(scene: &mut Scene, d: &Delivery) -> bool {
    scene.ball_spawner_input(d.world, d.id, d.input)
}
