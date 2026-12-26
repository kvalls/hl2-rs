//! Distance fog of every view: the world's (`env_fog_controller`), the 3D skybox's (`sky_camera`)
//! and a monitor's (`point_camera`), handed to the shaders as each camera's `DistanceFog`
//! (`shaders/source_fog.wesl`). From @OrbitalMan's PR #5.
use crate::{
    FlyCamera, bevy_to_source,
    gameplay::Gameplay,
    intro_view::IntroCamera,
    monitors::{MonitorCamera, Monitors},
    sky::SkyCamera,
    ui_host::Console,
};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::{
    App, Color, Has, IntoScheduleConfigs, Mut, Or, PostUpdate, Projection, Query, Res, Transform,
    TransformSystems, With, Without,
};
use hl2_simulation::fog::ResolvedFog;

/// Every view's fog, once each looks from where it stands.
pub(crate) fn plugin(app: &mut App) {
    let views = present.after(crate::monitors::present);
    app.add_systems(PostUpdate, views.before(TransformSystems::Propagate));
}

/// How far a view reaches where the map's fog sets no far plane (Source's default `farz`).
pub(crate) const FAR: f32 = 32000.;

/// The fog of a view that has none: no density.
pub(crate) fn disabled() -> DistanceFog {
    DistanceFog {
        color: Color::NONE,
        directional_light_color: Color::NONE,
        directional_light_exponent: 1.,
        falloff: FogFalloff::Linear { start: 0., end: 1. },
    }
}

/// `color.a` is the greatest density, `directional_light_exponent` 1 where the distance is
/// measured from the eye and 0 where it is along the view.
fn to_distance_fog(resolved: Option<&ResolvedFog>) -> DistanceFog {
    let Some(fog) = resolved else {
        return disabled();
    };
    let [r, g, b] = fog.color_srgb;
    DistanceFog {
        color: Color::srgba(r, g, b, fog.max_density.clamp(0., 1.)),
        directional_light_color: Color::NONE,
        directional_light_exponent: f32::from(u8::from(fog.radial)),
        falloff: FogFalloff::Linear {
            start: fog.start,
            end: fog.end,
        },
    }
}

fn same(a: &DistanceFog, b: &DistanceFog) -> bool {
    let range = |fog: &DistanceFog| match fog.falloff {
        FogFalloff::Linear { start, end } => Some((start, end)),
        _ => None,
    };
    a.color == b.color
        && a.directional_light_exponent == b.directional_light_exponent
        && range(a) == range(b)
}

/// Uploads a view's fog only when it is another.
fn sync(mut current: Mut<'_, DistanceFog>, desired: DistanceFog) {
    if !same(&current, &desired) {
        *current = desired;
    }
}

/// The fog of the monitor that is drawn (`CPointCamera`).
fn of_monitor(game: &Gameplay, monitors: &Monitors) -> Option<ResolvedFog> {
    let camera = game.scene.monitors.cameras.get(&monitors.selected()?)?;
    camera.fog_enabled.then(|| ResolvedFog {
        color_srgb: camera.fog_color.map(|c| f32::from(c) / 255.),
        start: camera.fog_start,
        end: camera.fog_end,
        max_density: 1.,
        radial: true,
        farz: None,
    })
}

type FlyView<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        &'static mut DistanceFog,
        &'static mut Projection,
    ),
    With<FlyCamera>,
>;
/// The other views: the 3D skybox, the intro's camera and the monitors'.
type OtherViews<'w, 's> = Query<
    'w,
    's,
    (&'static mut DistanceFog, Has<SkyCamera>, Has<IntroCamera>),
    (
        Without<FlyCamera>,
        Or<(With<SkyCamera>, With<IntroCamera>, With<MonitorCamera>)>,
    ),
>;

pub(crate) fn present(
    game: Res<Gameplay>,
    monitors: Option<Res<Monitors>>,
    console: Option<Res<Console>>,
    (mut fly, mut others): (FlyView, OtherViews),
) {
    let Ok((transform, fly_fog, mut projection)) = fly.single_mut() else {
        return;
    };
    let forward = bevy_to_source(transform.forward().as_vec3());
    let forward = glam::Vec3::from_array(forward.to_array());
    let hdr = (console.as_ref()).is_none_or(|ui| ui.source.config.video.hdr.is_hdr());
    let sample = game.scene.fog.world_sample(forward, game.scene.time, hdr);
    let world = to_distance_fog(sample.as_ref());
    sync(fly_fog, world.clone());
    let far = sample.and_then(|fog| fog.farz).unwrap_or(FAR);
    if matches!(&*projection, Projection::Perspective(p) if p.far != far)
        && let Projection::Perspective(lens) = &mut *projection
    {
        lens.far = far;
    }
    for (fog, sky, intro) in &mut others {
        let desired = if intro {
            world.clone()
        } else if sky {
            to_distance_fog(game.scene.fog.sky_sample(forward, hdr).as_ref())
        } else {
            let feed = monitors.as_ref().and_then(|m| of_monitor(&game, m));
            to_distance_fog(feed.as_ref())
        };
        sync(fog, desired);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resolved_fog_keeps_its_colour_range_density_and_shape() {
        assert!(same(&to_distance_fog(None), &disabled()));
        let radial = ResolvedFog {
            color_srgb: [0.5, 0.25, 0.75],
            start: 128.,
            end: 1024.,
            max_density: 0.85,
            radial: true,
            farz: Some(4096.),
        };
        let fog = to_distance_fog(Some(&radial));
        assert_eq!(fog.color, Color::srgba(0.5, 0.25, 0.75, 0.85));
        assert_eq!(fog.directional_light_exponent, 1.);
        let range = matches!(fog.falloff, FogFalloff::Linear { start, end } if (start, end) == (128., 1024.));
        assert!(range);
        assert!(!same(&fog, &disabled()));
        let along = ResolvedFog {
            radial: false,
            ..radial
        };
        assert!(!same(&fog, &to_distance_fog(Some(&along))));
    }
}
