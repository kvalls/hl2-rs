//! The brushes behind `func_areaportalwindow` (Source SDK `game/server/func_areaportalwindow.cpp`,
//! `game/client/c_func_areaportalwindow.cpp`): the window draws its target's brush model instead of
//! the target, as opaque as the viewer is far: `TranslucencyLimit` up to `FadeStartDist`, solid from
//! `FadeDist` on. After @OrbitalMan's PR #5.
use super::{SourceEntity, SourceMaterial, entity_modulation};
use crate::gameplay::Gameplay;
use bevy::{
    camera::visibility::RenderLayers,
    material::AlphaMode,
    prelude::{
        App, Assets, Camera, Commands, Component, DetectChanges, Entity, GlobalTransform,
        IntoScheduleConfigs, MeshMaterial3d, PostUpdate, Query, Res, ResMut, Resource,
        TransformSystems, Without,
    },
};
use glam::{Vec3, Vec4};
use std::collections::HashMap;

pub(crate) fn plugin(app: &mut App) {
    let windows = present.after(TransformSystems::Propagate);
    app.add_systems(PostUpdate, windows.before(crate::visibility::present));
}

/// An entity's color and opacity. A brush that a window draws is as opaque as the window says, and
/// its own `renderamt`, often 0, does not count.
pub(super) fn modulation(world: &modkit_core::World, id: usize) -> Vec4 {
    let own = entity_modulation(world, id);
    let drawn = |name: &str| {
        (world.entities.iter())
            .filter(|e| e.class() == "func_areaportalwindow")
            .filter_map(|e| e.get("target"))
            .any(|target| target.eq_ignore_ascii_case(name))
    };
    let name = world.entities.get(id).and_then(|e| e.get("targetname"));
    if own.w < 1. && name.is_some_and(drawn) {
        return own.truncate().extend(1.);
    }
    own
}

struct Window {
    mins: Vec3,
    maxs: Vec3,
    start: f32,
    end: f32,
    limit: f32,
}

impl Window {
    /// The opacity for a viewer at `eye`, whose zoom makes the way `zoom` times as long.
    fn alpha(&self, eye: Vec3, zoom: f32) -> f32 {
        let distance = eye.distance(eye.clamp(self.mins, self.maxs)) * zoom;
        let way = if self.end > self.start {
            ((distance - self.start) / (self.end - self.start)).clamp(0., 1.)
        } else {
            f32::from(distance >= self.end)
        };
        self.limit + (1. - self.limit) * way
    }
}

/// The active map's windows by the entity whose brush they draw.
#[derive(Resource, Default)]
pub(crate) struct PortalWindows(HashMap<usize, Window>);

impl PortalWindows {
    pub(crate) fn new(world: &modkit_core::World) -> Self {
        let windows = world.entities.iter().filter_map(|window| {
            let target = (window.class() == "func_areaportalwindow")
                .then(|| window.get("target"))
                .flatten()?;
            let number = |key| window.get(key).and_then(|v| v.trim().parse::<f32>().ok());
            let named = |e: &modkit_core::Entity| {
                e.get("targetname")
                    .is_some_and(|name| name.eq_ignore_ascii_case(target))
            };
            let id = world.entities.iter().position(named)?;
            let brush = world.entities[id].get("model")?.strip_prefix('*')?;
            let brush = brush.parse::<usize>().ok()?;
            let model = world.brush_models.iter().find(|m| m.id == brush)?;
            let origin = world.entities[id].origin();
            Some((
                id,
                Window {
                    mins: model.mins + origin,
                    maxs: model.maxs + origin,
                    start: number("FadeStartDist").unwrap_or(0.),
                    end: number("FadeDist").unwrap_or(0.),
                    limit: number("TranslucencyLimit").unwrap_or(0.).clamp(0., 1.),
                },
            ))
        });
        Self(windows.collect())
    }
}

/// A draw of a window's brush, with a material of its own.
#[derive(Component)]
pub(crate) struct PortalWindowDraw {
    alpha: f32,
    /// Its material's own opacity and way of drawing.
    own: (f32, AlphaMode),
}

impl PortalWindowDraw {
    /// Nothing of it shows from here.
    pub(crate) fn clear(&self) -> bool {
        self.alpha <= 0.
    }
}

/// Gives the draws of windows their own material when they appear, and every one the opacity for
/// the nearest camera that shows the world.
pub(crate) fn present(
    windows: Option<Res<PortalWindows>>,
    game: Res<Gameplay>,
    cameras: Query<(&Camera, &GlobalTransform, Option<&RenderLayers>)>,
    fresh: Query<
        (Entity, &SourceEntity, &MeshMaterial3d<SourceMaterial>),
        Without<PortalWindowDraw>,
    >,
    mut draws: Query<(
        &SourceEntity,
        &MeshMaterial3d<SourceMaterial>,
        &mut PortalWindowDraw,
    )>,
    mut materials: ResMut<Assets<SourceMaterial>>,
    mut commands: Commands,
) {
    let Some(windows) = windows.filter(|w| !w.0.is_empty()) else {
        return;
    };
    if windows.is_changed() {
        for (draw, owner, material) in &fresh {
            if windows.0.contains_key(&owner.0)
                && let Some(own) = materials.get(&material.0).cloned()
            {
                let window = PortalWindowDraw {
                    alpha: 1.,
                    own: (own.tint.w, own.alpha),
                };
                let material = MeshMaterial3d(materials.add(own));
                commands.entity(draw).insert((material, window));
            }
        }
    }
    let world = RenderLayers::layer(0).with(5);
    let eyes: Vec<Vec3> = cameras
        .iter()
        .filter(|(camera, _, layers)| {
            camera.is_active
                && layers
                    .unwrap_or(&RenderLayers::default())
                    .intersects(&world)
        })
        .map(|(_, at, _)| Vec3::from_array(crate::bevy_to_source(at.translation()).to_array()))
        .collect();
    let zoom = game.inventory.fov.distance_factor(game.scene.time);
    for (owner, material, mut draw) in &mut draws {
        let Some(window) = windows.0.get(&owner.0) else {
            continue;
        };
        let alpha = eyes
            .iter()
            .map(|eye| window.alpha(*eye, zoom))
            .fold(1., f32::min);
        if alpha == draw.alpha {
            continue;
        }
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.tint.w = alpha * draw.own.0;
            material.alpha = if alpha < 1. {
                AlphaMode::Blend
            } else {
                draw.own.1
            };
        }
        draw.alpha = alpha;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_as_opaque_as_its_viewer_is_far() {
        let window = Window {
            mins: Vec3::new(0., 0., 0.),
            maxs: Vec3::new(10., 100., 100.),
            start: 100.,
            end: 300.,
            limit: 0.2,
        };
        let at = |x, zoom| window.alpha(Vec3::new(x, 50., 50.), zoom);
        assert_eq!(at(5., 1.), 0.2, "inside its box");
        assert_eq!(at(110., 1.), 0.2);
        assert!((at(210., 1.) - 0.6).abs() < 1e-5);
        assert_eq!(at(310., 1.), 1.);
        // A narrower view brings it nearer (GetFOVDistanceAdjustFactor).
        assert!((at(410., 0.5) - 0.6).abs() < 1e-5);
    }

    #[test]
    fn a_map_names_the_brush_a_window_draws() {
        let entity = |pairs: &[(&str, &str)]| modkit_core::Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        let world = modkit_core::World {
            entities: vec![
                entity(&[("classname", "worldspawn")]),
                entity(&[
                    ("classname", "func_areaportalwindow"),
                    ("target", "Pane"),
                    ("FadeStartDist", "512"),
                    ("FadeDist", "2500"),
                    ("TranslucencyLimit", "0"),
                ]),
                entity(&[
                    ("classname", "func_brush"),
                    ("targetname", "pane"),
                    ("model", "*7"),
                    ("origin", "100 0 0"),
                    ("rendermode", "1"),
                    ("renderamt", "0"),
                ]),
            ],
            brush_models: vec![modkit_core::BrushModel {
                id: 7,
                mins: Vec3::splat(-1.),
                maxs: Vec3::splat(1.),
                ..Default::default()
            }],
            ..Default::default()
        };
        let windows = PortalWindows::new(&world);
        assert_eq!(windows.0.len(), 1);
        assert_eq!(
            modulation(&world, 2),
            Vec4::ONE,
            "whatever its own renderamt"
        );
        let pane = &windows.0[&2];
        assert_eq!((pane.mins.x, pane.maxs.x), (99., 101.));
        assert_eq!((pane.start, pane.end, pane.limit), (512., 2500., 0.));
    }
}
