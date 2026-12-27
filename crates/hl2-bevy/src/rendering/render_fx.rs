//! Per-frame `renderfx` pulse, strobe, flicker, fade, distort, and hologram
//! modulation for brush and model entities (`C_BaseEntity::ComputeFxBlend`).

use super::SourceMaterial;
use bevy::{
    asset::Assets,
    camera::{
        Camera,
        visibility::{RenderLayers, Visibility},
    },
    ecs::{
        component::Component,
        query::Without,
        system::{Query, Res, ResMut},
    },
    pbr::MeshMaterial3d,
    transform::components::GlobalTransform,
};
use hl2_simulation::render_fx::RenderFxEntry;

/// Marks a brush or model draw whose entity carries an active `renderfx` mode.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct RenderFxDraw {
    pub entity: usize,
    pub base_opacity: f32,
}

/// Promotes opaque or alpha-masked materials to `AlphaMode::Blend` when `entry` animates alpha.
pub(crate) fn promote_material(material: &mut SourceMaterial, entry: RenderFxEntry) {
    if entry.needs_blend_promotion() {
        super::material::promote_alpha_blend(material, f32::from(entry.base_alpha) / 255.);
    }
}

type WorldView = (
    &'static Camera,
    &'static GlobalTransform,
    Option<&'static RenderLayers>,
);

fn primary_world_view(
    cameras: &Query<WorldView, Without<crate::point_view::PointWorldCamera>>,
) -> Option<(glam::Vec3, glam::Vec3)> {
    let world_layers = RenderLayers::layer(0).with(5);
    cameras.iter().find_map(|(cam, transform, layers)| {
        if !cam.is_active
            || !layers
                .unwrap_or(&RenderLayers::default())
                .intersects(&world_layers)
        {
            return None;
        }
        let eye = glam::Vec3::from_array(crate::bevy_to_source(transform.translation()).to_array());
        let forward =
            glam::Vec3::from_array(crate::bevy_to_source(*transform.forward()).to_array())
                .normalize_or_zero();
        Some((eye, forward))
    })
}

/// Updates entity `renderfx` material opacity and hides draws whose blend reaches `0`.
/// Runs after [`crate::visibility::present`] so PVS- or simulation-hidden draws stay hidden.
pub(crate) fn present_render_fx(
    game: Option<Res<crate::gameplay::Gameplay>>,
    warmup: Option<Res<super::variant_warmup::VariantWarmup>>,
    cameras: Query<WorldView, Without<crate::point_view::PointWorldCamera>>,
    mut draws: Query<(
        &RenderFxDraw,
        &MeshMaterial3d<SourceMaterial>,
        &mut Visibility,
        Option<&super::render_color::RenderColorDraw>,
    )>,
    mut materials: ResMut<Assets<SourceMaterial>>,
) {
    let Some(game) = game.filter(|g| !g.scene.render_fx.is_empty()) else {
        return;
    };
    if warmup.is_some_and(|w| w.active()) {
        return;
    }
    let view = game
        .scene
        .render_fx
        .has_hologram()
        .then(|| primary_world_view(&cameras))
        .flatten();
    for (
        &RenderFxDraw {
            entity,
            base_opacity,
        },
        MeshMaterial3d(handle),
        mut visibility,
        recolored,
    ) in &mut draws
    {
        if *visibility == Visibility::Hidden {
            continue;
        }
        let hologram_dist = view.and_then(|(eye, forward)| {
            game.scene
                .states
                .get(entity)
                .map(|s| (s.origin - eye).dot(forward))
        });
        let Some(blend) = game
            .scene
            .render_fx
            .blend(entity, game.scene.time, hologram_dist)
        else {
            continue;
        };
        if blend == 0 {
            *visibility = Visibility::Hidden;
            continue;
        }
        let alpha = base_opacity * (f32::from(blend) / 255.);
        if let Some(draw) = recolored {
            draw.show(
                &game.scene.render_fx,
                entity,
                alpha,
                (handle, &mut materials),
            );
            continue;
        }
        if materials
            .get(handle)
            .is_some_and(|m| (m.tint.w - alpha).abs() > 1e-4)
            && let Some(mut mat) = materials.get_mut(handle)
        {
            mat.tint.w = alpha;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::Gameplay;
    use crate::rendering::material::fallback_images;
    use crate::rendering::{MaterialData, make_material};
    use bevy::prelude::{AlphaMode, App, Assets, Entity as BevyEntity, Mut, Update};
    use modkit_core::{Entity, World};

    fn test_world(entities: Vec<Entity>) -> Gameplay {
        Gameplay::synthetic(World {
            entities,
            ..Default::default()
        })
    }

    fn prop(props: &[(&str, &str)]) -> Entity {
        Entity {
            properties: props
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        }
    }

    fn dummy_material(
        materials: &mut Assets<SourceMaterial>,
        images: &mut Assets<bevy::image::Image>,
        base_opacity: f32,
    ) -> bevy::asset::Handle<SourceMaterial> {
        let (white, cube, cookie, _) =
            fallback_images(images, None, hl2_ui::config::Filtering::Trilinear);
        let def = MaterialData {
            opacity: base_opacity,
            ..Default::default()
        };
        materials.add(make_material(
            &def,
            white.clone(),
            white.clone(),
            None,
            (&white, &cube, &cookie),
        ))
    }

    #[test]
    fn applies_fx_alpha_with_base_opacity_and_hides_zero_blend() {
        let mut gameplay = test_world(vec![prop(&[
            ("classname", "func_brush"),
            ("rendermode", "2"),
            ("renderfx", "9"),
            ("renderamt", "200"),
        ])]);
        gameplay.scene.time = std::f64::consts::FRAC_PI_2 / 4.0;

        let mut app = App::new();
        app.init_resource::<Assets<SourceMaterial>>();
        app.init_resource::<Assets<bevy::image::Image>>();
        app.insert_resource(gameplay);
        app.add_systems(Update, present_render_fx);

        let mat_handle = {
            let world = app.world_mut();
            world.resource_scope(|world, mut images: Mut<Assets<bevy::image::Image>>| {
                let mut materials = world.resource_mut::<Assets<SourceMaterial>>();
                dummy_material(&mut materials, &mut images, 0.5)
            })
        };
        let draw: BevyEntity = app
            .world_mut()
            .spawn((
                RenderFxDraw {
                    entity: 0,
                    base_opacity: 0.5,
                },
                MeshMaterial3d(mat_handle.clone()),
                Visibility::Inherited,
            ))
            .id();
        let pvs_hidden: BevyEntity = app
            .world_mut()
            .spawn((
                RenderFxDraw {
                    entity: 0,
                    base_opacity: 0.5,
                },
                MeshMaterial3d(mat_handle.clone()),
                Visibility::Hidden,
            ))
            .id();

        app.update();
        let expected = 0.5 * (200.0 / 255.0);
        let tint_w = app
            .world()
            .resource::<Assets<SourceMaterial>>()
            .get(&mat_handle)
            .unwrap()
            .tint
            .w;
        assert!((tint_w - expected).abs() < 1e-4);
        assert_eq!(
            *app.world().get::<Visibility>(pvs_hidden).unwrap(),
            Visibility::Hidden
        );

        app.world_mut().resource_mut::<Gameplay>().scene.time =
            3.0 * std::f64::consts::FRAC_PI_2 / 4.0;
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(draw).unwrap(),
            Visibility::Hidden
        );
    }

    #[test]
    fn no_op_when_render_fx_table_empty() {
        let gameplay = test_world(vec![prop(&[("classname", "func_brush")])]);
        let mut app = App::new();
        app.init_resource::<Assets<SourceMaterial>>();
        app.init_resource::<Assets<bevy::image::Image>>();
        app.insert_resource(gameplay);
        app.add_systems(Update, present_render_fx);

        let handle =
            app.world_mut()
                .resource_scope(|world, mut images: Mut<Assets<bevy::image::Image>>| {
                    let mut materials = world.resource_mut::<Assets<SourceMaterial>>();
                    dummy_material(&mut materials, &mut images, 0.75)
                });
        let draw: BevyEntity = app
            .world_mut()
            .spawn((
                RenderFxDraw {
                    entity: 0,
                    base_opacity: 0.75,
                },
                MeshMaterial3d(handle.clone()),
                Visibility::Inherited,
            ))
            .id();
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(draw).unwrap(),
            Visibility::Inherited
        );
        assert_eq!(
            app.world()
                .resource::<Assets<SourceMaterial>>()
                .get(&handle)
                .unwrap()
                .tint
                .w,
            0.75
        );
    }

    #[test]
    fn promote_material_turns_opaque_to_blend_only_when_needed() {
        let mut app = App::new();
        app.init_resource::<Assets<SourceMaterial>>();
        app.init_resource::<Assets<bevy::image::Image>>();
        let handle =
            app.world_mut()
                .resource_scope(|world, mut images: Mut<Assets<bevy::image::Image>>| {
                    let mut materials = world.resource_mut::<Assets<SourceMaterial>>();
                    dummy_material(&mut materials, &mut images, 1.0)
                });
        let mut materials = app.world_mut().resource_mut::<Assets<SourceMaterial>>();
        let mut mat = materials.get_mut(&handle).unwrap();
        assert_eq!(mat.alpha, AlphaMode::Opaque);
        promote_material(
            &mut mat,
            RenderFxEntry {
                fx: hl2_simulation::render_fx::RenderFx::StrobeFast,
                base_alpha: 255,
            },
        );
        assert_eq!(mat.alpha, AlphaMode::Opaque);
        promote_material(
            &mut mat,
            RenderFxEntry {
                fx: hl2_simulation::render_fx::RenderFx::PulseFast,
                base_alpha: 150,
            },
        );
        assert_eq!(mat.alpha, AlphaMode::Blend);
    }
}
