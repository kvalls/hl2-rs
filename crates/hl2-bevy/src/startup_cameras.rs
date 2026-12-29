//! Spawns the frame, viewmodel and world cameras of the startup map.
use super::{FlyCamera, Options, bloom, camera, source_direction, source_to_bevy, tonemap, video};
use bevy::camera::MsaaWriteback;
use bevy::light::cluster::ClusterConfig;
use bevy::prelude::{
    Camera, Camera2d, Camera3d, ClearColorConfig, Commands, Msaa, PerspectiveProjection,
    Projection, Transform, Vec3, default,
};
use bevy::render::camera::CameraRenderGraph;
use bevy::render::renderer::RenderAdapterInfo;

/// Source SDK game/client/view.h, VIEW_NEARZ for the world view.
pub(crate) const WORLD_NEAR: f32 = 7.;

pub(super) fn spawn(
    commands: &mut Commands,
    adapter: Option<&RenderAdapterInfo>,
    options: &Options,
    position: Vec3,
    yaw: f32,
) {
    // Every game camera below renders into the game frame (see `video::present_frame`).
    let max_samples = video::adapter_max_msaa_samples(adapter);
    let msaa = video::msaa_for_hardware(options.config.video.advanced.antialiasing, max_samples);
    commands.spawn((
        Camera2d,
        CameraRenderGraph::new(crate::canvas_renderer::hud_pass::Hud2d),
        video::HudCamera,
        Camera {
            order: 2,
            clear_color: ClearColorConfig::None,
            msaa_writeback: MsaaWriteback::Off,
            ..default()
        },
        crate::tonemap::PASSTHROUGH,
        Msaa::Off,
        bevy::camera::visibility::RenderLayers::layer(2),
    ));
    commands.spawn((
        Camera3d::default(),
        ClusterConfig::Single,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            // SkyCamera, FlyCamera, and ViewmodelCamera share the same StoreOp::Store MSAA attachment.
            msaa_writeback: MsaaWriteback::Off,
            ..default()
        },
        bevy::camera::visibility::RenderLayers::layer(1),
        camera::ViewmodelCamera,
        tonemap::PASSTHROUGH,
        bevy::camera::Exposure::default(),
        tonemap::ToneMapped,
        // The viewmodel camera draws last in the 3D view, so bloom covers the whole scene.
        bloom::SourceBloom {
            amount: 1.,
            presample: None,
        },
        msaa,
        Projection::Perspective(PerspectiveProjection {
            fov: 2.
                * ((hl2_simulation::viewmodel_effects::VIEWMODEL_FOV.to_radians() / 2.).tan()
                    / (4. / 3.))
                    .atan(),
            near: 0.1,
            far: 1000.,
            ..default()
        }),
        Transform::IDENTITY.looking_to(Vec3::X, Vec3::Y),
    ));
    commands.spawn((
        Camera3d::default(),
        ClusterConfig::Single,
        Camera {
            msaa_writeback: MsaaWriteback::Off,
            ..default()
        },
        crate::tonemap::PASSTHROUGH,
        msaa,
        Projection::Perspective(PerspectiveProjection {
            fov: 2. * ((75f32.to_radians() / 2.).tan() / (4. / 3.)).atan(),
            near: WORLD_NEAR,
            far: 32000.,
            ..default()
        }),
        Transform::from_translation(source_to_bevy(position)).looking_to(
            source_to_bevy(source_direction(yaw, options.pitch)),
            Vec3::Y,
        ),
        FlyCamera,
        crate::fog::disabled_fog(),
        bevy::camera::Exposure::default(),
        tonemap::ToneMapped,
        bevy::camera::visibility::RenderLayers::from_layers(&[
            0,
            5,
            crate::rendering::water::WATER_LAYER,
            crate::loose_models::LAYER,
        ]),
    ));
}

#[cfg(test)]
mod tests {
    use super::{FlyCamera, Options, spawn};
    use bevy::camera::CameraProjection;
    use bevy::prelude::{Projection, Vec3, Vec4, With, World};

    #[test]
    fn world_clips_at_seven_units_of_forward_depth() {
        let (options, _) = Options::parse_from(Vec::new(), Default::default()).unwrap();
        let mut world = World::new();
        spawn(&mut world.commands(), None, &options, Vec3::ZERO, 0.);
        world.flush();
        let mut camera = world.query_filtered::<&Projection, With<FlyCamera>>();
        let Projection::Perspective(lens) = camera.single(&world).unwrap() else {
            panic!("expected a perspective world view");
        };
        let projection = lens.get_clip_from_view();
        for x in [0., 2.] {
            // Off centre the nearer point is over seven units from the eye.
            let near = projection * Vec4::new(x, 0., -6.99, 1.);
            let far = projection * Vec4::new(x, 0., -7.01, 1.);
            assert!(near.z > near.w);
            assert!(far.z < far.w);
        }
    }
}
