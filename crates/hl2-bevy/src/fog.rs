//! Per-camera `DistanceFog` driver for world (`env_fog_controller`), 3D skybox (`sky_camera`),
//! and monitor (`point_camera`) views.

use crate::{
    FlyCamera, bevy_to_source, gameplay::Gameplay, monitors::MonitorCamera, sky::SkyCamera,
};
use bevy::ecs::{
    query::{With, Without},
    system::{Query, Res},
};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::{Color, Mut, Projection, Transform};
#[cfg(test)]
use bevy::prelude::{DetectChanges, World};
use hl2_simulation::fog::ResolvedFog;

type FlyCameraQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        &'static mut DistanceFog,
        &'static mut Projection,
    ),
    With<FlyCamera>,
>;
type SkyFogQuery<'w, 's> =
    Query<'w, 's, &'static mut DistanceFog, (With<SkyCamera>, Without<FlyCamera>)>;
type MonitorFogQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut DistanceFog,
    (With<MonitorCamera>, Without<FlyCamera>, Without<SkyCamera>),
>;

/// Returns a `DistanceFog` with zero density so the view shader computes zero fog.
pub(crate) fn disabled_fog() -> DistanceFog {
    DistanceFog {
        color: Color::NONE,
        directional_light_color: Color::NONE,
        directional_light_exponent: 1.,
        falloff: FogFalloff::Linear { start: 0., end: 1. },
    }
}

fn to_distance_fog(resolved: Option<&ResolvedFog>) -> DistanceFog {
    let Some(r) = resolved else {
        return disabled_fog();
    };
    DistanceFog {
        color: Color::srgba(
            r.color_srgb[0],
            r.color_srgb[1],
            r.color_srgb[2],
            r.max_density.clamp(0., 1.),
        ),
        directional_light_color: Color::NONE,
        directional_light_exponent: if r.radial { 1. } else { 0. },
        falloff: FogFalloff::Linear {
            start: r.start,
            end: r.end,
        },
    }
}

pub(crate) fn fog_eq(a: &DistanceFog, b: &DistanceFog) -> bool {
    a.color == b.color
        && a.directional_light_exponent == b.directional_light_exponent
        && match (&a.falloff, &b.falloff) {
            (
                FogFalloff::Linear {
                    start: as_,
                    end: ae,
                },
                FogFalloff::Linear { start: bs, end: be },
            ) => as_ == bs && ae == be,
            _ => false,
        }
}

fn sync_fog(mut current: Mut<'_, DistanceFog>, desired: DistanceFog) {
    if !fog_eq(&current, &desired) {
        *current = desired;
    }
}

pub(crate) fn present(
    game: Res<Gameplay>,
    console: Option<Res<crate::ui_host::Console>>,
    monitors: Option<Res<crate::monitors::Monitors>>,
    layers: Option<Res<crate::sky::Sky>>,
    mut fly: FlyCameraQuery,
    mut sky: SkyFogQuery,
    mut monitor: MonitorFogQuery,
) {
    let Ok((fly_transform, fly_fog, mut fly_projection)) = fly.single_mut() else {
        return;
    };
    let forward_source = bevy_to_source(fly_transform.forward().as_vec3());
    let fog_enable = console.as_ref().is_none_or(|c| c.source.fog_enable);
    let sky_fog_enable = fog_enable && console.as_ref().is_none_or(|c| c.source.fog_enableskybox);

    let world_fog = fog_enable
        .then(|| game.scene.fog.world_sample(forward_source, game.scene.time))
        .flatten();
    let liquid = layers
        .as_deref()
        .filter(|_| fog_enable)
        .and_then(|s| s.submerged(bevy_to_source(fly_transform.translation)));
    let desired = liquid.map_or_else(
        || to_distance_fog(world_fog.as_ref()),
        |water| {
            let [r, g, b] = water.fog;
            let [start, end] = water.fog_range;
            DistanceFog {
                color: Color::linear_rgb(r, g, b),
                falloff: FogFalloff::Linear { start, end },
                ..disabled_fog()
            }
        },
    );
    sync_fog(fly_fog, desired);

    let far = world_fog.as_ref().and_then(|f| f.farz).unwrap_or(32000.);
    if let Projection::Perspective(p) = &mut *fly_projection {
        let clamped = far.max(p.near + 1.);
        if (p.far - clamped).abs() > 1e-3 {
            p.far = clamped;
        }
    }

    let sky_fog = sky_fog_enable
        .then(|| game.scene.fog.sky_sample(forward_source))
        .flatten();
    for camera_fog in &mut sky {
        sync_fog(camera_fog, to_distance_fog(sky_fog.as_ref()));
    }

    let monitor_fog = fog_enable
        .then(|| {
            monitors
                .as_ref()
                .and_then(|m| m.selected())
                .and_then(|id| game.scene.monitors.cameras.get(&id))
                .filter(|cam| cam.fog_enabled)
                .map(|cam| ResolvedFog {
                    color_srgb: cam.fog_color.map(|c| f32::from(c) / 255.),
                    start: cam.fog_start,
                    end: cam.fog_end,
                    max_density: 1.,
                    radial: true,
                    farz: None,
                })
        })
        .flatten();
    for camera_fog in &mut monitor {
        sync_fog(camera_fog, to_distance_fog(monitor_fog.as_ref()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_resolved_fog_and_preserves_disabled_equality() {
        let off = to_distance_fog(None);
        assert!(fog_eq(&off, &disabled_fog()));

        let radial = ResolvedFog {
            color_srgb: [0.5, 0.25, 0.75],
            start: 128.,
            end: 1024.,
            max_density: 0.85,
            radial: true,
            farz: Some(4096.),
        };
        let converted = to_distance_fog(Some(&radial));
        assert!(!fog_eq(&off, &converted));
        assert_eq!(converted.directional_light_exponent, 1.);
        assert_eq!(converted.color, Color::srgba(0.5, 0.25, 0.75, 0.85));
        match converted.falloff {
            FogFalloff::Linear { start, end } => {
                assert_eq!(start, 128.);
                assert_eq!(end, 1024.);
            }
            _ => panic!("expected linear fog falloff"),
        }

        let planar = ResolvedFog {
            radial: false,
            ..radial
        };
        assert_eq!(
            to_distance_fog(Some(&planar)).directional_light_exponent,
            0.
        );
    }

    #[test]
    fn sync_fog_skips_redundant_writes_to_avoid_change_detection() {
        let resolved = ResolvedFog {
            color_srgb: [0.2, 0.4, 0.6],
            start: 100.,
            end: 500.,
            max_density: 1.,
            radial: true,
            farz: None,
        };
        let desired = to_distance_fog(Some(&resolved));
        let mut world = World::new();
        let entity = world.spawn(desired.clone()).id();
        world.clear_trackers();
        let mut mut_fog = world.get_mut::<DistanceFog>(entity).unwrap();
        sync_fog(mut_fog.reborrow(), desired);
        assert!(
            !world
                .entity(entity)
                .get_ref::<DistanceFog>()
                .unwrap()
                .is_changed()
        );
    }
}

#[test]
#[ignore = "requires installed Canals 03"]
fn owned_underwater_fog() {
    let root = source_assets::install::discover().unwrap();
    let map = crate::assets::load(&root, "hl2", "d1_canals_03").unwrap();
    let view = crate::sky::Sky::new(map.bsp, None, None, map.volume_fog);
    let eye = glam::Vec3::new(-946., -800., -1176.);
    let volume = view.submerged(eye).unwrap();
    assert!(volume.fog_range[1] > volume.fog_range[0]);
    assert!(view.submerged(eye.with_z(-1048.)).is_none());
}
