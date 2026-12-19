//! Draws of a brush entity created after the map loaded: one mesh per material of its brush
//! model, local to the entity like a map brush entity's, lit per entity like a model (it has
//! no baked lightmap), with the components that follow the entity's pose and hide it when
//! killed.

use super::{
    DrawTriangles, ModelCache, SourceEntity, SourceMaterial, face_split, lod, runtime, world_edits,
};
use crate::gameplay::Gameplay;
use bevy::prelude::{
    Assets, Commands, Entity, Mesh, Mesh3d, MeshMaterial3d, Name, Query, Res, ResMut, Transform,
};

/// Spawns the draws of runtime brush entity `id`; returns how many. Its materials must be
/// in (`ModelCache::definitions`).
pub(crate) fn build_brush_draws(
    commands: &mut Commands,
    (meshes, materials): (&mut Assets<Mesh>, &mut Assets<SourceMaterial>),
    cache: &ModelCache,
    world: &modkit_core::World,
    (id, transform): (usize, Transform),
) -> usize {
    let Some(model) = brush_model(world, id) else {
        return 0;
    };
    let mut shared = lod::SharedLevels::for_map(&cache.faces);
    let modulation = super::entity_modulation(world, id);
    let batches = face_split::model_batches(&model.surfaces, 1., cache, (world, id), true);
    let count = batches.len();
    for (name, batch) in batches {
        let fallback = super::MaterialData::default();
        let definition = cache.definitions.get(&name).unwrap_or(&fallback);
        let lit = !definition.unlit && !definition.camera;
        let material = materials.add(runtime::draw_material(cache, definition, lit, modulation));
        let triangles = batch.indices.len() / 3;
        let mesh = shared.mesh_for_draw(batch, &name, None, meshes, true);
        let mut draw = commands.spawn((
            crate::campaign::MapOwned,
            Name::new(name.clone()),
            Mesh3d(mesh),
            MeshMaterial3d(material),
            transform,
            SourceEntity(id),
            crate::visibility::PvsDraw::default(),
            DrawTriangles(triangles),
        ));
        if lit {
            let lighting = super::lighting::ModelLit::new(
                Some(id),
                String::new(),
                1.,
                definition.half_lambert,
            );
            draw.insert(lighting.reflecting(cache.reflects(definition)));
        }
    }
    count
}

/// The brush model entity `id` names.
pub(crate) fn brush_model(
    world: &modkit_core::World,
    id: usize,
) -> Option<&modkit_core::BrushModel> {
    let model = world.entities[id].get("model")?.strip_prefix('*')?;
    let model = model.parse::<usize>().ok()?;
    world.brush_models.iter().find(|b| b.id == model)
}

/// Draws the brush entities placed or reshaped since the last frame
/// (`Gameplay::insert_brush_entity`, `reshape_brush_entity`): each draw's mesh is rebuilt in
/// place, keeping its material and light. An entity whose materials changed, or without draws,
/// gets new ones instead. One that shows a material still loading (`runtime_materials`) keeps
/// its old draws until it is in. Runs before `runtime_props::poll`, which makes new draws;
/// frames without a change do nothing.
pub(crate) fn refresh_brush_draws(
    mut commands: Commands,
    mut game: ResMut<Gameplay>,
    cache: Option<Res<ModelCache>>,
    mut meshes: ResMut<Assets<Mesh>>,
    draws: Query<(Entity, &SourceEntity, &Name, &Mesh3d)>,
) {
    if game.brush_reshapes.is_empty() {
        return;
    }
    let reshaped = std::mem::take(&mut game.brush_reshapes);
    let Some(cache) = cache else {
        return;
    };
    let killed = |id: usize| game.scene.states.get(id).is_some_and(|s| s.killed);
    let ready = |id: &usize| {
        let surfaces = brush_model(&game.world, *id).map_or(&[][..], |m| &m.surfaces);
        (surfaces.iter()).all(|s| cache.definitions.contains_key(&s.material))
    };
    let live = reshaped.into_iter().filter(|&id| !killed(id));
    let (reshaped, waiting): (Vec<usize>, Vec<usize>) = live.partition(ready);
    game.brush_reshapes = waiting;
    for id in reshaped {
        // Not drawn yet: its first draws will have the new shape.
        if game.model_draws.contains(&id) {
            continue;
        }
        let surfaces = brush_model(&game.world, id).map_or(&[][..], |m| &m.surfaces);
        let batches = face_split::model_batches(surfaces, 1., &cache, (&game.world, id), true);
        let own: Vec<_> = draws.iter().filter(|d| d.1.0 == id).collect();
        let drawn = |name: &String| own.iter().find(|d| d.2.as_str() == name);
        if own.len() == batches.len() && batches.iter().all(|(name, _)| drawn(name).is_some()) {
            for (name, batch) in batches {
                if let Some((entity, _, _, mesh)) = drawn(&name) {
                    let target = (*entity, None, mesh.0.clone());
                    world_edits::replace(&mut commands, &mut meshes, &target, batch);
                }
            }
        } else {
            for (entity, ..) in own {
                commands.entity(entity).try_despawn();
            }
            game.model_draws.push(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::World;
    use glam::Vec3;
    use modkit_core::{BrushModel, Surface, Vertex};

    fn face(material: &str, size: f32) -> Surface {
        let corner = |x: f32, y: f32| Vertex {
            position: Vec3::new(x, y, 0.),
            uv: Default::default(),
            color: [255; 4],
            light_uv: Default::default(),
            skin: None,
            normal: Vec3::Z,
        };
        Surface {
            background: false,
            material: material.into(),
            vertices: vec![corner(0., 0.), corner(size, 0.), corner(0., size)],
            indices: vec![0, 1, 2],
            lightmap: None,
            flex_source: None,
        }
    }

    /// A reshaped brush keeps its draws, with the new shape in the same mesh; one whose
    /// materials changed loses them and queues new ones.
    #[test]
    fn a_reshape_redraws_in_place_and_new_materials_queue_new_draws() {
        let model = BrushModel {
            id: 1,
            surfaces: vec![face("a", 64.)],
            brushes: Vec::new(),
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        let mut game = Gameplay::synthetic(modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: vec![("model".into(), "*1".into())],
            }],
            brush_models: vec![model],
            ..Default::default()
        });
        game.brush_reshapes = vec![0];
        let mut app = World::new();
        app.init_resource::<Assets<Mesh>>();
        let mut cache = ModelCache::default();
        cache.definitions.insert("a".into(), Default::default());
        app.insert_resource(cache);
        let mut old = face_split::model_batches(
            &[face("a", 8.)],
            1.,
            app.resource::<ModelCache>(),
            (&game.world, 0),
            true,
        );
        let old = old.remove(0).1.mesh();
        let mesh = app.resource_mut::<Assets<Mesh>>().add(old);
        let draw = app
            .spawn((SourceEntity(0), Name::new("a"), Mesh3d(mesh.clone())))
            .id();
        app.insert_resource(game);
        app.run_system_once(refresh_brush_draws).unwrap();
        let bounds = app.get::<bevy::camera::primitives::Aabb>(draw).unwrap();
        assert_eq!(bounds.half_extents.max_element(), 32.);
        assert_eq!(app.get::<Mesh3d>(draw).unwrap().0, mesh);
        assert!(app.resource::<Gameplay>().model_draws.is_empty());

        let mut game = app.resource_mut::<Gameplay>();
        game.brush_reshapes = vec![0];
        let world = std::sync::Arc::get_mut(&mut game.world).unwrap();
        world.brush_models[0].surfaces[0].material = "b".into();
        app.run_system_once(refresh_brush_draws).unwrap();
        assert!(app.get_entity(draw).is_ok(), "\"b\" is not loaded yet");
        assert_eq!(app.resource::<Gameplay>().brush_reshapes, [0]);
        let mut cache = app.resource_mut::<ModelCache>();
        cache.definitions.insert("b".into(), Default::default());
        app.run_system_once(refresh_brush_draws).unwrap();
        assert!(app.get_entity(draw).is_err());
        assert!(app.resource::<Gameplay>().brush_reshapes.is_empty());
        assert_eq!(app.resource::<Gameplay>().model_draws, [0]);
    }
}
