//! Shutter-interval multi-sample motion blur for flying ejected shells when Advanced motion blur
//! is enabled.
use super::BlurFrame;
use bevy::{
    asset::{Assets, Handle},
    camera::{Camera, Projection, visibility::RenderLayers},
    ecs::{
        component::Component,
        entity::Entity,
        query::{With, Without},
        system::{Commands, Local, Query, Res, ResMut},
    },
    light::NotShadowCaster,
    math::{Mat4, UVec2, Vec2, Vec3, Vec4},
    mesh::Mesh3d,
    pbr::MeshMaterial3d,
    prelude::{Transform, Visibility},
    time::{Real, Time},
};
use hl2_bevy::{FlyCamera, ShellDraw, rendering::SourceMaterial, video::GameFrame};
use std::collections::HashMap;

const REFERENCE_FRAME: f32 = 1.0 / 60.0;
const SHUTTER_SCALE: f32 = 1.25;
const MAX_EXPOSURE: f32 = 1.25 / 30.0;
const MAX_BLUR_UV: f32 = 0.12;
const MIN_PIXEL_MOTION: f32 = 1.5;
const MIN_SAMPLES: usize = 4;
const MAX_SAMPLES: usize = 20;
const MIN_TARGET_OPACITY: f32 = 0.42;
const MAX_TARGET_OPACITY: f32 = 0.95;
const NEAR_W: f32 = 0.01;

#[derive(Component)]
pub(super) struct ShellBlurGhost;

struct ShellTrail {
    material: Handle<SourceMaterial>,
    ghosts: Vec<Entity>,
}

#[derive(Default)]
pub(super) struct ShellBlurState {
    smoothed_dt: f32,
    trails: HashMap<Entity, ShellTrail>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BlurPlan {
    t_span: f32,
    samples: usize,
    sample_alpha: f32,
}

fn exposure_seconds(delta: f32, smoothed: &mut f32) -> f32 {
    if delta > 0.0 {
        *smoothed = if *smoothed <= 0.0 {
            delta
        } else {
            *smoothed + (delta - *smoothed) * 0.2
        };
    }
    let dt = if *smoothed > 0.0 {
        *smoothed
    } else {
        REFERENCE_FRAME
    };
    (dt.max(REFERENCE_FRAME) * SHUTTER_SCALE).min(MAX_EXPOSURE)
}

fn project_uv(c: Vec4) -> Vec2 {
    Vec2::new(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5)
}

fn project_segment(clip_from_world: Mat4, p_start: Vec3, p_end: Vec3) -> Option<(Vec2, Vec2)> {
    let mut c_start = clip_from_world * p_start.extend(1.0);
    let mut c_end = clip_from_world * p_end.extend(1.0);
    if c_start.w <= NEAR_W && c_end.w <= NEAR_W {
        return None;
    }
    if c_start.w <= NEAR_W {
        let t = (NEAR_W - c_start.w) / (c_end.w - c_start.w);
        c_start = c_start + (c_end - c_start) * t;
        c_start.w = NEAR_W;
    } else if c_end.w <= NEAR_W {
        let t = (NEAR_W - c_end.w) / (c_start.w - c_end.w);
        c_end = c_end + (c_start - c_end) * t;
        c_end.w = NEAR_W;
    }
    let uv_start = project_uv(c_start);
    let uv_end = project_uv(c_end);
    if !uv_start.is_finite() || !uv_end.is_finite() {
        return None;
    }
    let in_view =
        |uv: Vec2| uv.cmpge(Vec2::splat(-0.25)).all() && uv.cmple(Vec2::splat(1.25)).all();
    if !in_view(uv_start) && !in_view(uv_end) {
        return None;
    }
    Some((uv_start, uv_end))
}

fn plan_blur(
    shell: &ShellDraw,
    exposure: f32,
    cam_pos: Vec3,
    clip_from_world: Mat4,
    focal_px: f32,
    viewport: UVec2,
) -> Option<BlurPlan> {
    if shell.resting || shell.segment_age <= 1e-4 || shell.alpha <= 1e-3 || exposure <= 0.0 {
        return None;
    }
    let mut t_span = exposure.min(shell.segment_age);
    let p_end = shell.transform_at(0.0).translation;
    let p_start = shell.transform_at(-t_span).translation;
    let (uv_start, uv_end) = project_segment(clip_from_world, p_start, p_end)?;

    let delta_uv = uv_end - uv_start;
    let uv_len = delta_uv.length();
    let uv_scale = if uv_len > MAX_BLUR_UV {
        let s = MAX_BLUR_UV / uv_len;
        t_span *= s;
        s
    } else {
        1.0
    };
    let px_len = (delta_uv * viewport.as_vec2()).length() * uv_scale;
    let world_travel = (shell.velocity * t_span).length();
    let dist = (p_end - cam_pos).length().max(1.0);
    let spin_px = shell.angular_velocity.length().to_radians()
        * t_span
        * (shell.length * 0.5)
        * (focal_px / dist);
    let effective_px = px_len.max(spin_px);
    if effective_px < MIN_PIXEL_MOTION {
        return None;
    }

    let by_geom = (world_travel / (0.45 * shell.diameter.max(0.1))).ceil() as usize + 1;
    let by_spin = (shell.angular_velocity.length() * t_span / 8.0).ceil() as usize + 1;
    let by_px = (effective_px / 2.0).ceil() as usize + 1;
    let samples = by_geom
        .max(by_spin)
        .min(by_px.max(MIN_SAMPLES))
        .clamp(MIN_SAMPLES, MAX_SAMPLES);

    let eff_size: f32 = 0.5 * (shell.diameter + shell.length);
    let fill: f32 = eff_size / (world_travel + eff_size);
    let target_opacity: f32 =
        (shell.alpha * fill.clamp(MIN_TARGET_OPACITY, MAX_TARGET_OPACITY)).clamp(0.0, 0.98);
    let overlap: f32 = (samples as f32 * fill).max(1.0);
    let sample_alpha: f32 = (1.0 - (1.0 - target_opacity).powf(1.0 / overlap)).clamp(0.02, 0.98);

    Some(BlurPlan {
        t_span,
        samples,
        sample_alpha,
    })
}

fn teardown_trail(
    commands: &mut Commands,
    materials: &mut Assets<SourceMaterial>,
    trail: ShellTrail,
) {
    for ghost in trail.ghosts {
        if let Ok(mut cmd) = commands.get_entity(ghost) {
            cmd.try_despawn();
        }
    }
    materials.remove(&trail.material);
}

type WorldCamQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Camera, &'static Transform, &'static Projection),
    (With<FlyCamera>, Without<ShellDraw>, Without<ShellBlurGhost>),
>;

type ShellsQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static ShellDraw,
        &'static Mesh3d,
        &'static MeshMaterial3d<SourceMaterial>,
        &'static mut Visibility,
    ),
    Without<ShellBlurGhost>,
>;

type GhostsQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (With<ShellBlurGhost>, Without<ShellDraw>, Without<FlyCamera>),
>;

fn clear_all_trails(
    commands: &mut Commands,
    materials: &mut Assets<SourceMaterial>,
    state: &mut ShellBlurState,
    shells: &mut ShellsQuery,
) {
    if state.trails.is_empty() {
        return;
    }
    for (entity, trail) in state.trails.drain() {
        if let Ok((_, _, _, _, mut vis)) = shells.get_mut(entity)
            && *vis != Visibility::Visible
        {
            *vis = Visibility::Visible;
        }
        teardown_trail(commands, materials, trail);
    }
}

type ShellTarget<'a> = (
    Entity,
    &'a ShellDraw,
    &'a Mesh3d,
    &'a MeshMaterial3d<SourceMaterial>,
    &'a mut Visibility,
);

fn sync_shell_trail(
    commands: &mut Commands,
    materials: &mut Assets<SourceMaterial>,
    ghosts: &mut GhostsQuery,
    state: &mut ShellBlurState,
    (entity, shell, mesh, mat_handle, vis): ShellTarget<'_>,
    plan: BlurPlan,
) {
    let Some(base_mat) = materials.get(&mat_handle.0).cloned() else {
        return;
    };
    if *vis != Visibility::Hidden {
        *vis = Visibility::Hidden;
    }

    let trail = state.trails.entry(entity).or_insert_with(|| ShellTrail {
        material: materials.add(base_mat.with_blended_opacity(plan.sample_alpha)),
        ghosts: Vec::new(),
    });
    let differs = materials
        .get(&trail.material)
        .is_some_and(|m| m.blended_differs(&base_mat, plan.sample_alpha));
    if differs && let Some(mut trail_mat) = materials.get_mut(&trail.material) {
        trail_mat.sync_blended_from(&base_mat, plan.sample_alpha);
    }

    let denom = (plan.samples - 1) as f32;
    for i in 0..plan.samples {
        let t = -plan.t_span * (i as f32) / denom;
        let tf = shell.transform_at(t);
        if let Some(&ghost_entity) = trail.ghosts.get(i) {
            if let Ok((mut g_tf, mut g_vis)) = ghosts.get_mut(ghost_entity) {
                *g_tf = tf;
                if *g_vis != Visibility::Visible {
                    *g_vis = Visibility::Visible;
                }
            }
        } else {
            let ghost = commands
                .spawn((
                    Mesh3d(mesh.0.clone()),
                    MeshMaterial3d(trail.material.clone()),
                    RenderLayers::layer(0),
                    NotShadowCaster,
                    tf,
                    Visibility::Visible,
                    ShellBlurGhost,
                ))
                .id();
            trail.ghosts.push(ghost);
        }
    }
    for &ghost_entity in trail.ghosts.iter().skip(plan.samples) {
        if let Ok((_, mut g_vis)) = ghosts.get_mut(ghost_entity)
            && *g_vis != Visibility::Hidden
        {
            *g_vis = Visibility::Hidden;
        }
    }
}

type FrameContext<'w> = (
    Option<Res<'w, BlurFrame>>,
    Res<'w, Time<Real>>,
    Option<Res<'w, GameFrame>>,
);

pub(super) fn update(
    mut commands: Commands,
    (frame, time, game_frame): FrameContext<'_>,
    mut state: Local<ShellBlurState>,
    world_cam: WorldCamQuery,
    mut shells: ShellsQuery,
    mut ghosts: GhostsQuery,
    mut materials: ResMut<Assets<SourceMaterial>>,
) {
    let exposure = exposure_seconds(time.delta_secs(), &mut state.smoothed_dt);
    let enabled = frame.is_some_and(|f| f.shells);
    let Ok((camera, cam_tf, projection)) = world_cam.single() else {
        clear_all_trails(&mut commands, &mut materials, &mut state, &mut shells);
        return;
    };
    if !enabled || !camera.is_active {
        clear_all_trails(&mut commands, &mut materials, &mut state, &mut shells);
        return;
    }

    let dead: Vec<Entity> = state
        .trails
        .keys()
        .copied()
        .filter(|e| shells.get(*e).is_err())
        .collect();
    for entity in dead {
        if let Some(trail) = state.trails.remove(&entity) {
            teardown_trail(&mut commands, &mut materials, trail);
        }
    }

    let viewport = camera
        .physical_viewport_size()
        .or_else(|| game_frame.map(|f| f.resolution))
        .unwrap_or(UVec2::new(1280, 720));
    let clip = projection.get_clip_from_view();
    let clip_from_world = clip * cam_tf.to_matrix().inverse();
    let focal_px = (clip.x_axis.x.abs() * viewport.x as f32)
        .max(clip.y_axis.y.abs() * viewport.y as f32)
        * 0.5;

    for (entity, shell, mesh, mat_handle, mut vis) in &mut shells {
        if let Some(plan) = plan_blur(
            shell,
            exposure,
            cam_tf.translation,
            clip_from_world,
            focal_px,
            viewport,
        ) {
            sync_shell_trail(
                &mut commands,
                &mut materials,
                &mut ghosts,
                &mut state,
                (entity, shell, mesh, mat_handle, &mut vis),
                plan,
            );
        } else {
            if let Some(trail) = state.trails.remove(&entity) {
                teardown_trail(&mut commands, &mut materials, trail);
            }
            if *vis != Visibility::Visible {
                *vis = Visibility::Visible;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;

    fn sample_shell() -> ShellDraw {
        ShellDraw {
            position: glam::Vec3::new(0.0, 0.0, 0.0),
            velocity: glam::Vec3::new(180.0, 0.0, 0.0),
            angles: glam::Vec3::ZERO,
            angular_velocity: glam::Vec3::new(600.0, 300.0, 0.0),
            segment_age: 0.1,
            resting: false,
            alpha: 1.0,
            diameter: 0.45,
            length: 1.3,
        }
    }

    fn test_camera_proj() -> (Vec3, Mat4, f32, UVec2) {
        let viewport = UVec2::new(1280, 720);
        let proj = Projection::Perspective(PerspectiveProjection {
            aspect_ratio: 1280.0 / 720.0,
            ..Default::default()
        });
        let cam_tf = Transform::from_xyz(0.0, 0.0, 30.0).looking_at(Vec3::ZERO, Vec3::Y);
        let clip = proj.get_clip_from_view();
        let clip_from_world = clip * cam_tf.to_matrix().inverse();
        let focal_px = (clip.x_axis.x.abs() * viewport.x as f32)
            .max(clip.y_axis.y.abs() * viewport.y as f32)
            * 0.5;
        (cam_tf.translation, clip_from_world, focal_px, viewport)
    }

    #[test]
    fn plan_blur_rejects_resting_or_zero_segment_and_clamps_exposure_and_uv() {
        let (cam_pos, clip_from_world, focal_px, viewport) = test_camera_proj();
        let mut shell = sample_shell();

        let active = plan_blur(&shell, 0.02, cam_pos, clip_from_world, focal_px, viewport)
            .expect("fast nearby flying shell must blur");
        assert!(active.samples >= MIN_SAMPLES && active.samples <= MAX_SAMPLES);
        assert!(active.sample_alpha >= 0.02 && active.sample_alpha <= 0.98);
        assert!((active.t_span - 0.02).abs() < 1e-4);

        // Bounce resets segment_age: never blurs backward before impact.
        shell.segment_age = 0.003;
        let post_bounce =
            plan_blur(&shell, 0.02, cam_pos, clip_from_world, focal_px, viewport).unwrap();
        assert!(post_bounce.t_span <= 0.003 + 1e-6);

        shell.resting = true;
        assert!(plan_blur(&shell, 0.02, cam_pos, clip_from_world, focal_px, viewport).is_none());

        // Extreme speed close to camera clamps streak within MAX_BLUR_UV.
        shell.resting = false;
        shell.segment_age = 0.1;
        shell.velocity = glam::Vec3::new(4000.0, 0.0, 0.0);
        let clamped =
            plan_blur(&shell, 0.02, cam_pos, clip_from_world, focal_px, viewport).unwrap();
        assert!(clamped.t_span < 0.02);

        // Stationary translation but fast spin still blurs within spin distance.
        shell.velocity = glam::Vec3::ZERO;
        shell.angular_velocity = glam::Vec3::new(0.0, 1024.0, 0.0);
        assert!(plan_blur(&shell, 0.02, cam_pos, clip_from_world, focal_px, viewport).is_some());
    }

    #[test]
    fn ecs_blur_lifecycle_spawns_blended_ghosts_restores_on_rest_disable_and_cleans_up_despawn() {
        let mut app = App::new();
        app.insert_resource(Time::<Real>::default());
        app.insert_resource(Assets::<SourceMaterial>::default());
        app.insert_resource(BlurFrame {
            shells: true,
            ..Default::default()
        });
        app.add_systems(Update, update);

        app.world_mut().spawn((
            FlyCamera,
            Camera::default(),
            Transform::from_xyz(0.0, 0.0, 30.0).looking_at(Vec3::ZERO, Vec3::Y),
            Projection::Perspective(PerspectiveProjection {
                aspect_ratio: 1280.0 / 720.0,
                ..Default::default()
            }),
        ));

        let shell_mat = app
            .world_mut()
            .resource_mut::<Assets<SourceMaterial>>()
            .add(SourceMaterial::default());
        let shell_entity = app
            .world_mut()
            .spawn((
                sample_shell(),
                Mesh3d(Handle::<Mesh>::default()),
                MeshMaterial3d(shell_mat),
                Transform::IDENTITY,
                Visibility::Visible,
            ))
            .id();

        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(shell_entity).unwrap(),
            Visibility::Hidden
        );
        let ghost_count = app
            .world_mut()
            .query_filtered::<Entity, With<ShellBlurGhost>>()
            .iter(app.world())
            .count();
        assert!(ghost_count >= MIN_SAMPLES);
        let ghost_mat_handle = app
            .world_mut()
            .query_filtered::<&MeshMaterial3d<SourceMaterial>, With<ShellBlurGhost>>()
            .iter(app.world())
            .next()
            .unwrap()
            .0
            .clone();
        assert!(
            app.world()
                .resource::<Assets<SourceMaterial>>()
                .get(&ghost_mat_handle)
                .unwrap()
                .is_blended()
        );

        // Resting restores original Visibility::Visible and removes ghosts.
        app.world_mut()
            .get_mut::<ShellDraw>(shell_entity)
            .unwrap()
            .resting = true;
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(shell_entity).unwrap(),
            Visibility::Visible
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<ShellBlurGhost>>()
                .iter(app.world())
                .count(),
            0
        );

        // Flying again spawns ghosts, then disabling BlurFrame.shells restores cleanly.
        app.world_mut()
            .get_mut::<ShellDraw>(shell_entity)
            .unwrap()
            .resting = false;
        app.update();
        assert!(
            app.world_mut()
                .query_filtered::<Entity, With<ShellBlurGhost>>()
                .iter(app.world())
                .count()
                >= MIN_SAMPLES
        );
        app.world_mut().resource_mut::<BlurFrame>().shells = false;
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(shell_entity).unwrap(),
            Visibility::Visible
        );
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<ShellBlurGhost>>()
                .iter(app.world())
                .count(),
            0
        );

        // Re-enable then despawn shell entity -> ghosts clean up.
        app.world_mut().resource_mut::<BlurFrame>().shells = true;
        app.update();
        assert!(
            app.world_mut()
                .query_filtered::<Entity, With<ShellBlurGhost>>()
                .iter(app.world())
                .count()
                >= MIN_SAMPLES
        );
        app.world_mut().entity_mut(shell_entity).despawn();
        app.update();
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<ShellBlurGhost>>()
                .iter(app.world())
                .count(),
            0
        );
    }
}
