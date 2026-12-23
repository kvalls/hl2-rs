//! Sprites of suns, glows and halos that come to the running map or change theirs.
use super::{EffectMaterial, Effects, PreparedEffects, sprite_modes};
use bevy::{asset::Assets, image::Image};
use modkit_core::{Entity, World};
use source_assets::vpk::Vfs;

/// The sprites of some entities, read but not on the GPU yet.
pub(crate) struct LoadedSprites(PreparedEffects);

impl LoadedSprites {
    pub(crate) fn load(vfs: &Vfs, own: Vec<Entity>) -> Self {
        let world = World {
            entities: own,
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
    pub(crate) fn add_map_sprites(
        &mut self,
        LoadedSprites(read): LoadedSprites,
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
