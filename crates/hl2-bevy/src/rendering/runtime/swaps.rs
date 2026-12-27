//! Runtime draw rebuilds: bodygroup swaps and model swaps despawn an entity's own draws
//! and rebuild them from the preloaded variant (extracted from `runtime` when the model
//! swap grew it past the architecture limits).
use super::super::{
    EyeMesh, Look, ModelCache, NpcWeaponDraw, SourceEntity, SourceMaterial, build_model_draws,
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

fn look(scene: &hl2_simulation::entities::Scene, id: usize) -> Look {
    Look {
        body: scene.bodies.get(&id).copied(),
        skin: scene.skins.get(&id).copied(),
    }
}

/// Why a rebuild refused: `Retry` is a transient preload miss (the late
/// precache may still land it); `Permanent` failures are remembered so they
/// are not retried and logged every frame.
enum SwapError {
    Retry(String),
    Permanent(String),
}

/// The shared rebuild step: despawn the entity's own draws and rebuild them. Entities
/// with eye or bone-merged weapon draws, which `build_model_draws` does not make, are
/// refused before mutating the model instance.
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
        game: &mut crate::gameplay::Gameplay,
        draws: &DrawQuery<'_, '_>,
        id: usize,
    ) -> Result<(), SwapError> {
        let look = look(&game.scene, id);
        let model = game.scene.model_swaps.get(&id);
        let index = game
            .world
            .model_instances
            .iter()
            .position(|i| i.entity == Some(id))
            .ok_or_else(|| SwapError::Permanent(format!("{id}: no model instance")))?;
        let instance = &game.world.model_instances[index];
        let mut candidate = look.of(instance);
        if let Some(model) = model {
            candidate.model.clone_from(model);
        }
        let key = candidate.asset_key();
        if !game.world.model_assets.contains_key(&key) {
            return Err(SwapError::Retry(key));
        }
        let own: Vec<_> = draws.iter().filter(|d| d.1.0 == id).collect();
        if own.iter().any(|d| d.2 || d.3) {
            return Err(SwapError::Permanent(format!("{id}: eye or weapon draws")));
        }
        // Keep the spawn body for animation and apply the requested model only
        // after validation. Holding an Arc clone here forces a full map copy.
        let previous = if candidate.model != instance.model {
            if std::sync::Arc::strong_count(&game.world) > 1 {
                game.world_copies += 1;
            }
            let instance = &mut std::sync::Arc::make_mut(&mut game.world).model_instances[index];
            Some(std::mem::replace(&mut instance.model, candidate.model))
        } else {
            None
        };
        let state = &game.scene.states[id];
        let transform = entity_transform(state.origin, state.rotation);
        let count = build_model_draws(
            self.commands,
            (self.meshes, self.materials, self.inverse_binds),
            self.cache,
            &game.world,
            id,
            transform,
            look,
        );
        if count == 0 {
            if let Some(model) = previous {
                std::sync::Arc::make_mut(&mut game.world).model_instances[index].model = model;
            }
            return Err(SwapError::Permanent(format!("{id}: no draws for {key}")));
        }
        for draw in &own {
            self.commands.entity(draw.0).try_despawn();
        }
        Ok(())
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
/// (canister landing) rebuild the same way from the preloaded broken model, and so does a
/// skin given by the Skin input.
pub fn swap_runtime_bodies(
    mut commands: Commands,
    mut game: ResMut<crate::gameplay::Gameplay>,
    draws: DrawQuery<'_, '_>,
    cache: Res<ModelCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SourceMaterial>>,
    mut inverse_binds: ResMut<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>,
) {
    // Commands are deferred. Two rebuilds for a single id would both
    // despawn the same old draws and leave both replacements visible.
    let changed: std::collections::BTreeSet<usize> = game
        .scene
        .bodies
        .iter()
        .map(|(&id, _)| id)
        .chain(game.scene.skins.keys().copied())
        .filter(|&id| game.drawn_looks.get(&id) != Some(&look(&game.scene, id)))
        .chain(
            game.scene
                .model_swaps
                .iter()
                .filter(|(id, model)| game.drawn_models.get(*id) != Some(*model))
                .map(|(&id, _)| id),
        )
        .chain(
            game.pending_swaps
                .iter()
                .filter_map(|(&id, key)| game.world.model_assets.contains_key(key).then_some(id)),
        )
        .collect();
    if changed.is_empty() {
        return;
    }
    let mut rebuild = Rebuild::new(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut inverse_binds,
        &cache,
    );
    for id in changed {
        // A new request supersedes any missing key for this entity.
        game.pending_swaps.remove(&id);
        let look = look(&game.scene, id);
        if look != Look::default() {
            game.drawn_looks.insert(id, look);
        }
        if let Some(model) = game.scene.model_swaps.get(&id).cloned() {
            game.drawn_models.insert(id, model);
        }
        match rebuild.rebuild(&mut game, &draws, id) {
            Ok(()) => game.body_swaps += 1,
            Err(SwapError::Permanent(message)) => game.body_swap_failures.push(message),
            Err(SwapError::Retry(key)) => {
                game.body_swap_failures
                    .push(format!("{id}: {key} not preloaded"));
                game.pending_swaps.insert(id, key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Assets, Mesh, ModelCache, SourceEntity, SourceMaterial, swap_runtime_bodies};
    use crate::gameplay::Gameplay;
    use bevy::prelude::{App, Update};
    use glam::{Vec2, Vec3};
    use modkit_core::{Surface, Vertex, World};

    fn after_asset() -> Vec<Surface> {
        vec![Surface {
            background: false,
            material: "test".into(),
            vertices: [Vec3::ZERO, Vec3::X, Vec3::Y]
                .map(|position| Vertex {
                    position,
                    uv: Vec2::ZERO,
                    light_uv: Vec2::ZERO,
                    normal: Vec3::Z,
                    skin: None,
                    color: [255; 4],
                })
                .to_vec(),
            indices: vec![0, 1, 2],
            lightmap: None,
            flex_source: None,
        }]
    }

    fn swap_app(preloaded: bool) -> App {
        let mut world = World::default();
        world.entities.push(modkit_core::Entity {
            properties: vec![("classname".into(), "prop_dynamic".into())],
        });
        world.model_instances.push(modkit_core::ModelInstance {
            model: "before.mdl".into(),
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            scale: 1.,
            entity: Some(0),
            skin: 0,
            body: 0,
            kind: "prop_dynamic".into(),
            background: false,
            solid: false,
            solid_mode: None,
            look: String::new(),
        });
        if preloaded {
            world
                .model_assets
                .insert("after.mdl#0@1".into(), after_asset());
        }
        let mut game = Gameplay::synthetic(world);
        game.scene.model_swaps.insert(0, "after.mdl".into());
        game.scene.bodies.insert(0, 1);
        let mut app = App::new();
        app.insert_resource(game)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<SourceMaterial>>()
            .init_resource::<Assets<bevy::mesh::skinning::SkinnedMeshInverseBindposes>>()
            .init_resource::<ModelCache>()
            .add_systems(Update, swap_runtime_bodies);
        app
    }

    #[test]
    fn simultaneous_model_and_body_changes_rebuild_once_without_copying_the_world() {
        let mut app = swap_app(true);
        app.update();
        app.update();
        let game = app.world().resource::<Gameplay>();
        assert!(
            game.body_swap_failures.is_empty(),
            "{:?}",
            game.body_swap_failures
        );
        assert_eq!(game.body_swaps, 1);
        assert_eq!(game.world_copies, 0);
        assert_eq!(game.world.model_instances[0].model, "after.mdl");
        assert_eq!(game.world.model_instances[0].body, 0);
        let world = app.world_mut();
        assert_eq!(world.query::<&SourceEntity>().iter(world).count(), 1);
    }

    #[test]
    fn a_swap_before_its_preload_retries_until_the_asset_lands() {
        let mut app = swap_app(false);
        app.update();
        app.update();
        app.update();
        {
            let game = app.world().resource::<Gameplay>();
            assert_eq!(game.body_swaps, 0);
            // The missing preload is surfaced exactly once, not per frame.
            assert_eq!(
                game.body_swap_failures.len(),
                1,
                "{:?}",
                game.body_swap_failures
            );
            assert_eq!(game.pending_swaps[&0], "after.mdl#0@1");
        }
        {
            let mut game = app.world_mut().resource_mut::<Gameplay>();
            std::sync::Arc::make_mut(&mut game.world)
                .model_assets
                .insert("after.mdl#0@1".into(), after_asset());
        }
        app.update();
        let game = app.world().resource::<Gameplay>();
        assert_eq!(game.body_swaps, 1);
        assert_eq!(
            game.body_swap_failures.len(),
            1,
            "{:?}",
            game.body_swap_failures
        );
        assert_eq!(game.world.model_instances[0].model, "after.mdl");
        assert!(game.pending_swaps.is_empty());
    }

    #[test]
    fn a_new_body_supersedes_an_outstanding_preload() {
        let mut app = swap_app(false);
        app.update();
        {
            let mut game = app.world_mut().resource_mut::<Gameplay>();
            game.scene.bodies.insert(0, 2);
            std::sync::Arc::make_mut(&mut game.world)
                .model_assets
                .insert("after.mdl#0@2".into(), after_asset());
        }
        app.update();
        app.update();
        let game = app.world().resource::<Gameplay>();
        assert!(game.pending_swaps.is_empty());
        assert_eq!(game.body_swaps, 1);
        assert_eq!(game.drawn_looks[&0].body, Some(2));
    }

    #[test]
    fn a_new_skin_is_drawn_and_the_first_one_comes_back() {
        let mut app = swap_app(false);
        {
            let mut game = app.world_mut().resource_mut::<Gameplay>();
            game.scene.model_swaps.clear();
            game.scene.bodies.clear();
            let world = std::sync::Arc::make_mut(&mut game.world);
            for key in ["before.mdl#0", "before.mdl#2"] {
                world.model_assets.insert(key.into(), after_asset());
            }
        }
        for (skin, swaps) in [(2, 1), (2, 1), (0, 2)] {
            app.world_mut()
                .resource_mut::<Gameplay>()
                .scene
                .skins
                .insert(0, skin);
            app.update();
            let game = app.world().resource::<Gameplay>();
            assert!(game.body_swap_failures.is_empty());
            assert_eq!(game.body_swaps, swaps);
            let world = app.world_mut();
            assert_eq!(world.query::<&SourceEntity>().iter(world).count(), 1);
        }
    }
}
