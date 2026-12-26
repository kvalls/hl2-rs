//! Per-camera `DistanceFog` driver for world (`env_fog_controller`), 3D skybox (`sky_camera`),
//! monitor (`point_camera`) and scene-camera (the intro) views.

use crate::rendering::water::overlay;
use crate::{
    FlyCamera, bevy_to_source, gameplay::Gameplay, intro_view::IntroCamera,
    monitors::MonitorCamera, rendering::water::WaterSurface, sky::SkyCamera,
};
use bevy::ecs::{
    query::{With, Without},
    system::{Query, Res},
};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::{Color, Commands, Entity, Mut, Projection, Transform};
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
type IntroFogQuery<'w, 's> = Query<
    'w,
    's,
    &'static mut DistanceFog,
    (
        With<IntroCamera>,
        Without<FlyCamera>,
        Without<SkyCamera>,
        Without<MonitorCamera>,
    ),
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

/// The map's fog as a view looking along `forward` (Source axes) sees it; `hdr`: with the
/// colours the map keeps for HDR.
pub(crate) fn of_world(game: &Gameplay, forward: glam::Vec3, hdr: bool) -> DistanceFog {
    let forward = bevy::math::Vec3::from_array(forward.to_array());
    let fog = &game.scene.fog;
    to_distance_fog(fog.world_sample(forward, game.scene.time, hdr).as_ref())
}

pub(crate) fn fog_eq(a: &DistanceFog, b: &DistanceFog) -> bool {
    a.color == b.color
        && a.directional_light_color == b.directional_light_color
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

fn nearest_above_water(
    eye_source: glam::Vec3,
    surfaces: impl Iterator<Item = WaterSurface>,
) -> Option<WaterSurface> {
    surfaces
        .filter(|s| s.spec.above_water && s.spec.fog_enable && s.max.z < eye_source.z)
        .min_by(|a, b| {
            let da = eye_source.clamp(a.min, a.max).distance_squared(eye_source);
            let db = eye_source.clamp(b.min, b.max).distance_squared(eye_source);
            da.total_cmp(&db)
        })
}

fn resolve_fly_fog(
    world_fog: Option<&ResolvedFog>,
    liquid: Option<(crate::assets::water::Water, f32)>,
    above_water: Option<WaterSurface>,
) -> DistanceFog {
    if let Some((water, height)) = liquid {
        let [r, g, b] = water.fog;
        let [start, end] = water.fog_range;
        return DistanceFog {
            color: Color::linear_rgb(r, g, b),
            // An eye in the water, and how high that reaches (source_fog.wesl).
            directional_light_color: Color::linear_rgba(1., height, 0., 0.),
            falloff: FogFalloff::Linear { start, end },
            ..disabled_fog()
        };
    }
    let mut fog = to_distance_fog(world_fog);
    if let Some(surface) = above_water {
        // An eye over a surface: its height and how fast things get lost under it.
        let [start, end] = surface.spec.fog_range;
        let lost = 1. / (end - start).max(1.);
        fog.directional_light_color = Color::linear_rgba(-1., surface.max.z, lost, 0.);
    }
    fog
}

fn sync_fog(mut current: Mut<'_, DistanceFog>, desired: DistanceFog) {
    if !fog_eq(&current, &desired) {
        *current = desired;
    }
}

type PostViews<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        Option<&'static overlay::Warp>,
        bevy::prelude::Has<crate::bloom::SourceBloom>,
    ),
    bevy::prelude::Or<(With<crate::bloom::SourceBloom>, With<overlay::Warp>)>,
>;

pub(crate) fn present(
    (mut commands, overlays, views): (Commands, Option<Res<overlay::Overlays>>, PostViews),
    game: Res<Gameplay>,
    console: Option<Res<crate::ui_host::Console>>,
    monitors: Option<Res<crate::monitors::Monitors>>,
    layers: Option<Res<crate::sky::Sky>>,
    water_surfaces: Query<&WaterSurface>,
    (mut fly, mut sky, mut monitor, mut intro): (
        FlyCameraQuery,
        SkyFogQuery,
        MonitorFogQuery,
        IntroFogQuery,
    ),
) {
    let Ok((fly_transform, fly_fog, mut fly_projection)) = fly.single_mut() else {
        return;
    };
    let forward_source = bevy_to_source(fly_transform.forward().as_vec3());
    let eye_source = bevy_to_source(fly_transform.translation);
    let fog_enable = console.as_ref().is_none_or(|c| c.source.fog_enable);
    let sky_fog_enable = fog_enable && console.as_ref().is_none_or(|c| c.source.fog_enableskybox);

    let hdr = console
        .as_ref()
        .is_none_or(|c| c.source.config.video.hdr.is_hdr());
    let (fog, time) = (&game.scene.fog, game.scene.time);
    let world_fog = fog_enable
        .then(|| fog.world_sample(forward_source, time, hdr))
        .flatten();
    let volume = layers.as_deref().and_then(|s| s.submerged(eye_source));
    let warp = overlays
        .as_ref()
        .and_then(|o| o.at(volume?.0.overlay?, game.scene.time));
    for (entity, current, final_view) in &views {
        let desired = warp.as_ref().filter(|_| final_view);
        if desired != current {
            if let Some(w) = desired {
                commands.entity(entity).insert(w.clone());
            } else {
                commands.entity(entity).remove::<overlay::Warp>();
            }
        }
    }
    let liquid = volume.filter(|(water, _)| fog_enable && water.fog_enable);
    let above_water = (fog_enable && liquid.is_none())
        .then(|| nearest_above_water(eye_source, water_surfaces.iter().copied()))
        .flatten();
    let desired = resolve_fly_fog(world_fog.as_ref(), liquid, above_water);
    sync_fog(fly_fog, desired);

    let far = world_fog.as_ref().and_then(|f| f.farz).unwrap_or(32000.);
    if let Projection::Perspective(p) = &mut *fly_projection {
        let clamped = far.max(p.near + 1.);
        if (p.far - clamped).abs() > 1e-3 {
            p.far = clamped;
        }
    }

    let sky_fog = sky_fog_enable
        .then(|| fog.sky_sample(forward_source, hdr))
        .flatten();
    for camera_fog in &mut sky {
        sync_fog(camera_fog, to_distance_fog(sky_fog.as_ref()));
    }
    for camera_fog in &mut intro {
        sync_fog(camera_fog, to_distance_fog(world_fog.as_ref()));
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

    #[test]
    fn water_fog_marks_submerged_and_above_water_plane_in_directional_light_color() {
        let mut spec = crate::rendering::water::tests::sample_spec(true);
        spec.fog_range = [4., 180.];
        let submerged = resolve_fly_fog(None, Some((spec, -96.)), None);
        let encoded = submerged.directional_light_color.to_linear();
        assert_eq!([encoded.red, encoded.green], [1., -96.]);

        let surface = WaterSurface {
            spec,
            min: glam::Vec3::new(-100., -100., -96.),
            max: glam::Vec3::new(100., 100., -96.),
        };
        let above = resolve_fly_fog(
            None,
            None,
            nearest_above_water(glam::Vec3::new(0., 0., 32.), [surface].into_iter()),
        );
        let encoded = above.directional_light_color.to_linear();
        assert_eq!(
            [encoded.red, encoded.green, encoded.blue],
            [-1., -96., 1. / 176.]
        );

        let disabled_surface = WaterSurface {
            spec: crate::assets::water::Water {
                fog_enable: false,
                ..spec
            },
            ..surface
        };
        assert!(
            nearest_above_water(glam::Vec3::new(0., 0., 32.), [disabled_surface].into_iter())
                .is_none()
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
    let (volume, surface) = view.submerged(eye).unwrap();
    assert!((-1176. ..=-1048.).contains(&surface), "{surface}");
    assert!(volume.overlay.is_none());
    assert!(volume.fog_range[1] > volume.fog_range[0]);
    assert!(view.submerged(eye.with_z(-1048.)).is_none());
}

#[test]
#[ignore = "requires installed Coast 03"]
fn owned_underwater_overlay() {
    let root = source_assets::install::discover().unwrap();
    let map = crate::assets::load(&root, "hl2", "d2_coast_03").unwrap();
    let view = crate::sky::Sky::new(map.bsp, None, None, map.volume_fog);
    let eye = glam::Vec3::new(0., -5888., -36.);
    let (volume, surface) = view.submerged(eye).expect("under the coast surface");
    assert!((-36. ..=48.).contains(&surface), "{surface}");
    // The view fills with the look of the surface's underside: darker, and from 256 behind the eye.
    assert_eq!(volume.fog_range, [-256., 512.]);
    assert!(volume.fog[2] < 0.01, "{:?}", volume.fog);
    let warp = &map.water.overlays[volume.overlay.expect("bottom material overlay")];
    assert!(warp.effect.blur);
    assert_eq!(warp.effect.amount, 0.04);
    assert!((warp.effect.scroll[0] - 0.07071).abs() < 0.0001);
    assert!(view.submerged(eye.with_z(48.)).is_none());
}
