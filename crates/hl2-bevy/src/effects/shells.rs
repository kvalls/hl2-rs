//! Host presentation and ballistic updates for ejected viewmodel shells.
//!
//! HL2 retail (`CTempEnts::EjectBrass`) converts the viewmodel attachment into world
//! coordinates via `FormatViewModelAttachment` and draws the casing directly in the
//! world pass (`RenderLayers::layer(0)`) from frame 0.
use super::{Effects, ModelPart, shots::next_random};
use crate::{gameplay::Gameplay, rendering, simulation::Simulation, source_to_bevy};
use bevy::{
    asset::{Assets, Handle},
    camera::visibility::RenderLayers,
    ecs::system::SystemParam,
    math::{Mat4, Vec3},
    prelude::{
        AlphaMode, Commands, Component, Entity, Query, Res, ResMut, Transform, With, Without,
    },
};
use hl2_simulation::{physics, shells, sounds::SoundRequest, viewmodel_effects as vm};

/// Schedule set for `present_shells` so extensions can order relative to shell updates.
#[derive(bevy::ecs::schedule::SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct PresentShellsSet;

/// Kinematic state of a live casing draw in Source coordinates (Z-up) and seconds.
#[derive(Component, Clone, Copy, Debug)]
pub struct ShellDraw {
    pub position: glam::Vec3,
    pub velocity: glam::Vec3,
    pub angles: glam::Vec3,
    pub angular_velocity: glam::Vec3,
    pub segment_age: f32,
    pub resting: bool,
    pub alpha: f32,
    pub diameter: f32,
    pub length: f32,
}

impl ShellDraw {
    fn from_state(state: &shells::ShellState) -> Self {
        let (diameter, length) = state.kind.dimensions();
        Self {
            position: state.position,
            velocity: state.velocity,
            angles: state.angles,
            angular_velocity: state.angular_velocity,
            segment_age: state.segment_age,
            resting: state.resting,
            alpha: state.alpha(),
            diameter,
            length,
        }
    }

    /// Evaluates the ballistic pose at `offset_secs` relative to this shell's current state.
    pub fn transform_at(&self, offset_secs: f32) -> Transform {
        let pos = self.position
            + self.velocity * offset_secs
            + glam::Vec3::new(0.0, 0.0, -0.5 * shells::GRAVITY * offset_secs * offset_secs);
        let rot = physics::angles(self.angles + self.angular_velocity * offset_secs);
        rendering::entity_transform(pos, rot)
    }
}

pub(crate) struct ActiveShell {
    state: shells::ShellState,
    parts: Vec<(Entity, Handle<rendering::SourceMaterial>, AlphaMode)>,
    last_light: Option<(glam::Vec3, modkit_core::lighting::StyleMark, u8)>,
}

type VmCamQuery<'w, 's> =
    Query<'w, 's, &'static Transform, (With<crate::camera::ViewmodelCamera>, Without<ShellDraw>)>;

type ShellDrawsQuery<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut ShellDraw),
    (
        With<ShellDraw>,
        Without<crate::camera::ViewmodelCamera>,
        Without<crate::FlyCamera>,
    ),
>;

#[derive(SystemParam)]
pub(crate) struct ShellViewParams<'w> {
    blend: crate::tick_blend::Blend<'w>,
    frame: Option<Res<'w, crate::video::GameFrame>>,
    console: Option<Res<'w, crate::ui_host::Console>>,
}

struct SpawnView {
    eye: glam::Vec3,
    yaw: f32,
    pitch: f32,
    forward: glam::Vec3,
    right: glam::Vec3,
    up: glam::Vec3,
    factor: f32,
    raw_vm_fov: f32,
    vm_cam: Transform,
}

impl SpawnView {
    fn from_state(
        sim: &Simulation,
        game: &Gameplay,
        drawn: f64,
        aspect: f32,
        vm_cam: &VmCamQuery,
    ) -> Self {
        let fov = game.inventory.view_fov(drawn);
        let framing = sim.viewmodel_framing(&game.inventory.active, aspect);
        let raw_vm_fov = vm::viewmodel_fov(sim.viewmodel_fov, game.inventory.fov.default_fov, fov);
        let vm_fov =
            crate::camera::viewmodel_projection(raw_vm_fov, framing.fov_offset, 1000., aspect).0;
        let world_fov = sim.world_camera_fov(sim.view_fov(fov), aspect);
        let factor = (world_fov * 0.5).tan() / (vm_fov * 0.5).tan().max(1e-4);
        let (yaw, pitch) = sim.view_angles();
        let forward = glam::Vec3::from_array(crate::source_direction(yaw, pitch).to_array());
        let right = forward.cross(glam::Vec3::Z).normalize_or(glam::Vec3::Y);
        let up = right.cross(forward);
        Self {
            eye: glam::Vec3::from_array(sim.eye().to_array()),
            yaw,
            pitch,
            forward,
            right,
            up,
            factor,
            raw_vm_fov,
            vm_cam: vm_cam.single().copied().unwrap_or_default(),
        }
    }
}

fn despawn_shell(
    commands: &mut Commands,
    materials: &mut Assets<rendering::SourceMaterial>,
    shell: ActiveShell,
) {
    for (entity, material, _) in shell.parts {
        if let Ok(mut cmd) = commands.get_entity(entity) {
            cmd.try_despawn();
        }
        materials.remove(&material);
    }
}

fn spawn_one_shell(
    commands: &mut Commands,
    effects: &mut Effects,
    materials: &mut Assets<rendering::SourceMaterial>,
    kind: shells::ShellKind,
    (position, eject_dir, gun_angles): (glam::Vec3, glam::Vec3, glam::Vec3),
) {
    while effects.shells.len() >= shells::MAX_ACTIVE_SHELLS {
        let old = effects.shells.remove(0);
        despawn_shell(commands, materials, old);
    }
    let state = {
        let rng = &mut effects.rng;
        let mut rand = || next_random(rng);
        shells::ShellState::spawn(kind, position, eject_dir, gun_angles, &mut rand)
    };
    let key = hl2_simulation::gibs::render_key(kind.model(), 0);
    let template: Vec<ModelPart> = effects
        .grenade_meshes
        .get(&key)
        .cloned()
        .unwrap_or_default();
    let transform = rendering::entity_transform(state.position, state.rotation());
    let parts = super::gibs::spawn_fading_parts(
        commands,
        &template,
        materials,
        transform,
        (RenderLayers::layer(0), ShellDraw::from_state(&state)),
    );
    effects.shells.push(ActiveShell {
        state,
        parts,
        last_light: None,
    });
    effects.shells_ejected += 1;
}

fn spawn_shells(
    commands: &mut Commands,
    effects: &mut Effects,
    game: &Gameplay,
    drawn: f64,
    frame: &SpawnView,
    materials: &mut Assets<rendering::SourceMaterial>,
    kinds: &[shells::ShellKind],
) {
    let Some(weapon) = game.weapons.get(&game.inventory.active) else {
        return;
    };
    let Some(rig) = game
        .world
        .rigs
        .get(&format!("{}#0", weapon.viewmodel.to_lowercase()))
    else {
        return;
    };
    let Some(att) = rig.attachments.get(shells::PORT_ATTACHMENT - 1) else {
        return;
    };
    let matrices = game.inventory.viewmodel_matrices(rig, drawn);
    let Some(att_m) = rig.attachment_matrix(&matrices, att) else {
        return;
    };
    let p_vm = att_m.transform_point3(glam::Vec3::ZERO);
    let b_vm = source_to_bevy(Vec3::from_array(p_vm.to_array()));
    let b_cam = frame.vm_cam.rotation.inverse() * (b_vm - frame.vm_cam.translation);
    let world_pos = frame.eye
        + frame.forward * (-b_cam.z)
        + frame.right * (b_cam.x * frame.factor)
        + frame.up * (b_cam.y * frame.factor);
    let gun_angles = glam::Vec3::new(-frame.pitch.to_degrees(), frame.yaw.to_degrees(), 0.0);
    let dir_vm = att_m
        .transform_vector3(glam::Vec3::X)
        .normalize_or(-glam::Vec3::Y);
    let dir_world = physics::angles(gun_angles) * dir_vm;

    for &kind in kinds {
        spawn_one_shell(
            commands,
            effects,
            materials,
            kind,
            (world_pos, dir_world, gun_angles),
        );
    }
}

fn spawn_npc_shells(
    commands: &mut Commands,
    effects: &mut Effects,
    viewer_eye: glam::Vec3,
    materials: &mut Assets<rendering::SourceMaterial>,
    npc_shells: &[(shells::ShellKind, glam::Mat4)],
) {
    for &(kind, frame) in npc_shells {
        let origin = frame.w_axis.truncate();
        if !shells::within_npc_eject_distance(viewer_eye, origin) {
            continue;
        }
        let eject_dir = frame.x_axis.truncate().normalize_or(glam::Vec3::X);
        let gun_angles = shells::angles_from_frame(frame);
        spawn_one_shell(
            commands,
            effects,
            materials,
            kind,
            (origin, eject_dir, gun_angles),
        );
    }
}

fn sync_shell_materials(
    active: &mut ActiveShell,
    lighting: Option<&modkit_core::lighting::LightingData>,
    materials: &mut Assets<rendering::SourceMaterial>,
) {
    let alpha_byte = (active.state.alpha() * 255.0).round().clamp(0.0, 255.0) as u8;
    let refresh = active.last_light.is_none_or(|(last, lamps, last_alpha)| {
        last.distance_squared(active.state.position) >= 1.0
            || last_alpha != alpha_byte
            || lighting.is_some_and(|data| data.styles.changed_since(lamps))
    });
    if !refresh {
        return;
    }
    let light_state = lighting.map(|data| data.state_at(active.state.position));
    for (_, mat, authored) in &active.parts {
        if let Some(mut m) = materials.get_mut(mat) {
            if let Some(state) = light_state.as_ref() {
                m.lighting = rendering::ModelLighting::from_state(state, false);
            }
            m.lighting.basis = Mat4::IDENTITY;
            m.tint.w = f32::from(alpha_byte) / 255.0;
            m.alpha = if alpha_byte < 255 {
                AlphaMode::Blend
            } else {
                *authored
            };
        }
    }
    let lamps = light_state.map(|l| l.mark).unwrap_or_default();
    active.last_light = Some((active.state.position, lamps, alpha_byte));
}

fn step_and_draw_shells(
    commands: &mut Commands,
    effects: &mut Effects,
    game: &mut Gameplay,
    (sim, dt): (&Simulation, f32),
    materials: &mut Assets<rendering::SourceMaterial>,
    draws: &mut ShellDrawsQuery,
) {
    let mut kept = Vec::with_capacity(effects.shells.len());
    let mut rng_seed = effects.rng;
    let existing = std::mem::take(&mut effects.shells);
    let lighting = game.world.lighting.as_deref();
    let mut draw_count = 0usize;

    for mut active in existing {
        if dt > 0.0
            && let Some(hit) = shells::step(&mut active.state, dt, |a, b| {
                sim.physics
                    .projectile_ray(a, b, &[])
                    .map(|h| (h.position, h.normal))
            })
        {
            let mut rand = || next_random(&mut rng_seed);
            if shells::should_sound(hit.impact_speed_z, &mut rand)
                && game.sound_requests.len() < 1024
            {
                game.sound_requests.push(SoundRequest {
                    origin: Some(hit.position),
                    volume: Some(shells::bounce_volume(hit.impact_speed_z)),
                    ..active.state.kind.bounce_sound().into()
                });
            }
        }
        if active.state.expired() {
            despawn_shell(commands, materials, active);
            continue;
        }
        let transform = rendering::entity_transform(active.state.position, active.state.rotation());
        let shell_draw = ShellDraw::from_state(&active.state);
        for (entity, _, _) in &active.parts {
            if let Ok((mut current, mut draw)) = draws.get_mut(*entity) {
                *current = transform;
                *draw = shell_draw;
            }
        }
        sync_shell_materials(&mut active, lighting, materials);
        draw_count += active.parts.len();
        kept.push(active);
    }

    effects.rng = rng_seed;
    effects.shells = kept;
    effects.shell_draws = draw_count;
}

pub fn present_shells(
    mut commands: Commands,
    mut effects: ResMut<Effects>,
    mut game: ResMut<Gameplay>,
    sim: Res<Simulation>,
    view: ShellViewParams,
    mut materials: ResMut<Assets<rendering::SourceMaterial>>,
    (mut draws, vm_cam): (ShellDrawsQuery, VmCamQuery),
) {
    let drawn = crate::tick_blend::drawn_time(&game, view.blend.as_deref());
    if drawn < effects.shell_time {
        effects.shell_time = drawn;
    }
    let dt = (drawn - effects.shell_time).clamp(0.0, 0.05) as f32;
    effects.shell_time = drawn;

    let kinds = effects
        .shell_tracker
        .events(&game.world, &game.inventory, &game.weapons, drawn);
    let mut npc_shells = Vec::new();
    for &(serial, _, ref effect) in &game.shot_effects {
        if serial <= effects.shell_shot_serial {
            continue;
        }
        effects.shell_shot_serial = serial;
        if let crate::gameplay::ShotEffect::NpcShell(kind, frame) = effect {
            npc_shells.push((*kind, *frame));
        }
    }
    let enabled = view.console.as_deref().is_none_or(|c| c.source.eject_brass);
    if enabled && !kinds.is_empty() {
        let aspect = crate::video::frame_aspect(view.frame.as_deref());
        let spawn = SpawnView::from_state(&sim, &game, drawn, aspect, &vm_cam);
        if spawn.raw_vm_fov > 0.0 {
            spawn_shells(
                &mut commands,
                &mut effects,
                &game,
                drawn,
                &spawn,
                &mut materials,
                &kinds,
            );
        }
    }
    if enabled && !npc_shells.is_empty() {
        let viewer_eye = glam::Vec3::from_array(sim.eye().to_array());
        spawn_npc_shells(
            &mut commands,
            &mut effects,
            viewer_eye,
            &mut materials,
            &npc_shells,
        );
    }
    step_and_draw_shells(
        &mut commands,
        &mut effects,
        &mut game,
        (&sim, dt),
        &mut materials,
        &mut draws,
    );
}
