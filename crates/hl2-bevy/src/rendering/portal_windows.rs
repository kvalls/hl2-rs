//! Distance-faded `func_areaportalwindow` target brushes (Source SDK
//! `game/server/func_areaportalwindow.cpp`, `game/client/c_func_areaportalwindow.cpp`):
//! draws the target brush at `TranslucencyLimit` up to `FadeStartDist`, ramping linearly
//! to opaque at `FadeDist`, and hides the draw while its alpha is zero.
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
        resource::Resource,
        system::{Query, Res, ResMut},
    },
    pbr::MeshMaterial3d,
    transform::components::GlobalTransform,
};
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

/// One `func_areaportalwindow`'s world bounds and fade range in Source coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PortalWindow {
    pub mins: glam::Vec3,
    pub maxs: glam::Vec3,
    pub fade_start: f32,
    pub fade_end: f32,
    pub limit: f32,
}

impl PortalWindow {
    /// Distance from `eye` to the target brush's axis-aligned world bounds (`0` inside).
    pub(crate) fn distance(&self, eye: glam::Vec3) -> f32 {
        (eye.clamp(self.mins, self.maxs) - eye).length()
    }

    /// Alpha at `distance` (`RemapValClamped(dist, FadeStartDist, FadeDist, limit, 1)`).
    pub(crate) fn alpha(&self, distance: f32) -> f32 {
        let limit = self.limit.clamp(0., 1.);
        let t = if self.fade_end > self.fade_start {
            ((distance - self.fade_start) / (self.fade_end - self.fade_start)).clamp(0., 1.)
        } else if distance < self.fade_end {
            0.
        } else {
            1.
        };
        limit + (1. - limit) * t
    }
}

/// Target entity IDs driven by a `func_areaportalwindow` in the active map.
#[derive(Resource, Default, Debug)]
pub(crate) struct PortalWindows {
    entries: BTreeMap<usize, PortalWindow>,
}

impl PortalWindows {
    pub(crate) fn from_world(world: &World) -> Self {
        let mut entries = BTreeMap::new();
        for entity in &world.entities {
            if !entity.class().eq_ignore_ascii_case("func_areaportalwindow") {
                continue;
            }
            let Some(target) = entity.get("target").filter(|t| !t.is_empty()) else {
                continue;
            };
            let Some((id, target_ent)) = world.entities.iter().enumerate().find(|(_, e)| {
                e.get("targetname")
                    .is_some_and(|name| name.eq_ignore_ascii_case(target))
            }) else {
                continue;
            };
            let (mins, maxs) = target_bounds(world, target_ent);
            entries.insert(
                id,
                PortalWindow {
                    mins,
                    maxs,
                    fade_start: scalar(entity, "FadeStartDist", 128.),
                    fade_end: scalar(entity, "FadeDist", 512.),
                    limit: scalar(entity, "TranslucencyLimit", 0.2).clamp(0., 1.),
                },
            );
        }
        Self { entries }
    }

    pub(crate) fn contains(&self, id: usize) -> bool {
        self.entries.contains_key(&id)
    }

    pub(crate) fn get(&self, id: usize) -> Option<&PortalWindow> {
        self.entries.get(&id)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn scalar(entity: &Entity, key: &str, default: f32) -> f32 {
    entity
        .get(key)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn target_bounds(world: &World, entity: &Entity) -> (glam::Vec3, glam::Vec3) {
    let origin = entity.origin();
    let brush = entity
        .get("model")
        .and_then(|m| m.strip_prefix('*'))
        .and_then(|s| s.parse::<usize>().ok())
        .and_then(|id| world.brush_models.iter().find(|b| b.id == id));
    let Some(brush) = brush else {
        return (origin, origin);
    };
    let mut mins = glam::Vec3::splat(f32::INFINITY);
    let mut maxs = glam::Vec3::splat(f32::NEG_INFINITY);
    let mut any = false;
    for surface in &brush.surfaces {
        for v in &surface.vertices {
            let p = v.position + origin;
            mins = mins.min(p);
            maxs = maxs.max(p);
            any = true;
        }
    }
    if any { (mins, maxs) } else { (origin, origin) }
}

/// Marks a map-spawned draw owned by a `func_areaportalwindow` target entity.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct PortalWindowDraw(pub usize);

/// Updates `func_areaportalwindow` brush opacity from the nearest active world camera, and
/// hides fully transparent windows (`alpha <= 0.001`). Runs after [`crate::visibility::present`]
/// so PVS- or simulation-hidden draws stay hidden.
pub(crate) fn present_portal_windows(
    portal_windows: Option<Res<PortalWindows>>,
    warmup: Option<Res<super::variant_warmup::VariantWarmup>>,
    cameras: Query<
        (&Camera, &GlobalTransform, Option<&RenderLayers>),
        Without<crate::point_view::PointWorldCamera>,
    >,
    mut draws: Query<(
        &PortalWindowDraw,
        &MeshMaterial3d<SourceMaterial>,
        &mut Visibility,
    )>,
    (game, mut materials): (
        Res<crate::gameplay::Gameplay>,
        ResMut<Assets<SourceMaterial>>,
    ),
) {
    let Some(portal_windows) = portal_windows.filter(|w| !w.is_empty()) else {
        return;
    };
    if warmup.is_some_and(|w| w.active()) {
        return;
    }
    let world_layers = RenderLayers::layer(0).with(5);
    let eyes: Vec<glam::Vec3> = cameras
        .iter()
        .filter(|(cam, _, layers)| {
            cam.is_active
                && layers
                    .unwrap_or(&RenderLayers::default())
                    .intersects(&world_layers)
        })
        .map(|(_, transform, _)| {
            glam::Vec3::from_array(crate::bevy_to_source(transform.translation()).to_array())
        })
        .collect();
    if eyes.is_empty() {
        return;
    }
    // GetFOVDistanceAdjustFactor: a zoomed view brings it nearer.
    let zoom = game.inventory.fov.distance_factor(game.scene.time);
    for (&PortalWindowDraw(id), MeshMaterial3d(handle), mut visibility) in &mut draws {
        if *visibility == Visibility::Hidden {
            continue;
        }
        let Some(window) = portal_windows.get(id) else {
            continue;
        };
        let dist = eyes
            .iter()
            .map(|&eye| window.distance(eye))
            .fold(f32::INFINITY, f32::min);
        let alpha = window.alpha(dist * zoom);
        if alpha <= 0.001 {
            *visibility = Visibility::Hidden;
        } else if materials
            .get(handle)
            .is_some_and(|m| (m.tint.w - alpha).abs() > 0.002 || (alpha >= 0.999 && m.tint.w < 1.))
            && let Some(mut mat) = materials.get_mut(handle)
        {
            mat.tint.w = alpha;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PortalWindow, PortalWindows};
    use modkit_core::{BrushModel, Entity, Surface, Vertex, World};

    #[test]
    fn resolves_target_brush_bounds_and_computes_distance_fade() {
        let ent = |props: &[(&str, &str)]| Entity {
            properties: props
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        };
        let brush = BrushModel {
            id: 7,
            surfaces: vec![Surface {
                material: "dev/dev_windowportal".into(),
                vertices: [
                    [-20., 0., -30.],
                    [20., 0., -30.],
                    [20., 0., 30.],
                    [-20., 0., 30.],
                ]
                .into_iter()
                .map(|position| Vertex {
                    position: position.into(),
                    normal: glam::Vec3::Y,
                    uv: Default::default(),
                    light_uv: Default::default(),
                    color: [255; 4],
                    skin: None,
                })
                .collect(),
                indices: vec![0, 1, 2, 0, 2, 3],
                lightmap: None,
                background: false,
                flex_source: None,
            }],
            ..Default::default()
        };
        let world = World {
            entities: vec![
                ent(&[
                    ("classname", "func_areaportalwindow"),
                    ("target", "win_fade"),
                    ("FadeStartDist", "1024"),
                    ("FadeDist", "2048"),
                    ("TranslucencyLimit", "0"),
                ]),
                ent(&[
                    ("classname", "func_illusionary"),
                    ("targetname", "win_fade"),
                    ("model", "*7"),
                    ("origin", "100 200 300"),
                ]),
            ],
            brush_models: vec![brush],
            ..Default::default()
        };
        let windows = PortalWindows::from_world(&world);
        assert!(!windows.contains(0));
        let win = windows.get(1).expect("target brush registered");
        assert_eq!(win.mins, glam::Vec3::new(80., 200., 270.));
        assert_eq!(win.maxs, glam::Vec3::new(120., 200., 330.));
        // Inside FadeStartDist: completely transparent (limit = 0).
        assert_eq!(win.distance(glam::Vec3::new(100., 200., 300.)), 0.);
        assert_eq!(win.alpha(150.), 0.);
        assert_eq!(win.alpha(1024.), 0.);
        // Halfway between FadeStartDist and FadeDist: 0.5 alpha.
        assert!((win.alpha(1536.) - 0.5).abs() < 1e-6);
        // Past FadeDist: opaque.
        assert_eq!(win.alpha(2500.), 1.);

        // TranslucencyLimit and degenerate fade range (start >= end).
        let clamp_win = PortalWindow {
            mins: glam::Vec3::ZERO,
            maxs: glam::Vec3::ZERO,
            fade_start: 512.,
            fade_end: 512.,
            limit: 0.25,
        };
        assert_eq!(clamp_win.alpha(400.), 0.25);
        assert_eq!(clamp_win.alpha(512.), 1.);
    }

    #[test]
    fn a_zoomed_view_brings_a_window_nearer() {
        use super::{PortalWindowDraw, SourceMaterial, present_portal_windows};
        use bevy::{ecs::system::RunSystemOnce, prelude::*};
        let hidden = |zoomed: bool| {
            let window = PortalWindow {
                mins: glam::Vec3::ZERO,
                maxs: glam::Vec3::ZERO,
                fade_start: 1024.,
                fade_end: 2048.,
                limit: 0.,
            };
            let mut game = crate::gameplay::Gameplay::synthetic(modkit_core::World::default());
            if zoomed {
                game.inventory.fov.set(20, 0., 0.);
            }
            let mut world = bevy::prelude::World::new();
            world.insert_resource(game);
            world.insert_resource(PortalWindows {
                entries: [(1, window)].into_iter().collect(),
            });
            world.init_resource::<Assets<SourceMaterial>>();
            world.spawn((Camera::default(), GlobalTransform::from_xyz(2000., 0., 0.)));
            let handle = MeshMaterial3d(Handle::<SourceMaterial>::default());
            let draw = world
                .spawn((PortalWindowDraw(1), handle, Visibility::Inherited))
                .id();
            world.run_system_once(present_portal_windows).unwrap();
            *world.get::<Visibility>(draw).unwrap() == Visibility::Hidden
        };
        assert!(!hidden(false) && hidden(true));
    }
}
