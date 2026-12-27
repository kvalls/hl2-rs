use super::{PrepareContext, collect_map_batches, resolve_draws};
use crate::{
    Status,
    assets::{LoadedMap, MaterialData, cubemaps::Sample, self_illum},
    rendering::{
        Batch, MapGeometry, SourceMaterial, cubemaps::ModelCubemaps, material::UploadedTextures,
    },
};
use bevy::prelude::{Assets, Handle, Image, Mat4, Vec2, Vec3};
use modkit_core::{Surface, Vertex};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

fn sample_surface(material: &str) -> Surface {
    let vertex = |position, uv| Vertex {
        position,
        uv,
        color: [128, 64, 32, 200],
        light_uv: Vec2::ZERO,
        skin: None,
        normal: Vec3::Z,
    };
    Surface {
        background: false,
        material: material.into(),
        vertices: vec![
            vertex(Vec3::ZERO, Vec2::ZERO),
            vertex(Vec3::X, Vec2::X),
            vertex(Vec3::Y, Vec2::Y),
        ],
        indices: vec![0, 1, 2],
        lightmap: None,
        flex_source: None,
    }
}

fn cube_sample(origin: Vec3, label: &str) -> Sample {
    Sample {
        origin,
        path: format!("materials/maps/test/{label}.vtf"),
        cube: Arc::new(source_assets::vtf::Cube {
            size: 1,
            hdr: false,
            faces: std::array::from_fn(|_| vec![255; 4]),
            mips: Vec::new(),
        }),
    }
}

fn synthetic_loaded_map(
    world: modkit_core::World,
    materials: BTreeMap<String, MaterialData>,
    cubemaps: Vec<Sample>,
) -> LoadedMap {
    let vfs = Arc::new(
        source_assets::vpk::Vfs::mount_game(
            &std::env::temp_dir().join("hl2rs_envmap_unit_test_nonexistent"),
            "hl2",
        )
        .expect("empty vfs"),
    );
    let shadow_receivers = Arc::new(hl2_simulation::shadows::receivers::Receivers::new(
        &[],
        |_| true,
    ));
    LoadedMap {
        decal_layers: Vec::new(),
        load_timings: Default::default(),
        game: "hl2".into(),
        cubemaps,
        world: Arc::new(world),
        gameplay: crate::gameplay::Gameplay::synthetic(modkit_core::World::default()),
        hud: None,
        canvas: Default::default(),
        physics: None,
        audio: crate::audio::PreparedAudio::silent(),
        pending_audio: None,
        sky: None,
        effects: crate::effects::PreparedEffects::empty(),
        water: Default::default(),
        volume_fog: Vec::new(),
        details: Default::default(),
        ropes: Default::default(),
        gaze: BTreeMap::new(),
        flexes: BTreeMap::new(),
        eyes: BTreeMap::new(),
        bsp: source_assets::bsp::Bsp::empty(),
        revision: 0,
        materials,
        flashlight_cookie: None,
        shadow_receivers,
        texture_errors: Vec::new(),
        models: serde_json::Value::Null,
        vfs,
        geometry: None,
    }
}

fn empty_uploaded() -> UploadedTextures {
    UploadedTextures::default()
}

fn make_image_handles(n: usize) -> (Handle<Image>, Handle<Image>, Vec<Handle<Image>>) {
    let mut images = Assets::<Image>::default();
    let white = images.add(Image::default());
    let black_cube = images.add(crate::rendering::material::black_cube());
    let extra = (0..n).map(|_| images.add(Image::default())).collect();
    (white, black_cube, extra)
}

fn resolve_test_geometry(
    geometry: &mut MapGeometry,
    loaded: &LoadedMap,
    uploaded: &UploadedTextures,
    (white, black_cube, cubes): (&Handle<Image>, &Handle<Image>, &ModelCubemaps),
    plain_materials: bool,
) -> Assets<SourceMaterial> {
    let portal_windows = crate::rendering::portal_windows::PortalWindows::default();
    let cx = PrepareContext {
        loaded,
        cpu_skinning: false,
        portal_windows: &portal_windows,
        images: crate::rendering::draw_material::DrawImages {
            uploaded,
            lightmaps: &[],
            bump_lightmaps: &[],
            bump_fallback: white,
            white,
            black_cube,
            flashlight: white,
            missing: white,
            plain_materials,
            cubemaps: cubes,
        },
    };
    let mut mat_assets = Assets::<SourceMaterial>::default();
    let mut ecs_world = bevy::prelude::World::new();
    resolve_draws(
        geometry,
        &cx,
        &mut ecs_world.commands(),
        (&mut mat_assets, &mut Default::default()),
        &mut Assets::default(),
        &Status::default(),
    );
    mat_assets
}

fn load_owned_and_resolve(
    game: &str,
    map_name: &str,
) -> (
    LoadedMap,
    MapGeometry,
    Assets<SourceMaterial>,
    Handle<Image>,
) {
    let root = source_assets::install::discover().unwrap();
    let config = hl2_ui::config::Config::default();
    let mut map =
        crate::assets::load_with_config(&root, game, map_name, Default::default(), true, &config)
            .unwrap();
    let mut geometry = MapGeometry::build(&map, false, false);
    let image = Handle::default();
    let mut images = Assets::<Image>::default();
    let black_cube = images.add(crate::rendering::material::black_cube());
    let mut uploaded = crate::rendering::material::upload_map_textures(
        &mut map,
        &mut images,
        &image,
        (config.video.advanced.filtering, false),
        &image,
    );
    let cubes = crate::rendering::cubemaps::upload(
        &map.cubemaps,
        &mut images,
        &mut uploaded.handles,
        config.video.advanced.filtering,
    );
    let mat_assets = resolve_test_geometry(
        &mut geometry,
        &map,
        &uploaded,
        (&image, &black_cube, &cubes),
        false,
    );
    (map, geometry, mat_assets, black_cube)
}

#[test]
fn batch_append_clears_vertex_rgb_only_for_unlit_non_camera_materials() {
    let surf = sample_surface("test/mat");

    let mut unlit = Batch::default();
    let unlit_mat = MaterialData {
        unlit: true,
        camera_vertex_color: false,
        ..Default::default()
    };
    unlit.append(&surf, Mat4::IDENTITY, Some(&unlit_mat));
    assert_eq!(unlit.colors[0], [1., 1., 1., 200. / 255.]);

    let mut cam = Batch::default();
    let cam_mat = MaterialData {
        unlit: true,
        camera_vertex_color: true,
        ..Default::default()
    };
    cam.append(&surf, Mat4::IDENTITY, Some(&cam_mat));
    assert!((cam.colors[0][0] - 128. / 255.).abs() < 1e-6);

    let mut lit = Batch::default();
    lit.append(&surf, Mat4::IDENTITY, Some(&MaterialData::default()));
    assert!((lit.colors[0][0] - 128. / 255.).abs() < 1e-6);
}

#[test]
fn brush_glass_uses_the_entity_position_for_its_sample() {
    let world = modkit_core::World {
        entities: vec![modkit_core::Entity {
            properties: vec![
                ("classname".into(), "func_breakable".into()),
                ("model".into(), "*1".into()),
                ("origin".into(), "200 0 0".into()),
            ],
        }],
        brush_models: vec![modkit_core::BrushModel {
            id: 1,
            surfaces: vec![sample_surface("glass/pane")],
            brushes: vec![],
            mins: Vec3::ZERO,
            maxs: Vec3::ONE,
        }],
        ..Default::default()
    };
    let materials = BTreeMap::from([(
        "glass/pane".into(),
        MaterialData {
            model_envmap: true,
            ..Default::default()
        },
    )]);
    let loaded = synthetic_loaded_map(
        world,
        materials,
        vec![
            cube_sample(Vec3::ZERO, "local"),
            cube_sample(Vec3::X * 200., "placed"),
        ],
    );
    let (batches, ..) = collect_map_batches(&loaded, &Status::default(), false, false);
    assert_eq!(batches.len(), 1);
    let ((_, _, _, probe, _), _) = &batches[0];
    assert_eq!(*probe, Some(1));
}

#[test]
fn configured_world_faces_gain_probes_without_moving_static_prop_probes() {
    let mut world = modkit_core::World {
        surfaces: vec![
            sample_surface("panel"),
            sample_surface("panel"),
            sample_surface("plain"),
        ],
        reflections: BTreeMap::from([("panel".into(), 0.25)]),
        surface_cubemap_probes: BTreeMap::from([(1, Vec3::Z)]),
        ..Default::default()
    };
    crate::assets::envmap_select::place_probes(&mut world);
    assert_eq!(world.surface_cubemap_probes.len(), 2);
    assert_eq!(world.surface_cubemap_probes[&0], (Vec3::X + Vec3::Y) / 3.);
    assert_eq!(world.surface_cubemap_probes[&1], Vec3::Z);
}

#[test]
fn static_prop_cubemaps_split_reflective_props_and_merge_non_reflective_props() {
    let (c0, c1) = (Vec3::ZERO, Vec3::X * 500.);
    let mut world = modkit_core::World {
        surfaces: vec![
            sample_surface("models/reflective"),
            sample_surface("models/reflective"),
            sample_surface("models/plain"),
            sample_surface("models/plain"),
        ],
        ..Default::default()
    };
    for (idx, probe) in [(0, c0), (1, c1), (2, c0), (3, c1)] {
        world.surface_cubemap_probes.insert(idx, probe);
    }
    let materials = BTreeMap::from([
        (
            "models/reflective".into(),
            MaterialData {
                model_envmap: true,
                envmap_mask_path: Some("materials/models/reflective_mask.vtf".into()),
                self_illum: Some(self_illum::SelfIllum {
                    tint: [1.; 3],
                    mode: self_illum::Mode::EnvmapMaskAlpha,
                    fresnel: None,
                }),
                ..Default::default()
            },
        ),
        ("models/plain".into(), MaterialData::default()),
    ]);
    let loaded = synthetic_loaded_map(
        world,
        materials,
        vec![cube_sample(c0, "c0"), cube_sample(c1, "c1")],
    );
    let (batches, ..) = collect_map_batches(&loaded, &Status::default(), false, false);
    assert_eq!(
        batches
            .iter()
            .filter(|((_, n, _, _, _), _)| n == "models/reflective")
            .count(),
        2
    );
    let plain_batches: Vec<_> = batches
        .iter()
        .filter(|((_, n, _, _, _), _)| n == "models/plain")
        .collect();
    assert_eq!(plain_batches.len(), 1);
    assert_eq!(plain_batches[0].0.3, None);
    assert_eq!(plain_batches[0].1.indices.len(), 6);

    let mut geometry = MapGeometry::planned(batches, Default::default(), &loaded, false);
    let (white, black_cube, handles) = make_image_handles(3);
    let (cube0, cube1, mask) = (handles[0].clone(), handles[1].clone(), handles[2].clone());
    let mut uploaded = empty_uploaded();
    uploaded
        .envmap_masks
        .insert("models/reflective".into(), mask.clone());
    let cubes = ModelCubemaps(vec![(c0, cube0.clone()), (c1, cube1.clone())]);
    let mat_assets = resolve_test_geometry(
        &mut geometry,
        &loaded,
        &uploaded,
        (&white, &black_cube, &cubes),
        false,
    );

    let refl_mats: Vec<_> = geometry
        .draws
        .iter()
        .filter(|d| d.name == "models/reflective")
        .map(|d| mat_assets.get(&d.material).unwrap())
        .collect();
    assert_eq!(refl_mats.len(), 2);
    assert!(refl_mats.iter().all(|m| m.envmap_tint.w == 1.));
    assert!(refl_mats.iter().all(|m| m.envmap_mask == mask));
    assert!(refl_mats.iter().all(|m| m.self_illum.w == 3.));
    assert!(refl_mats.iter().any(|m| m.envmap == cube0));
    assert!(refl_mats.iter().any(|m| m.envmap == cube1));

    let plain_mat = geometry
        .draws
        .iter()
        .find(|d| d.name == "models/plain")
        .map(|d| mat_assets.get(&d.material).unwrap())
        .unwrap();
    assert_eq!(plain_mat.envmap_tint.w, 0.);
    assert_eq!(plain_mat.envmap, black_cube);
}

#[test]
fn static_prop_cubemaps_guard_missing_masks_and_plain_materials() {
    let c0 = Vec3::ZERO;
    let mut world = modkit_core::World {
        surfaces: vec![sample_surface("models/needs_mask")],
        ..Default::default()
    };
    world.surface_cubemap_probes.insert(0, c0);
    let materials = BTreeMap::from([(
        "models/needs_mask".into(),
        MaterialData {
            model_envmap: true,
            envmap_mask_path: Some("materials/models/missing_mask.vtf".into()),
            ..Default::default()
        },
    )]);
    let loaded = synthetic_loaded_map(world, materials, vec![cube_sample(c0, "c0")]);
    let (white, black_cube, handles) = make_image_handles(1);
    let cubes = ModelCubemaps(vec![(c0, handles[0].clone())]);
    let uploaded = empty_uploaded();

    for plain in [false, true] {
        let (batches, ..) = collect_map_batches(&loaded, &Status::default(), false, false);
        let mut geometry = MapGeometry::planned(batches, Default::default(), &loaded, false);
        let mat_assets = resolve_test_geometry(
            &mut geometry,
            &loaded,
            &uploaded,
            (&white, &black_cube, &cubes),
            plain,
        );
        let mat = mat_assets.get(&geometry.draws[0].material).unwrap();
        assert_eq!(mat.envmap_tint.w, 0., "plain={plain}");
        assert_eq!(mat.envmap, black_cube, "plain={plain}");
    }
}

#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn owned_station_static_props_bind_nearest_cubemap() {
    let (map, geometry, mat_assets, black_cube) =
        load_owned_and_resolve("hl2", "d1_trainstation_02");
    let reflective_static: Vec<_> = geometry
        .draws
        .iter()
        .filter(|d| !d.lit && map.materials.get(&d.name).is_some_and(|m| m.model_envmap))
        .collect();
    assert!(
        !reflective_static.is_empty(),
        "expected reflective static props"
    );
    let bound = reflective_static
        .iter()
        .filter(|d| {
            let mat = mat_assets.get(&d.material).unwrap();
            mat.envmap_tint.w > 0.5 && mat.envmap != black_cube
        })
        .count();
    assert!(
        bound > 0,
        "expected reflective static props with bound cubemap"
    );
}

#[test]
#[ignore = "requires an owned Half-Life 2 installation"]
fn owned_ep1_background_static_props_reflect_and_keep_unlit_citadel_unlit() {
    let root = source_assets::install::discover().unwrap();
    if !root.join("episodic/maps/ep1_background01.bsp").is_file() {
        return;
    }
    let (map, geometry, mat_assets, black_cube) =
        load_owned_and_resolve("episodic", "ep1_background01");
    let model_materials = |needle: &str| -> BTreeSet<String> {
        map.world
            .model_instances
            .iter()
            .filter(|i| i.model.to_lowercase().contains(needle))
            .flat_map(|i| {
                map.world
                    .model_assets
                    .get(&i.asset_key())
                    .into_iter()
                    .flatten()
            })
            .map(|s| s.material.clone())
            .collect()
    };
    let innerwall_mats = model_materials("combineinnerwall");
    assert!(
        !innerwall_mats.is_empty(),
        "expected combineinnerwall model"
    );
    let innerwall: Vec<_> = geometry
        .draws
        .iter()
        .filter(|d| !d.lit && innerwall_mats.contains(&d.name))
        .collect();
    assert!(
        !innerwall.is_empty(),
        "expected combineinnerwall static draws"
    );
    assert!(innerwall.iter().any(|d| {
        let mat = mat_assets.get(&d.material).unwrap();
        mat.envmap_tint.w > 0.5 && mat.envmap != black_cube
    }));

    let citadel_mats = model_materials("citadel");
    let (batches, ..) = collect_map_batches(&map, &Status::default(), false, false);
    let unlit_citadel: Vec<_> = batches
        .iter()
        .filter(|((_, name, _, _, _), _)| {
            citadel_mats.contains(name) && map.materials.get(name).is_some_and(|m| m.unlit)
        })
        .map(|(_, batch)| batch)
        .collect();
    assert!(
        !unlit_citadel.is_empty(),
        "expected UnlitGeneric citadel static draws"
    );
    for batch in unlit_citadel {
        assert!(batch.colors.iter().all(|c| c[..3] == [1., 1., 1.]));
    }

    let cloud_mats: BTreeSet<String> = model_materials("combine_citadelcloud001a")
        .into_iter()
        .filter(|name| name.contains("cit_cloud003"))
        .collect();
    assert!(
        !cloud_mats.is_empty(),
        "expected cit_cloud003 material on combine_citadelcloud001a"
    );
    for name in &cloud_mats {
        let def = map.materials.get(name).expect("cloud material");
        assert_eq!(def.modulate, crate::assets::Modulate::Mod2x);
        assert!(def.unlit);
        assert!(def.no_fog);
    }
    let cloud_draws: Vec<_> = geometry
        .draws
        .iter()
        .filter(|d| cloud_mats.contains(&d.name))
        .collect();
    assert!(!cloud_draws.is_empty(), "expected cloud prop_dynamic draw");
    for draw in cloud_draws {
        assert!(!draw.lit);
        let mat = mat_assets.get(&draw.material).unwrap();
        assert_eq!(mat.alpha, bevy::material::AlphaMode::Multiply);
        assert_eq!(
            mat.parameters.z,
            crate::rendering::material::MODULATE_2X_OUTPUT
        );
        assert_eq!(mat.parameters.x, 0.);
        assert_eq!(mat.lighting.params.w, 1.);
    }
}
