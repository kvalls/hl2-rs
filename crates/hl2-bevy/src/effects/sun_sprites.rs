//! Sprites of suns that come to the running map or change theirs.
use super::{EffectMaterial, Effects, PreparedEffects, sprite_modes};
use bevy::{asset::Assets, image::Image};
use modkit_core::{Entity, World};
use source_assets::vpk::Vfs;

/// The sprites of some `env_sun`s, read but not on the GPU yet.
pub(crate) struct SunSprites(PreparedEffects);

impl SunSprites {
    pub(crate) fn load(vfs: &Vfs, suns: Vec<Entity>) -> Self {
        let world = World {
            entities: suns,
            ..Default::default()
        };
        let mut read = PreparedEffects::empty();
        read.sprites.sprites.clear();
        read.map_sprites = sprite_modes::load_map_sprites(vfs, &world, &mut read.sprites);
        for (name, error) in &read.sprites.errors {
            bevy::log::warn!("{name}: {error}");
        }
        Self(read)
    }
}

impl Effects {
    /// Adds the materials the map does not have yet; one sprite has one for each brightness.
    pub(crate) fn add_sun_sprites(
        &mut self,
        SunSprites(read): SunSprites,
        effects: &mut Assets<EffectMaterial>,
        images: &mut Assets<Image>,
    ) {
        let (materials, additive) = sprite_modes::materials(&read, effects, images);
        for (name, material) in materials {
            self.materials.entry(name).or_insert(material);
        }
        self.additive.extend(additive);
    }
}
