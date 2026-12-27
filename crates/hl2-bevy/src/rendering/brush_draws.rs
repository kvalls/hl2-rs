//! Draws of a brush entity created after the map loaded: one mesh per material and lightmap
//! page of its brush model, local to the entity like a map brush entity's, with the components
//! that follow the entity's pose and hide it when killed. Faces on a page of the map's show its
//! baked light wherever the entity goes, as a map brush entity's do; the others are lit per
//! entity like a model.

use super::cubemaps::ModelCubemaps;
use super::lightstyles::LightmapPages;
use super::{
    Batch, DrawTriangles, ModelCache, SourceEntity, SourceMaterial, WorldMaterials, face_split,
    lod, runtime, world_edits,
};
use crate::gameplay::Gameplay;
use bevy::ecs::system::SystemParam;
use bevy::prelude::{
    Assets, Commands, Component, Entity, Handle, Image, Mesh, Mesh3d, MeshMaterial3d, Name, Query,
    Res, ResMut, Transform,
};

/// The map's textures and lightmap pages, for faces with baked light.
#[derive(SystemParam)]
pub(crate) struct BakedLight<'w> {
    textures: Option<Res<'w, WorldMaterials>>,
    pages: Option<Res<'w, LightmapPages>>,
    cubemaps: Option<Res<'w, ModelCubemaps>>,
}

impl BakedLight<'_> {
    /// The sample faces of entity `id` reflect: the one near its place in the map, kept as it
    /// moves, as a map brush entity's.
    fn sample(&self, world: &modkit_core::World, id: usize) -> Option<Handle<Image>> {
        let sample = self.cubemaps.as_ref()?.pick(world.entities[id].origin())?;
        Some(sample.1)
    }
}

/// The lightmap page a runtime brush draw shows.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BakedPage(usize);

/// A brush model's batches by material and lightmap page.
fn batches(
    surfaces: &[modkit_core::Surface],
    cache: &ModelCache,
    entity: (&modkit_core::World, usize),
) -> Vec<(String, Option<BakedPage>, Batch)> {
    let mut pages = std::collections::BTreeMap::<Option<usize>, Vec<modkit_core::Surface>>::new();
    for surface in surfaces {
        let page = pages.entry(surface.lightmap).or_default();
        page.push(surface.clone());
    }
    let batches = pages.into_iter().flat_map(|(page, surfaces)| {
        let own = face_split::model_batches(&surfaces, 1., cache, entity, true);
        own.into_iter()
            .map(move |(name, batch)| (name, page.map(BakedPage), batch))
    });
    batches.collect()
}

/// Spawns the draws of runtime brush entity `id`; returns how many. Its materials must be
/// in (`ModelCache::definitions`).
pub(crate) fn build_brush_draws(
    commands: &mut Commands,
    (meshes, materials): (&mut Assets<Mesh>, &mut Assets<SourceMaterial>),
    (cache, baked): (&ModelCache, &BakedLight),
    world: &modkit_core::World,
    (id, transform): (usize, Transform),
) -> usize {
    let Some(model) = brush_model(world, id) else {
        return 0;
    };
    let mut shared = lod::SharedLevels::for_map(&cache.faces);
    let modulation = super::entity_modulation(world, id);
    let batches = batches(&model.surfaces, cache, (world, id));
    let count = batches.len();
    for (name, page, batch) in batches {
        let fallback = super::MaterialData::default();
        let definition = cache.definitions.get(&name).unwrap_or(&fallback);
        let map = page.zip(baked.textures.as_ref().zip(baked.pages.as_ref()));
        let lit = map.is_none() && !definition.unlit && !definition.camera;
        let mut material = match map {
            Some((BakedPage(page), (textures, pages))) => {
                let shown = (name.as_str(), definition);
                let mut material = textures.world_material(cache, pages, shown, Some(page));
                super::material::apply_entity_modulation(&mut material, modulation);
                material
            }
            None => runtime::draw_material(cache, definition, lit, modulation),
        };
        if !lit
            && cache.reflects(definition)
            && let Some(cube) = baked.sample(world, id)
        {
            super::retune::show_sample(&mut material, definition, cache, cube);
        }
        let material = materials.add(material);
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
        super::map_draw::insert_order(&mut draw, &name, definition);
        if let Some(page) = page {
            draw.insert(page);
        }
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
    draws: Query<(Entity, &SourceEntity, &Name, &Mesh3d, Option<&BakedPage>)>,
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
        let batches = batches(surfaces, &cache, (&game.world, id));
        let own: Vec<_> = draws.iter().filter(|d| d.1.0 == id).collect();
        let drawn = |name: &String, page: Option<BakedPage>| {
            let same = |d: &&(_, _, &Name, _, Option<&BakedPage>)| {
                d.2.as_str() == name && d.4.copied() == page
            };
            own.iter().find(same)
        };
        if own.len() == batches.len() && batches.iter().all(|b| drawn(&b.0, b.1).is_some()) {
            for (name, page, batch) in batches {
                if let Some((entity, _, _, mesh, _)) = drawn(&name, page) {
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

    /// Faces on a lightmap page draw apart from those lit like a model, one draw per page.
    #[test]
    fn batches_follow_material_and_page() {
        let mut cache = ModelCache::default();
        cache.definitions.insert("a".into(), Default::default());
        let on = |page| Surface {
            lightmap: page,
            ..face("a", 8.)
        };
        let surfaces = [on(Some(1)), on(None), on(Some(2)), on(Some(1))];
        let world = modkit_core::World::default();
        let batches = batches(&surfaces, &cache, (&world, 0));
        let drawn: Vec<_> = batches
            .iter()
            .map(|(_, page, batch)| (page.map(|p| p.0), batch.indices.len() / 3))
            .collect();
        assert_eq!(drawn, [(None, 1), (Some(1), 2), (Some(2), 1)]);
    }

    /// A face with baked light takes the entity's colour and opacity as one lit like a model does,
    /// and a see-through one its place among the draws behind refracting glass.
    #[test]
    fn baked_faces_take_the_entity_colour_and_opacity() {
        use super::super::{main_pass::RefractionOrder, material::UploadedTextures};
        let mut surface = face("pane", 8.);
        surface.lightmap = Some(0);
        let model = BrushModel {
            id: 1,
            surfaces: vec![surface],
            brushes: Vec::new(),
            mins: Vec3::ZERO,
            maxs: Vec3::ZERO,
        };
        let keys = [
            ("model", "*1"),
            ("rendercolor", "255 0 0"),
            ("rendermode", "2"),
            ("renderamt", "51"),
        ];
        let keys = keys.map(|(k, v)| (k.to_owned(), v.to_owned()));
        let map = modkit_core::World {
            entities: vec![modkit_core::Entity {
                properties: keys.to_vec(),
            }],
            brush_models: vec![model],
            ..Default::default()
        };
        let mut app = World::new();
        let mut images = Assets::<Image>::default();
        app.insert_resource(super::super::lightstyles::upload(&map, &mut images));
        app.insert_resource(images);
        app.init_resource::<Assets<Mesh>>();
        app.init_resource::<Assets<SourceMaterial>>();
        let sampling = (hl2_ui::config::Filtering::Trilinear, false);
        let uploaded = UploadedTextures::default();
        app.insert_resource(WorldMaterials::new(uploaded, &Handle::default(), sampling));
        let mut cache = ModelCache::default();
        let pane = super::super::MaterialData {
            translucent: true,
            ..Default::default()
        };
        cache.definitions.insert("pane".into(), pane);
        let build = move |mut commands: Commands,
                          mut meshes: ResMut<Assets<Mesh>>,
                          mut materials: ResMut<Assets<SourceMaterial>>,
                          baked: BakedLight| {
            let assets = (&mut *meshes, &mut *materials);
            let at = (0, Transform::IDENTITY);
            build_brush_draws(&mut commands, assets, (&cache, &baked), &map, at)
        };
        assert_eq!(app.run_system_once(build).unwrap(), 1);
        let mut draws = app.query::<(&MeshMaterial3d<SourceMaterial>, &RefractionOrder)>();
        let (material, order) = draws.single(&app).unwrap();
        assert!(matches!(order, RefractionOrder::BlendedSurface));
        let material = app.resource::<Assets<SourceMaterial>>().get(&material.0);
        assert_eq!(material.unwrap().tint.to_array(), [1., 0., 0., 0.2]);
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
