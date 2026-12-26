//! The smoke of `func_smokevolume`, the trails of `env_effectscript` and the glow of the
//! Citadel's energy cores: one mesh for each material of an entity that shows, made anew every
//! frame as all of it moves and faces the view.
use super::{EffectMaterial, Effects, quads::corners_mesh};
use crate::{gameplay::Gameplay, simulation::Simulation};
use bevy::camera::primitives::MeshAabb;
use bevy::prelude::{
    Assets, Commands, Entity, Handle, Mesh, Mesh3d, MeshMaterial3d, Transform, Visibility,
};
use hl2_simulation::map_effects::{
    Corner,
    scripted_effects::ScriptedEffects,
    smoke_volume::{Eye, Sheet, SmokeVolumes},
};
type Draw = (Entity, Handle<Mesh>);

#[derive(Default)]
pub(super) struct Smoke {
    /// The map's volumes, from its first frame on.
    volumes: Option<SmokeVolumes>,
    pub(super) scripted: ScriptedEffects,
    draws: Vec<Draw>,
}

impl Smoke {
    pub(super) fn new(scripted: ScriptedEffects) -> Self {
        Self {
            scripted,
            ..Default::default()
        }
    }
}

pub(super) fn present(
    game: &Gameplay,
    sim: &Simulation,
    effects: &mut Effects,
    forward: glam::Vec3,
    (commands, meshes): (&mut Commands, &mut Assets<Mesh>),
) {
    let (scene, world) = (&game.scene, &game.world);
    let Effects {
        smoke,
        materials,
        source,
        ..
    } = effects;
    let volumes = (smoke.volumes).get_or_insert_with(|| SmokeVolumes::new(scene, world));
    volumes.update(scene, world, &sim.physics);
    let view = super::frame_quads::facing(game, (sim.view_origin().to_array(), forward));
    let eye = Eye {
        position: view.eye,
        forward: view.up.cross(view.right),
        right: view.right,
        up: view.up,
    };
    let mut used = 0;
    let draws = &mut smoke.draws;
    let mut show = |material: &str, corners: &[Corner]| {
        let Some(material) = materials.get(material).filter(|_| !corners.is_empty()) else {
            return;
        };
        let old = draws.get(used).cloned();
        let shown = draw(commands, meshes, material, corners_mesh(corners), old);
        if used == draws.len() {
            draws.push(shown);
        }
        used += 1;
    };
    for (_, material, sheets) in volumes.draws(scene, eye) {
        let corners: Vec<_> = sheets.iter().flat_map(Sheet::corners).collect();
        show(material, &corners);
    }
    for ((_, material), corners) in smoke.scripted.trails(eye) {
        let look = source.sprites.get(material).map(|sprite| sprite.look);
        let picture = look.unwrap_or_default().frame(material, scene.time);
        show(&picture, &corners);
    }
    for ((_, material), corners) in scene.map_effects.cores.sprites(view) {
        show(material, &corners);
    }
    for (draw, _) in &smoke.draws[used..] {
        if let Ok(mut draw) = commands.get_entity(*draw) {
            draw.insert(Visibility::Hidden);
        }
    }
}

/// Shows a mesh, in the draw that this entity had before if there is one.
fn draw(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: &Handle<EffectMaterial>,
    mesh: Mesh,
    old: Option<Draw>,
) -> Draw {
    let bounds = mesh.get_aabb();
    let (entity, handle) = match old {
        Some((entity, handle)) => {
            if let Some(mut old) = meshes.get_mut(&handle) {
                *old = mesh;
            }
            (entity, handle)
        }
        None => {
            let handle = meshes.add(mesh);
            let draw = (
                crate::campaign::MapOwned,
                Mesh3d(handle.clone()),
                Transform::IDENTITY,
            );
            (commands.spawn(draw).id(), handle)
        }
    };
    if let (Some(bounds), Ok(mut draw)) = (bounds, commands.get_entity(entity)) {
        draw.insert((
            bounds,
            Visibility::Visible,
            MeshMaterial3d(material.clone()),
        ));
    }
    (entity, handle)
}
