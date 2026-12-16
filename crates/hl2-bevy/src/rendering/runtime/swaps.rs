//! Runtime draw rebuilds: bodygroup swaps and model swaps despawn an entity's own draws
//! and rebuild them from the preloaded variant (extracted from `runtime` when the model
//! swap grew it past the architecture limits).
use super::super::{
    EyeMesh, ModelCache, NpcWeaponDraw, SourceEntity, SourceMaterial, build_model_draws,
    entity_transform,
};
use bevy::{
    asset::Assets,
    ecs::query::Has,
    prelude::{Commands, Entity, Mesh, Query, Res, ResMut},
};

type DrawQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static SourceEntity,
        Has<EyeMesh>,
        Has<NpcWeaponDraw>,
    ),
>;

/// The shared rebuild step: despawn the entity's own draws and rebuild them. Entities
/// with eye or bone-merged weapon draws, which `build_model_draws` does not make, are
/// refused (false).
struct Rebuild<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    materials: &'a mut Assets<SourceMaterial>,
    inverse_binds: &'a mut Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
    cache: &'a ModelCache,
}

impl<'a, 'w, 's> Rebuild<'a, 'w, 's> {
    fn new(
        commands: &'a mut Commands<'w, 's>,
        meshes: &'a mut Assets<Mesh>,
        materials: &'a mut Assets<SourceMaterial>,
        inverse_binds: &'a mut Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>,
        cache: &'a ModelCache,
    ) -> Self {
        Self {
            commands,
            meshes,
            materials,
            inverse_binds,
            cache,
        }
    }

    fn rebuild(
        &mut self,
        game: &crate::gameplay::Gameplay,
        draws: &DrawQuery<'_, '_>,
        world: &modkit_core::World,
        id: usize,
        body: Option<i32>,
    ) -> bool {
        let own: Vec<_> = draws.iter().filter(|d| d.1.0 == id).collect();
        if own.iter().any(|d| d.2 || d.3) {
            return false;
        }
        for draw in &own {
            self.commands.entity(draw.0).try_despawn();
        }
        let state = &game.scene.states[id];
        let transform = entity_transform(state.origin, state.rotation);
        build_model_draws(
            self.commands,
            (self.meshes, self.materials, self.inverse_binds),
            self.cache,
            world,
            id,
            transform,
            body,
        );
        true
    }
}

/// Miniature-skybox membership changes (SDK `EFL_IN_SKYBOX`): a canister in its
/// skybox flight segment draws on the miniature-sky layer (4) with `SkyDraw` and
/// no PVS culling; on conversion it returns to the world layer. Runs after
/// `swap_runtime_bodies` so rebuilt draws get the corrected components.
pub fn apply_skybox_layers(
    mut commands: Commands,
    mut game: ResMut<crate::gameplay::Gameplay>,
    draws: DrawQuery<'_, '_>,
) {
    let changed = game.scene.canisters.take_skybox_changes();
    for (id, in_skybox) in changed {
        for draw in draws.iter().filter(|d| d.1.0 == id) {
            let mut entity = commands.entity(draw.0);
            if in_skybox {
                entity
                    .insert((
                        bevy::camera::visibility::RenderLayers::layer(4),
                        crate::sky::SkyDraw,
                    ))
                    .remove::<crate::visibility::PvsDraw>();
            } else {
                entity
                    .insert(crate::visibility::PvsDraw::default())
                    .remove::<crate::sky::SkyDraw>()
                    .remove::<bevy::camera::visibility::RenderLayers>();
            }
        }
    }
}

/// CBaseAnimating::SetBodygroup at runtime (DESIGN 14o session 38): an entity whose Scene
/// body differs from the one it is drawn with gets its draws (and GPU skeleton) rebuilt
/// from the preloaded variant. Entities with eye or bone-merged weapon draws, which
/// build_model_draws does not make, are refused and reported. Queued model swaps
/// (canister landing) rebuild the same way from the preloaded broken model.
pub fn swap_runtime_bodies(
    mut commands: Commands,
    mut game: ResMut<crate::gameplay::Gameplay>,
    draws: DrawQuery<'_, '_>,
    cache: Res<ModelCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SourceMaterial>>,
    mut inverse_binds: ResMut<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>,
) {
    let changed: Vec<(usize, i32)> = game
        .scene
        .bodies
        .iter()
        .filter(|(id, body)| game.drawn_bodies.get(id) != Some(body))
        .map(|(id, body)| (*id, *body))
        .collect();
    let models: Vec<(usize, String)> = game
        .scene
        .model_swaps
        .iter()
        .filter(|(id, model)| game.drawn_models.get(*id) != Some(*model))
        .map(|(id, model)| (*id, model.clone()))
        .collect();
    if changed.is_empty() && models.is_empty() {
        return;
    }
    let world = game.world.clone();
    let mut rebuild = Rebuild::new(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut inverse_binds,
        &cache,
    );
    for (id, body) in changed {
        game.drawn_bodies.insert(id, body);
        let Some(instance) = world.model_instances.iter().find(|i| i.entity == Some(id)) else {
            continue;
        };
        let key = modkit_core::ModelInstance {
            body,
            ..instance.clone()
        }
        .asset_key();
        if !world.model_assets.contains_key(&key) {
            game.body_swap_failures
                .push(format!("{id}: {key} not preloaded"));
            continue;
        }
        if rebuild.rebuild(&game, &draws, &world, id, Some(body)) {
            game.body_swaps += 1;
        } else {
            game.body_swap_failures
                .push(format!("{id}: eye or weapon draws"));
        }
    }
    for (id, model) in models {
        game.drawn_models.insert(id, model.clone());
        let Some(instance) = world.model_instances.iter().find(|i| i.entity == Some(id)) else {
            continue;
        };
        let candidate = modkit_core::ModelInstance {
            model: model.clone(),
            ..instance.clone()
        };
        let key = candidate.asset_key();
        if !world.model_assets.contains_key(&key) {
            game.body_swap_failures
                .push(format!("{id}: {key} not preloaded (model swap)"));
            continue;
        }
        if std::sync::Arc::strong_count(&game.world) > 1 {
            game.world_copies += 1;
        }
        let swapped = std::sync::Arc::make_mut(&mut game.world);
        if let Some(inst) = swapped
            .model_instances
            .iter_mut()
            .find(|i| i.entity == Some(id))
        {
            inst.model = model;
        }
        let world = game.world.clone();
        if rebuild.rebuild(&game, &draws, &world, id, None) {
            game.body_swaps += 1;
        } else {
            game.body_swap_failures
                .push(format!("{id}: eye or weapon draws (model swap)"));
        }
    }
}
