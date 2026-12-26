//! How particular sprites are drawn, where that comes from the entity and not the material.
use super::{EffectMaterial, PreparedEffects, material::ADDITIVE, quads};
use crate::rendering;
use bevy::{
    asset::{Assets, Handle},
    image::Image,
    math::Vec4,
};
use hl2_simulation::ai::combine_camera;
use hl2_simulation::env_sprite::{self, DrawVariant};
use hl2_simulation::projectile_visuals::{
    GLOW_SUFFIX, KIND_ALPHA_ADD, ProjectileVisuals, load_sprite,
};
use source_assets::vpk::Vfs;
use std::collections::{BTreeMap, BTreeSet};

use hl2_simulation::ai::scanner::{
    flash::EYE_SPRITE,
    spotlight::{BEAM_SPRITE, HALO_SPRITE},
};
use hl2_simulation::weapon_rpg::DOT_SPRITE;

/// The shader's mode for a sprite: below 0 a spotlight's, added in gamma space as Source's Sprite
/// shader does, -2 for its beam, which also fades out along its length.
pub(super) fn shading(name: &str) -> f32 {
    match name {
        BEAM_SPRITE => -2.,
        HALO_SPRITE => -1.,
        _ => 0.,
    }
}

/// Other effects that have a depth-disabled kRenderGlow variant.
fn glows(name: &str) -> bool {
    [
        DOT_SPRITE,
        EYE_SPRITE,
        HALO_SPRITE,
        combine_camera::GLOW_SPRITE,
        combine_camera::FLASH_SPRITE,
    ]
    .contains(&name)
}

#[derive(Default)]
pub(super) struct MapSprite {
    variants: BTreeSet<DrawVariant>,
    needs_base_material: bool,
}

pub(super) type MapSprites = BTreeMap<String, MapSprite>;

pub(super) fn load_map_sprites(
    vfs: &Vfs,
    world: &modkit_core::World,
    visuals: &mut ProjectileVisuals,
) -> MapSprites {
    let mut variants = MapSprites::new();
    let glows = hl2_simulation::env_lightglow::map_materials(world);
    for (name, variant) in env_sprite::map_materials(world)
        .chain(glows)
        .chain(hl2_simulation::env_sun::map_materials(world))
    {
        variants.entry(name).or_default().variants.insert(variant);
    }
    let glass = world
        .entities
        .iter()
        .any(|e| e.class() == "func_breakable_surf")
        .then_some(hl2_simulation::explosion_particles::glass::MATERIALS)
        .into_iter()
        .flatten()
        .map(str::to_owned);
    // FX_GunshotSplash's materials on maps with water.
    let splash = (!world.water_brushes.is_empty())
        .then_some(hl2_simulation::water_splash::MATERIALS)
        .into_iter()
        .flatten()
        .map(str::to_owned);
    for name in hl2_simulation::steam_jets::SteamJets::map_materials(world)
        .chain(glass)
        .chain(splash)
        .chain(
            world
                .entities
                .iter()
                .any(hl2_simulation::dust::is_dust)
                .then(|| hl2_simulation::dust::MATERIAL.to_owned()),
        )
    {
        if !visuals.sprites.contains_key(&name) && !visuals.errors.contains_key(&name) {
            match load_sprite(vfs, &name) {
                Ok(sprite) => {
                    visuals.sprites.insert(name, sprite);
                }
                Err(error) => {
                    visuals.errors.insert(name, format!("{error:#}"));
                }
            }
        }
    }
    for (name, sprite) in &mut variants {
        let texture = if let Some(existing) = visuals.sprites.get_mut(name) {
            sprite.needs_base_material = true;
            existing
        } else {
            match load_sprite(vfs, name) {
                Ok(loaded) => visuals.sprites.entry(name.clone()).or_insert(loaded),
                Err(error) => {
                    visuals.errors.insert(name.clone(), format!("{error:#}"));
                    continue;
                }
            }
        };
        let value = vfs
            .material_value(name, "$spriteorientation")
            .ok()
            .flatten();
        texture.orientation = env_sprite::Orientation::parse(value.as_deref());
    }
    variants
}

fn map_parameters(name: &str, variant: DrawVariant) -> Vec4 {
    // The installed UnlitGeneric glow uses a linear HDR multiplier. Use the
    // linear tint path, leaving ordinary sprites sharing this texture alone.
    match variant {
        DrawVariant::HdrGlow(bits) => Vec4::new(0.001, 0., f32::from_bits(bits), -1.),
        _ => Vec4::new(0.001, 0., 1., shading(name)),
    }
}

pub(super) fn materials(
    prepared: &PreparedEffects,
    effects: &mut Assets<EffectMaterial>,
    images: &mut Assets<Image>,
) -> (BTreeMap<String, Handle<EffectMaterial>>, BTreeSet<String>) {
    let mut handles = BTreeMap::new();
    let mut additive = BTreeSet::new();
    // Particle systems draw with SpriteCard, which has no fog.
    let particles = prepared.sprites.particle_materials();
    for (name, sprite) in &prepared.sprites.sprites {
        let fogless = sprite.no_fog || particles.contains(name);
        let texture = images.add(rendering::image(
            sprite.image.width,
            sprite.image.height,
            sprite.image.rgba.clone(),
            sprite.repeat,
        ));
        let mut add = |key: String, parameters, kind, ignore_z| {
            if kind == ADDITIVE {
                additive.insert(key.clone());
            }
            handles.insert(
                key,
                effects.add(EffectMaterial {
                    texture: texture.clone(),
                    parameters,
                    quad_rows: quads::QUAD_ROWS,
                    kind,
                    ignore_z,
                }),
            );
        };
        let parameters = Vec4::new(
            // TransAlphaAdd also adds zero-alpha texels' colour.
            match sprite.kind {
                1 => 0.5,
                KIND_ALPHA_ADD => -1.,
                _ => 0.001,
            },
            // 1: opaque; -1: no fog.
            f32::from(i8::from(sprite.kind == 0) - i8::from(fogless)),
            1.,
            shading(name),
        );
        let map_sprite = prepared.map_sprites.get(name);
        if map_sprite.is_none_or(|sprite| sprite.needs_base_material) {
            add(name.clone(), parameters, sprite.kind, sprite.ignore_z);
            if glows(name) {
                add(
                    format!("{name}{GLOW_SUFFIX}"),
                    parameters,
                    sprite.kind,
                    true,
                );
            }
        }
        for &variant in map_sprite.into_iter().flat_map(|sprite| &sprite.variants) {
            add(
                variant.material_key(name),
                map_parameters(name, variant),
                ADDITIVE,
                variant != DrawVariant::DepthTested,
            );
        }
    }
    (handles, additive)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sun_hdr_scales_remain_linear_and_distinct_from_shared_glows() {
        let name = hl2_simulation::env_lightglow::MATERIAL;
        let glow = DrawVariant::Glow;
        for scale in [0.0f32, 0.5, 0.7, 1., 3.5] {
            let variant = DrawVariant::HdrGlow(scale.to_bits());
            assert_ne!(variant.material_key(name), glow.material_key(name));
            let parameters = map_parameters(name, variant);
            assert_eq!((parameters.z, parameters.w), (scale, -1.));
        }
        assert_eq!(map_parameters(name, glow).z, 1.);
    }

    #[test]
    #[ignore = "requires the owned Half-Life 2 installation"]
    fn owned_sprite_orientations_survive_preload() {
        use hl2_simulation::env_sprite::Orientation;
        let root = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount(&root).unwrap();
        let cases = [
            ("sprites/lamphalo", Orientation::Oriented),
            ("sprites/plasma1", Orientation::ParallelUpright),
            ("sprites/light_glow03", Orientation::Parallel),
        ];
        let world = modkit_core::World {
            entities: cases
                .iter()
                .map(|&(name, _)| modkit_core::Entity {
                    properties: [
                        ("classname", "env_sprite"),
                        ("model", name),
                        ("rendermode", "5"),
                    ]
                    .into_iter()
                    .map(|(k, v)| (k.into(), v.into()))
                    .collect(),
                })
                .collect(),
            ..Default::default()
        };
        let prepared = PreparedEffects::load(&vfs, &world);
        for (name, orientation) in cases {
            assert_eq!(
                prepared.sprites.sprites[name].orientation, orientation,
                "{name}"
            );
        }
    }

    #[test]
    fn only_a_spotlight_adds_in_gamma_space() {
        assert_eq!(shading(BEAM_SPRITE), -2.);
        assert_eq!(shading(HALO_SPRITE), -1.);
        assert_eq!(shading(EYE_SPRITE), 0.);
        assert_eq!(shading(DOT_SPRITE), 0.);
    }

    #[test]
    fn the_beam_itself_is_depth_tested_and_its_halo_is_not() {
        assert!(!glows(BEAM_SPRITE));
        assert!(glows(HALO_SPRITE));
        assert!(glows(EYE_SPRITE));
        assert!(glows(DOT_SPRITE));
    }

    #[test]
    #[ignore = "requires the owned Half-Life 2 installation"]
    fn owned_map_sprites_load_and_share_the_texture_across_modes() {
        let install = source_assets::install::discover().unwrap();

        for (map, name, expected_variants) in [
            (
                "d1_eli_01",
                "sprites/glow02",
                &[DrawVariant::DepthTested, DrawVariant::Glow][..],
            ),
            (
                "d2_coast_07",
                "sprites/glow03",
                &[DrawVariant::DepthTested][..],
            ),
            (
                "d2_prison_08",
                "sprites/light_glow01",
                &[DrawVariant::DepthTested][..],
            ),
        ] {
            let path = format!("maps/{map}.bsp");
            let mut map_vfs = Vfs::mount(&install).unwrap();
            let bsp =
                source_assets::bsp::Bsp::parse(&map_vfs.read(&path).unwrap().unwrap()).unwrap();

            map_vfs.mount_pak(bsp.lump(40)).unwrap();
            let world = modkit_core::World {
                entities: source_assets::keyvalues::entities(bsp.lump(0)).unwrap(),
                ..Default::default()
            };
            let prepared = PreparedEffects::load(&map_vfs, &world);
            let mut gpu_materials = Assets::default();
            let (handles, additive) =
                materials(&prepared, &mut gpu_materials, &mut Assets::default());
            assert!(
                !prepared.sprites.errors.contains_key(name),
                "{map}: {:?}",
                prepared.sprites.errors.get(name)
            );
            assert!(
                !handles.contains_key(name),
                "{map}: map-only sprite needs no base material"
            );
            let mut texture = None;
            for &variant in expected_variants {
                let key = variant.material_key(name);
                let draw = gpu_materials.get(&handles[&key]).unwrap();
                assert!(additive.contains(&key));
                assert_eq!(draw.ignore_z, variant == DrawVariant::Glow);
                assert_eq!(
                    texture.get_or_insert_with(|| draw.texture.clone()),
                    &draw.texture
                );
            }
        }
    }
}
