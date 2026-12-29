//! How particular sprites are drawn, where that comes from the entity and not the material.
use super::{EffectMaterial, PreparedEffects, material::ADDITIVE, quads};
use crate::rendering;
use bevy::{
    asset::{Assets, Handle},
    image::{Image, ImageAddressMode, ImageSampler},
    math::Vec4,
};
use hl2_simulation::ai::combine_camera;
use hl2_simulation::env_sprite::{self, DrawVariant};
use hl2_simulation::projectile_visuals::{
    GLOW_SUFFIX, KIND_ALPHA_ADD, ProjectileVisuals, Sprite, load_sprite,
};
use source_assets::vpk::Vfs;
use std::collections::{BTreeMap, BTreeSet};

use hl2_simulation::ai::scanner::{
    flash::EYE_SPRITE,
    spotlight::{BEAM_SPRITE, HALO_SPRITE},
};
use hl2_simulation::weapon_rpg::DOT_SPRITE;

/// The shader's mode for a sprite that is drawn as `kind`: below 0 one that adds to display values
/// (`rendering::gamma_layer`), -2 for a spotlight's beam, which also fades out along its length.
fn shading(name: &str, sprite: &Sprite, kind: usize) -> f32 {
    match kind {
        ADDITIVE if name == BEAM_SPRITE => -2.,
        ADDITIVE if sprite.look.gamma => -1.,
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

/// The alpha's factor as the shader takes it: 2 where the texture's does not count, negative
/// without fog.
fn opacity(sprite: &Sprite, fogless: bool) -> f32 {
    let opacity = match sprite.kind {
        0 => 2.,
        _ => sprite.look.opacity.clamp(0.0001, 1.),
    };
    if fogless { -opacity } else { opacity }
}

/// A sprite's picture, which tiles across, along, both or neither.
fn sprite_image(sprite: &Sprite) -> Image {
    let picture = &sprite.image;
    let rgba = picture.rgba.clone();
    let mut image = rendering::image(picture.width, picture.height, rgba, false);
    let [across, along] = sprite.look.repeats;
    if let ImageSampler::Descriptor(sampler) = &mut image.sampler {
        for (mode, tiles) in [
            (&mut sampler.address_mode_u, across),
            (&mut sampler.address_mode_v, along),
        ] {
            if tiles {
                *mode = ImageAddressMode::Repeat;
            }
        }
    }
    image
}

/// A map's sprite adds whatever its material blends by. A light glow is UnlitGeneric's, and its
/// `$hdrcolorscale` multiplies linear light, where the shader takes a factor of the colour.
fn map_parameters(name: &str, variant: DrawVariant, sprite: &Sprite, opacity: f32) -> Vec4 {
    match variant {
        DrawVariant::HdrGlow(bits) => {
            let scale = f32::from_bits(bits).powf(1. / 2.2);
            Vec4::new(0.001, opacity, scale, 0.)
        }
        _ => {
            let shading = shading(name, sprite, ADDITIVE);
            Vec4::new(0.001, opacity, sprite.look.brightness, shading)
        }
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
        let fogless = !sprite.look.fogged || particles.contains(name);
        let opacity = opacity(sprite, fogless);
        let texture = images.add(sprite_image(sprite));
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
            opacity,
            sprite.look.brightness,
            shading(name, sprite, sprite.kind),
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
                // An additive draw takes the texture's alpha whatever the material blends by.
                map_parameters(name, variant, sprite, opacity.clamp(-1., 1.)),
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
    use hl2_simulation::projectile_visuals::Look;

    fn sprite(kind: usize, look: Look) -> Sprite {
        let image = source_assets::vtf::Image {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
            format: 0,
            mips: Vec::new(),
            translucent: true,
        };
        Sprite {
            orientation: env_sprite::Orientation::Parallel,
            image: std::sync::Arc::new(image),
            kind,
            look,
            ignore_z: false,
        }
    }

    /// The shader multiplies the colour, then converts: a factor of light goes in converted.
    #[test]
    fn a_light_glows_scale_multiplies_linear_light() {
        let name = hl2_simulation::env_lightglow::MATERIAL;
        let (glow, sprite) = (DrawVariant::Glow, sprite(3, Look::default()));
        for scale in [0.0f32, 0.5, 0.7, 1., 3.5] {
            let variant = DrawVariant::HdrGlow(scale.to_bits());
            assert_ne!(variant.material_key(name), glow.material_key(name));
            let parameters = map_parameters(name, variant, &sprite, 1.);
            assert!((parameters.z.powf(2.2) - scale).abs() < 0.001, "{scale}");
            assert_eq!(parameters.w, 0., "UnlitGeneric adds linear light");
        }
        assert_eq!(map_parameters(name, glow, &sprite, 1.).z, 1.);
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

    /// The sign tells the shader about the fog, the size how much the texture's alpha counts.
    #[test]
    fn a_sprites_strength_and_its_fog_share_a_number() {
        let look = Look {
            opacity: 0.25,
            brightness: 0.5,
            ..Default::default()
        };
        let sprite = |kind| sprite(kind, look);
        assert_eq!(opacity(&sprite(1), false), 0.25);
        assert_eq!(opacity(&sprite(1), true), -0.25);
        assert_eq!(opacity(&sprite(0), false), 2.);
        assert_eq!(opacity(&sprite(0), true), -2.);
        let drawn = map_parameters("sprites/a", DrawVariant::Glow, &sprite(3), -0.25);
        assert_eq!((drawn.y, drawn.z), (-0.25, 0.5));
    }

    #[test]
    fn an_additive_sprite_of_the_sprite_shader_adds_to_display_values() {
        let gamma = Look {
            gamma: true,
            ..Default::default()
        };
        let mode = |name, kind, look| shading(name, &sprite(kind, look), kind);
        assert_eq!(mode(BEAM_SPRITE, 3, gamma), -2.);
        assert_eq!(mode(HALO_SPRITE, 3, gamma), -1.);
        assert_eq!(mode(EYE_SPRITE, 3, gamma), -1.);
        // Blended by alpha, and another shader's.
        assert_eq!(mode("sprites/smoke", 2, gamma), 0.);
        assert_eq!(mode("effects/laser1_noz", 3, Look::default()), 0.);
        // A map draws a sprite additively whatever its material blends by.
        let drawn = map_parameters("sprites/glow06", DrawVariant::Glow, &sprite(0, gamma), 1.);
        assert_eq!(drawn.w, -1.);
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

        // Modes 3 and 9 both use glow visibility. Only mode 5 needs depth testing.
        // The station uses both paths for the same texture.
        let glow = &[DrawVariant::Glow][..];
        for (map, name, expected_variants) in [
            (
                "d1_trainstation_05",
                "sprites/glow06",
                &[DrawVariant::DepthTested, DrawVariant::Glow][..],
            ),
            ("d1_eli_01", "sprites/glow02", glow),
            ("d2_coast_07", "sprites/glow03", glow),
            ("d2_prison_08", "sprites/light_glow01", glow),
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
            assert_eq!(
                prepared.map_sprites[name].variants,
                expected_variants.iter().copied().collect::<BTreeSet<_>>(),
                "{map} {name}"
            );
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
