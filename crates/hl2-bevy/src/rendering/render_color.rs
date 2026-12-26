//! Draws of entities whose render color or alpha an input changed (`Alpha`, `Color`). An entity
//! is adopted once, at its first such input: its draws get materials of their own, since map
//! draws share them. [`super::present_render_fx`] then follows the values.

use super::{ModelCache, SourceEntity, SourceMaterial, material, render_fx::RenderFxDraw};
use bevy::{
    asset::{Assets, Handle},
    ecs::{
        component::Component,
        entity::Entity,
        name::Name,
        query::{Added, Without},
        system::{Commands, Query, Res, ResMut},
    },
    math::{Vec3, Vec4},
    pbr::MeshMaterial3d,
    prelude::AlphaMode,
};
use hl2_simulation::render_fx::RenderFxTable;

/// What an adopted draw's material is before the entity's color: from its material file.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct RenderColorDraw {
    tint: Vec3,
    /// A two-texture material takes its color in linear space.
    linear: bool,
    alpha: AlphaMode,
    cutoff: f32,
}

impl RenderColorDraw {
    fn new(definition: &crate::assets::MaterialData) -> Self {
        let alpha = material::alpha_mode(definition);
        Self {
            tint: Vec3::from_array(definition.tint),
            linear: definition.two_texture.is_some(),
            alpha,
            cutoff: material::alpha_cutoff(definition, alpha),
        }
    }

    /// Gives the draw's material the entity's color at `opacity`; untouched when it has both.
    pub(super) fn show(
        &self,
        table: &RenderFxTable,
        entity: usize,
        opacity: f32,
        (handle, materials): (&Handle<SourceMaterial>, &mut Assets<SourceMaterial>),
    ) {
        let rgb = table.color(entity).map_or([255; 3], |c| c.rgb);
        let mut color = self.tint * Vec3::from_array(rgb.map(|c| f32::from(c) / 255.));
        if self.linear {
            color = Vec3::from_array(color.to_array().map(crate::monitors::linear_modulation));
        }
        let tint = color.extend(opacity);
        let same = |m: &SourceMaterial| Vec4::abs_diff_eq(m.tint, tint, 1e-4);
        if materials.get(handle).is_none_or(same) {
            return;
        }
        let Some(mut material) = materials.get_mut(handle) else {
            return;
        };
        material.tint = tint;
        // Opaque again at full alpha: a blended brush writes no depth.
        material.alpha = self.alpha;
        material.parameters.x = self.cutoff;
        if opacity < 1. {
            material::promote_alpha_blend(&mut material, opacity);
        }
    }
}

type OwnedDraw = (
    Entity,
    &'static SourceEntity,
    &'static Name,
    &'static MeshMaterial3d<SourceMaterial>,
);

/// Adopts the draws of entities that took their first color input, and later draws of such
/// entities (models loaded in play). Costs nothing while no entity has one.
pub(crate) fn adopt_render_colors(
    mut commands: Commands,
    game: Option<ResMut<crate::gameplay::Gameplay>>,
    cache: Option<Res<ModelCache>>,
    draws: Query<OwnedDraw, Without<RenderColorDraw>>,
    late: Query<(), Added<SourceEntity>>,
    mut materials: ResMut<Assets<SourceMaterial>>,
) {
    let (Some(mut game), Some(cache)) = (game, cache) else {
        return;
    };
    if !game.scene.render_fx.has_colors()
        || !game.scene.render_fx.has_recolored() && late.is_empty()
    {
        return;
    }
    game.scene.render_fx.take_recolored();
    let fallback = crate::assets::MaterialData::default();
    for (draw, owner, name, handle) in &draws {
        if game.scene.render_fx.color(owner.0).is_none() {
            continue;
        }
        let Some(own) = materials.get(&handle.0).cloned() else {
            continue;
        };
        let definition = cache.definitions.get(name.as_str()).unwrap_or(&fallback);
        commands.entity(draw).insert((
            MeshMaterial3d(materials.add(own)),
            RenderColorDraw::new(definition),
            RenderFxDraw {
                entity: owner.0,
                base_opacity: definition.opacity,
            },
        ));
    }
}

#[cfg(test)]
#[path = "render_color_tests.rs"]
mod tests;
