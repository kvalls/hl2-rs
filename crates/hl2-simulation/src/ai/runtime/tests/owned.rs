//! Installed maps under the AI.
use super::*;

/// An installed map whose named NPCs are in the world.
pub(in crate::ai::runtime) fn owned_rig(name: &str, present: &[&str]) -> Rig {
    let game = source_assets::install::discover().unwrap();
    let vfs = source_assets::vpk::Vfs::mount(&game).unwrap();
    let data = std::fs::read(game.join(format!("hl2/maps/{name}.bsp"))).unwrap();
    let mut world = (source_assets::bsp::Bsp::parse(&data).unwrap())
        .world(name)
        .unwrap();
    source_assets::models::append_models(&mut world, &vfs);
    let guns = crate::npc_weapons::definitions(&vfs).unwrap();
    let guns: Vec<String> = guns.into_values().map(|gun| gun.world_model).collect();
    source_assets::models::append_rigs(&mut world, &vfs, &guns);
    let mut scene = Scene::new(&world);
    for (id, e) in world.entities.iter().enumerate() {
        if present.iter().any(|name| e.is_named(name)) {
            (scene.states[id].killed, scene.states[id].visible) = (false, true);
        }
    }
    let revision = u32::from_le_bytes(data[1032..1036].try_into().unwrap());
    let controller = crate::actors::prepare_npcs(&mut world, &vfs, name, revision, &scene);
    let mut ai = AiRuntime::new(&world, Some(&vfs));
    ai.enabled = true;
    Rig {
        physics: Physics::new(&world),
        controller,
        scene,
        ai,
        world,
    }
}
