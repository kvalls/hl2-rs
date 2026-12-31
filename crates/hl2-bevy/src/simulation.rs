//! Host simulation loop, player physics integration, command scripting, and console cheat execution.
use crate::source_direction;
use bevy::{app::RunFixedMainLoopSystems, prelude::*};
pub(crate) mod commentary;
pub(crate) mod movie;
mod ride;
pub(crate) mod route;
mod running;
pub(crate) mod script;
mod scripts;
pub(crate) mod shots;
#[cfg(test)]
mod swimming;
mod vehicle;
mod view;
use hl2_simulation::physics::Physics;
use modkit_core::{
    World,
    movement::{Input, Player, TICK},
};
use serde::Serialize;

pub use script::{Command, read_script};
#[derive(Serialize)]
struct Sample {
    label: String,
    host_tick: u64,
    paused: bool,
    fly: bool,
    player: Player,
    gameplay: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cpu_stages: Option<serde_json::Value>,
    ray_entity: Option<usize>,
    /// Colliders overlapping the player hull (entity, dynamic).
    hull_contacts: Vec<(Option<usize>, bool, f32, glam::Vec3)>,
    /// The player VPhysics shadow's center.
    shadow: Option<glam::Vec3>,
    /// Wall-clock milliseconds of the last physics step.
    physics_ms: f64,
    /// Wall-clock milliseconds of the last whole fixed host step (gameplay, NPCs,
    /// projectiles, physics and player).
    step_ms: f64,
    /// Awake dynamic bodies after the step (props that never sleep at idle).
    awake_bodies: usize,
    console: Option<serde_json::Value>,
    /// Size of the game frame image rendered at the time (`frame_size`).
    frame: Option<[u32; 2]>,
    /// Vertical field of view of the world and viewmodel cameras at the time (`camera_fov`).
    camera: Option<[f32; 2]>,
}
#[derive(Resource)]
pub struct Simulation {
    pub extensions: Vec<Box<dyn crate::extensions::RuntimeExtension>>,
    pub input_claims: crate::extensions::InputClaims,
    /// Opaque script, UI or effect events no selected extension handled.
    pub extension_rejected: Vec<String>,
    pub pointer_capture_was_active: bool,
    /// Wall-clock milliseconds of the last whole fixed step (test reports).
    last_step_ms: f64,
    pub player: Player,
    pub physics: Physics,
    eye: glam::Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// Scripted horizontal 4:3 field of view in degrees (default 75).
    pub fov: f32,
    pub(crate) input: Input,
    pub fly: bool,
    pub paused: bool,
    /// The loaded map is a main-menu background level (from the console, every frame): like
    /// retail, its world keeps running behind the menu while player input is ignored.
    pub background_level: bool,
    /// Visuals are installed; defer background script/audio clocks together until audio is ready.
    pub background_audio_pending: bool,
    /// The map's first logic_auto think is still ahead (its spawn hold): see `running.rs`.
    spawn_hold: bool,
    /// The active point_viewcontrol's view (from the latest world tick); the player keeps
    /// its own eye, which still selects the soundscape (SDK `EarPosition`).
    pub view_control: Option<hl2_simulation::view_control::View>,
    /// The following camera's angles between ticks (FollowTarget's eased turn).
    pub camera_turn: Option<hl2_simulation::view_control::Turn>,
    /// The env_zoom field of view (from the latest world tick), overriding `fov`.
    pub zoom_fov: Option<f32>,
    /// The seat of the vehicle the player is in.
    vehicle: Option<vehicle::Seat>,
    pub loading: bool,
    pub jump_suppressed: bool,
    pub transition: bool,
    pub commands: Vec<Command>,
    /// `--route`: plays the map like a person.
    pub route: Option<route::Walker>,
    next: usize,
    /// Pictures the script asked for; its clock waits for them.
    pub(crate) shots: shots::Shots,
    pub(crate) host_tick: u64,
    samples: Vec<Sample>,
    pub finished: bool,
    /// Keep simulating with idle input after the script ends (`--capture-live` bursts).
    pub run_after_script: bool,
    /// Runtime-only viewmodel tuning overlay and active direct-profile edit.
    /// Runtime background layout visual analysis overlay and FOV tuning.
    pub pending_video_config: Option<hl2_ui::config::VideoSettings>,
    /// The render budget of the settings applied last, for the game frame to take.
    pub pending_budget: Option<hl2_ui::extensions::RenderBudget>,
    /// Window settings last given to the window: startup values (after command-line overrides)
    /// or the last queued apply. `None` applies the next configuration unconditionally.
    pub applied_window: Option<WindowSettings>,
    /// Detail settings last applied: model and texture quality, and whether the frame is HDR.
    pub applied_detail: Option<hl2_ui::config::LoadDetail>,
    /// Size of the game frame image being rendered, kept by `video::record_frame_size` (reports
    /// show whether a resolution change was carried out).
    pub frame_size: Option<[u32; 2]>,
    /// Vertical field of view (degrees) of the world and viewmodel cameras, kept by
    /// `camera::present_player_view` (reports show what the cameras use).
    pub camera_fov: Option<[f32; 2]>,
    /// The video policy's projection parameter and viewmodel field of view for this config.
    pub projection_parameter: f32,
    pub video_policy: hl2_ui::extensions::VideoPolicy,
    pub viewmodel_fov: f32,
    /// The menu background keeps its standard (4:3) blur artwork and field of view on wide
    /// frames (a contributor's `standard_background` rule).
    pub standard_background: bool,
    /// PlayerDeathThink: every button must be released before one press respawns.
    death_buttons_released: bool,
    /// `impulse 100` presses and commands since the flashlight last read them.
    pub flashlight_toggles: u32,
    /// The Use key is held down by the console (`+use`).
    pub console_use: bool,
    /// `impulse 50` presses and commands since the AI last read them.
    pub commander_toggles: u32,
    /// Set to finish this run's trace file now; the profiling status finishes it once, as at its
    /// size limit (no effect without a trace; while the trace waits for gameplay, it finishes on
    /// its first recording frame).
    pub finish_trace: bool,
}
impl Simulation {
    pub fn new(
        world: &World,
        eye: glam::Vec3,
        yaw: f32,
        pitch: f32,
        fly: bool,
        commands: Vec<Command>,
    ) -> Self {
        Self {
            extensions: Vec::new(),
            extension_rejected: Vec::new(),
            input_claims: Default::default(),
            pointer_capture_was_active: false,
            last_step_ms: 0.,
            player: Player::new(eye),
            physics: Physics::new(world),
            eye,
            yaw,
            pitch,
            fov: 75.,
            input: Input::default(),
            fly,
            paused: false,
            background_level: false,
            background_audio_pending: false,
            spawn_hold: false,
            view_control: None,
            camera_turn: None,
            zoom_fov: None,
            vehicle: None,
            loading: false,
            jump_suppressed: false,
            transition: false,
            commands,
            route: None,
            next: 0,
            shots: Default::default(),
            host_tick: 0,
            samples: vec![],
            finished: false,
            run_after_script: false,
            pending_video_config: None,
            pending_budget: None,
            applied_window: None,
            applied_detail: None,
            frame_size: None,
            camera_fov: None,
            projection_parameter: 0.,
            video_policy: Default::default(),
            standard_background: false,
            viewmodel_fov: hl2_simulation::viewmodel_effects::VIEWMODEL_FOV,
            death_buttons_released: true,
            flashlight_toggles: 0,
            console_use: false,
            commander_toggles: 0,
            finish_trace: false,
        }
    }
    /// The player's eye.
    pub fn eye(&self) -> Vec3 {
        Vec3::from_array(self.eye.to_array())
    }
    /// Where the feet are; flying moves only the eye.
    pub fn feet(&self) -> Vec3 {
        match self.fly {
            true => self.eye - Vec3::Z * self.player.eye_height,
            false => self.player.feet,
        }
    }
    /// Moves the player so that the eye is at `eye`.
    pub fn set_eye(&mut self, eye: Vec3) {
        self.player.feet = eye - Vec3::Z * self.player.eye_height;
        self.eye = eye;
    }
    /// Where the view is: the active point_viewcontrol, else the player's eye.
    pub fn view_origin(&self) -> Vec3 {
        match self.view_control {
            Some(view) => Vec3::from_array(view.origin.to_array()),
            None => self.eye(),
        }
    }
    /// View yaw and pitch in radians (pitch positive looks up), like `yaw`/`pitch`.
    pub fn view_angles(&self) -> (f32, f32) {
        match self.view_control {
            Some(view) => (view.yaw.to_radians(), -view.pitch.to_radians()),
            None => (self.yaw, self.pitch),
        }
    }
    /// Horizontal 4:3 field of view of the view: env_zoom's, else `player_fov` (the player's
    /// own, including weapon zoom).
    pub fn view_fov(&self, player_fov: f32) -> f32 {
        self.zoom_fov.unwrap_or(player_fov)
    }
    /// The current viewmodel framing, including the selected direct profile while viewmodel tweak mode is on.
    pub fn viewmodel_framing(
        &self,
        weapon: &str,
        aspect: f32,
    ) -> hl2_ui::extensions::ViewmodelFraming {
        let profiles = self.video_policy.0.framing_profiles();
        self.extensions
            .iter()
            .find_map(|extension| extension.framing(profiles, weapon, aspect))
            .unwrap_or_else(|| profiles.blended(weapon, aspect, None))
    }
    /// Whether the view is the player's own (no point_viewcontrol camera).
    pub fn player_view(&self) -> bool {
        self.view_control.is_none()
    }
    pub fn flying(&self) -> bool {
        self.fly
    }
    pub fn loading_failed(&mut self) {
        self.loading = false;
        self.transition = true;
    }
    pub(crate) fn apply_startup_settings(
        &mut self,
        options: &crate::Options,
        target: &crate::startup::StartupTarget,
    ) {
        self.video_policy = options.config.video.policy.clone();
        self.fov = options.config.video.effective_fov();
        self.projection_parameter = options.config.video.projection_parameter();
        self.standard_background = !options.config.video.background_uses_widescreen(true);
        self.viewmodel_fov = options.config.video.effective_viewmodel_fov();
        self.applied_detail = Some(options.config.video.load_detail());
        self.applied_window = Some(
            WindowSettings::new(options.width, options.height, options.display_mode)
                .with_follows_window(options.follows_window),
        );
        self.run_after_script = options.capture_live;
        self.loading = true;
        self.background_level = target.background;
        let wide = options.config.video.background_uses_widescreen(
            options.width as f32 / options.height.max(1) as f32 > 4. / 3. + 1e-3,
        );
        for extension in &mut self.extensions {
            extension.startup(&options.config);
            extension.level_target(&target.map, target.background, wide);
        }
    }

    pub fn change_map(&mut self, world: &World, eye: glam::Vec3, direct: bool) {
        self.change_map_with_physics(world, None, eye, direct);
    }

    pub fn change_map_with_physics(
        &mut self,
        world: &World,
        physics: Option<Physics>,
        eye: glam::Vec3,
        direct: bool,
    ) {
        self.physics = physics.unwrap_or_else(|| Physics::new(world));
        self.eye = eye;
        self.player = Player::new(eye);
        self.view_control = None;
        self.vehicle = None;
        self.zoom_fov = None;
        self.with_extensions(|extension, simulation| extension.map_changed(simulation));
        if direct {
            self.fly = false;
            self.yaw = world.spawn().1;
            self.pitch = 0.;
            self.paused = false;
        }
        self.loading = false;
        self.transition = true;
        self.input = Input::default();
        self.jump_suppressed = true;
    }
    pub fn report(&self) -> serde_json::Value {
        let mut report = serde_json::json!({"player": self.player, "eye": self.eye.to_array(), "fly": self.fly,
            "paused": self.paused(), "background_level": self.background_level, "world_running": self.world_running(),
            "dead": self.player.dead, "loading":self.loading,"host_tick": self.host_tick, "script_finished": self.finished,
            "extension_rejected": self.extension_rejected, "samples": self.samples, "colliders": self.physics.colliders.len(),
            "native_convex_shapes": self.physics.native_shape_count, "native_shape_fallbacks": self.physics.native_shape_fallbacks,
            "skipped_colliders": self.physics.skipped, "dynamic_props": self.physics.dynamic.len()});
        for extension in &self.extensions {
            if let Some(serde_json::Value::Object(fields)) = extension.report() {
                report
                    .as_object_mut()
                    .expect("simulation report")
                    .extend(fields);
            }
        }
        report
    }
    fn request_gameplay_map(
        &mut self,
        ui: &mut crate::ui_host::Console,
        map: String,
        game: Option<String>,
    ) {
        ui.map_request = Some(map);
        ui.map_request_game = game;
        ui.background_request = false;
        self.loading = true;
    }
    pub fn set_fly(&mut self, fly: bool) {
        if self.fly != fly {
            self.fly = fly;
            self.player = Player::new(self.eye);
            self.physics.remove_player_shadow();
        }
    }

    fn apply_pose_effect(
        &mut self,
        ui: &mut crate::ui_host::Console,
        effect: hl2_ui::console::Effect,
    ) {
        use hl2_ui::console::Effect;
        match effect {
            Effect::Getpos => ui.source.log(hl2_ui::console::getpos_text(
                self.eye.to_array(),
                -self.pitch.to_degrees(),
                self.yaw.to_degrees(),
            )),
            Effect::Setpos { x, y, z } => {
                self.player.feet = glam::Vec3::new(x, y, z.unwrap_or(self.feet().z));
                self.eye = self.player.eye();
                self.physics.remove_player_shadow();
            }
            Effect::Setang(a) => {
                self.pitch = -a.x.to_radians().clamp(-1.53, 1.53);
                self.yaw = a.y.to_radians();
            }
            _ => {}
        }
    }

    fn apply_npc_command(
        &mut self,
        ui: &mut crate::ui_host::Console,
        game: &mut crate::gameplay::Gameplay,
        line: &str,
    ) {
        match game.spawn_console.parse(line) {
            Ok(Some(hl2_simulation::ai::spawn::Command::Spawn(request))) => {
                let message = self.spawn_npc(game, request);
                ui.source.log(message);
            }
            Ok(Some(hl2_simulation::ai::spawn::Command::SetEquipment(value))) => {
                ui.source.log(format!("npc_create_equipment {value}"));
            }
            Ok(Some(hl2_simulation::ai::spawn::Command::SpawnProp(model))) => {
                let model = crate::runtime_props::model_path(&model);
                ui.source.log(format!("prop_physics_create {model}"));
                game.prop_requests.push((model, self.eye, self.forward()));
            }
            Ok(Some(hl2_simulation::ai::spawn::Command::SpawnPickup(class, mut properties))) => {
                properties.insert(0, ("classname".into(), class));
                if let Err(error) = game.queue_model(
                    modkit_core::Entity { properties },
                    crate::runtime_props::ModelPlacement::Aim(self.eye, self.forward()),
                ) {
                    ui.source.log(error);
                }
            }
            Ok(Some(hl2_simulation::ai::spawn::Command::SpawnPoint { classname, keys })) => {
                ui.source
                    .log(game.spawn_point_entity((&classname, keys), &mut self.physics));
            }
            Ok(None) => {}
            Err(e) => ui.source.log(e),
        }
    }

    fn apply_config_effect(
        &mut self,
        ui: &mut crate::ui_host::Console,
        game: &mut crate::gameplay::Gameplay,
        cfg: &hl2_ui::config::Config,
    ) {
        self.video_policy = cfg.video.policy.clone();
        self.fov = cfg.video.effective_fov();
        self.projection_parameter = cfg.video.projection_parameter();
        self.standard_background = !cfg.video.background_uses_widescreen(true);
        self.viewmodel_fov = cfg.video.effective_viewmodel_fov();
        let target = WindowSettings::of(&cfg.video);
        if self.applied_window != Some(target) {
            self.applied_window = Some(target);
            self.pending_video_config = Some(cfg.video.clone());
        }
        self.pending_budget = Some(cfg.video.render_budget());
        let detail = cfg.video.load_detail();
        let detail_changed = self.applied_detail.is_some_and(|prev| prev != detail);
        self.applied_detail = Some(detail);
        ui.source.config = cfg.clone();
        self.with_extensions(|extension, simulation| {
            extension.config_changed(
                &mut crate::extensions::Context {
                    simulation,
                    gameplay: Some(game),
                    console: Some(ui),
                },
                cfg,
            )
        });
        if detail_changed && !self.loading {
            let map = game.world.name.clone();
            if !map.is_empty() {
                ui.map_request = Some(map);
                ui.background_request = ui.source.background_level();
                self.loading = true;
            }
        }
    }

    /// The view direction (Source axes).
    pub fn forward(&self) -> glam::Vec3 {
        glam::Vec3::new(
            self.pitch.cos() * self.yaw.cos(),
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
        )
    }
    /// npc_create from the player's eye along the aim (a new runtime entity).
    pub fn spawn_npc(
        &mut self,
        game: &mut crate::gameplay::Gameplay,
        request: hl2_simulation::ai::spawn::SpawnRequest,
    ) -> String {
        let forward = glam::Vec3::new(
            self.pitch.cos() * self.yaw.cos(),
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
        );
        game.request_spawn(request, &mut self.physics, self.eye, forward)
    }

    #[cfg(test)]
    pub(crate) fn step(
        &mut self,
        game: Option<&mut crate::gameplay::Gameplay>,
        ui: Option<&mut crate::ui_host::Console>,
    ) {
        self.step_with(game, ui, crate::isolation::Isolation::default(), None);
    }
    pub(crate) fn step_with(
        &mut self,
        mut game: Option<&mut crate::gameplay::Gameplay>,
        mut ui: Option<&mut crate::ui_host::Console>,
        isolation: crate::isolation::Isolation,
        performance: Option<&crate::performance::Performance>,
    ) {
        if (self.finished && !self.run_after_script) || self.loading || self.shots.busy() {
            return;
        }
        if self.scripted() {
            self.transition = false;
        }
        if let Some(ui) = ui.as_deref() {
            self.background_level = ui.source.background_level();
        }
        self.host_tick += 1;
        let mut label = None;
        let mut profile_window = None;
        if let Some(c) = self
            .commands
            .get(self.next)
            .filter(|c| c.tick == self.host_tick)
            .cloned()
        {
            profile_window = c.profile_window;
            label = self.apply_script_command(c, game.as_deref_mut(), ui.as_deref_mut());
            self.next += 1;
        } else if self.route.is_some() {
            label = self.scripted_input(game.as_deref_mut(), ui.as_deref_mut());
        }
        if (self.paused() || self.transition)
            && let Some(game) = game.as_deref_mut()
        {
            game.consume_attacks();
        }
        self.spawn_hold = (game.as_deref()).is_some_and(|g| g.scene.logic_autos_pending());
        if self.world_running() && !self.transition {
            if let Some(game) = game.as_deref_mut() {
                commentary::before_gameplay_tick(self, game, ui.as_deref_mut());
            }
            if let Some(game) = game.as_deref_mut() {
                let direction =
                    glam::Vec3::from_array(source_direction(self.yaw, self.pitch).to_array());
                // GetDefaultFOV for SetFOV ramps (the `fov` command / fixture FOV).
                game.inventory.fov.default_fov = self.fov;
                game.commander_presses += std::mem::take(&mut self.commander_toggles);
                game.tick_with(
                    &mut self.physics,
                    &self.player,
                    (self.eye, direction, self.fly),
                    isolation,
                    performance,
                );
            }
            self.step_player(game.as_deref_mut());
            if let Some(game) = game.as_deref_mut() {
                commentary::after_gameplay_step(self, game);
            }
        }
        if self.player.dead && !self.paused() && !self.transition {
            let any_button = self.input.forward != 0.
                || self.input.side != 0.
                || self.input.jump
                || self.input.crouch
                || game.as_deref().is_some_and(|g| g.primary || g.secondary);
            if !self.death_buttons_released {
                self.death_buttons_released = !any_button;
            } else if any_button
                && let (Some(game), Some(ui)) = (game.as_deref(), ui.as_deref_mut())
            {
                // Singleplayer respawn() issues "reload": the last save, else the map again.
                // Saves are not implemented, so the current map restarts fresh.
                ui.map_request = Some(game.world.name.clone());
                self.loading = true;
            }
        }
        if game.as_ref().is_some_and(|g| g.scene.transition.is_some()) {
            self.loading = true;
        }
        if let Some(label) = label {
            let cpu_stages = match (profile_window, performance) {
                (Some(script::ProfileWindow::End), Some(performance)) => Some(performance.report()),
                _ => None,
            };
            self.record_sample(label, game.as_deref(), ui.as_deref(), cpu_stages);
            if let (Some(script::ProfileWindow::Start), Some(performance)) =
                (profile_window, performance)
            {
                performance.restart_stages();
            }
        }
        self.finished = self.script_done() && !self.shots.busy();
    }

    fn step_player(&mut self, mut game: Option<&mut crate::gameplay::Gameplay>) {
        if (game.as_deref_mut()).is_some_and(|game| self.ride_vehicle(game)) {
            return;
        }
        if self.fly {
            if let Some(game) = game {
                game.scene.trains.player_ladders.cancel();
                game.body_rests(&self.player);
                // Flight skips player_outcome. Discard this tick's hits and pushes
                // against the stationary body, preserving health inputs and heals.
                game.player_impulse = glam::Vec3::ZERO;
                game.scene
                    .player_damage
                    .retain(|info| info.to_health || info.amount < 0.);
            }
            let forward = glam::Vec3::from_array(source_direction(self.yaw, self.pitch).to_array());
            let right = glam::Vec3::new(self.yaw.sin(), -self.yaw.cos(), 0.);
            let vertical = (f32::from(self.input.jump) - f32::from(self.input.crouch)
                + self.input.up)
                .clamp(-1., 1.);
            let direction =
                (forward * self.input.forward + right * self.input.side + glam::Vec3::Z * vertical)
                    .normalize_or_zero();
            self.eye += direction * if self.input.sprint { 900. } else { 300. } * TICK;
            self.physics.remove_player_shadow();
            return;
        }
        let before = hl2_simulation::footsteps::State {
            water: self.player.water,
            velocity: self.player.velocity,
            grounded: self.player.grounded,
            crouched: self.player.crouched,
            on_ladder: game
                .as_ref()
                .is_some_and(|g| g.scene.trains.player_ladders.climbing()),
            noclip: false,
        };
        self.physics.player_shadow_feedback(&mut self.player);
        let feet = self.player.feet;
        // NPC hits push the player (ApplyAbsVelocityImpulse) before the move.
        if let Some(game) = game.as_deref_mut() {
            self.player.velocity += std::mem::take(&mut game.player_impulse);
        }
        // SetMaxSpeed from the weapons stage (gravity gun load) for this step.
        self.input.max_speed = game
            .as_deref()
            .and_then(|game| game.inventory.player_max_speed());
        self.input.surface = game
            .as_deref()
            .filter(|_| self.player.grounded)
            .map(|game| game.ground_surface(&self.physics, feet))
            .unwrap_or_default();
        // A scripted camera (point_viewcontrol) freezes the player in place.
        let input = if self.frozen() {
            Input {
                yaw: self.yaw,
                ..Input::default()
            }
        } else {
            // Out of the way of the NPCs that scripts walk through them.
            game.as_deref().map_or(self.input, |game| {
                (game.scene).give_way(self.input, &self.player, &self.physics)
            })
        };
        let carried = ride::step(self, input, game.as_deref_mut());
        self.eye = self.player.eye();
        // The player's VPhysics shadow pushes and weighs down movable props.
        let held = game.as_deref().and_then(|game| {
            game.inventory.physcannon.held.or(game
                .inventory
                .carry
                .as_ref()
                .map(|carry| carry.entity))
        });
        self.physics.update_player_shadow(
            &hl2_simulation::physics::ShadowMove::new(&self.player, carried, held),
            TICK,
        );
        self.physics.apply_player_floating_weight(
            self.player.feet,
            self.player.grounded && !self.player.dead,
            TICK,
        );
        if let Some(game) = game {
            commentary::finish_ground_step(self, game, before, feet);
        }
    }

    fn record_sample(
        &mut self,
        label: String,
        game: Option<&crate::gameplay::Gameplay>,
        ui: Option<&crate::ui_host::Console>,
        cpu_stages: Option<serde_json::Value>,
    ) {
        self.samples.push(Sample {
            label,
            host_tick: self.host_tick,
            paused: self.paused,
            fly: self.fly,
            player: self.player.clone(),
            gameplay: game.map(|g| commentary::sample_report(g, &self.physics)),
            cpu_stages,
            console: ui.map(|u| u.report()),
            hull_contacts: self.physics.hull_contacts(
                self.player.feet,
                if self.player.crouched { 36. } else { 72. },
            ),
            shadow: self.physics.player_shadow_center(),
            physics_ms: self.physics.last_step_ms,
            step_ms: self.last_step_ms,
            awake_bodies: self.physics.awake_bodies(),
            frame: self.frame_size,
            camera: self.camera_fov,
            ray_entity: self
                .physics
                .ray(
                    self.eye,
                    glam::Vec3::from_array(source_direction(self.yaw, self.pitch).to_array()),
                    128.,
                )
                .map(|(id, _)| id),
        });
    }
}
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct MovementControlsSet;

pub struct MovementPlugin;
impl Plugin for MovementPlugin {
    fn build(&self, app: &mut App) {
        let mut virtual_time = Time::<Virtual>::default();
        virtual_time.set_max_delta(std::time::Duration::from_millis(50));
        app.insert_resource(virtual_time);
        app.insert_resource(Time::<Fixed>::from_duration(
            std::time::Duration::from_millis(15),
        ))
        .add_systems(
            RunFixedMainLoop,
            crate::input::controls
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                .in_set(MovementControlsSet),
        )
        .add_systems(FixedUpdate, (crate::io_trace::flush, fixed_step).chain())
        .add_systems(Update, commentary::update_commentary_skins)
        .add_systems(
            RunFixedMainLoop,
            crate::camera::present_player_view.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
        );
    }
}

pub(crate) fn fixed_step(
    mut sim: ResMut<Simulation>,
    mut game: Option<ResMut<crate::gameplay::Gameplay>>,
    mut ui: Option<ResMut<crate::ui_host::Console>>,
    mut exit: MessageWriter<AppExit>,
    performance: Option<Res<crate::performance::Performance>>,
    isolation: Option<Res<crate::isolation::Isolation>>,
    runtime_spawns: (
        Option<Res<crate::runtime_npcs::RuntimeNpcs>>,
        Option<Res<crate::runtime_props::RuntimeProps>>,
    ),
) {
    // Scripted runs wait for in-flight runtime NPC/prop loads so delayed entity inputs
    // remain deterministic under --timescale instead of racing background workers.
    if sim.scripted()
        && (runtime_spawns.0.as_deref().is_some_and(|n| n.has_pending())
            || runtime_spawns.1.as_deref().is_some_and(|p| p.has_pending())
            || game.as_deref().is_some_and(|g| {
                !g.npc_requests.is_empty()
                    || !g.prop_requests.is_empty()
                    || !g.pickup_requests.is_empty()
            }))
    {
        return;
    }
    let _timing = crate::performance::scope(performance.as_deref(), "fixed_simulation");
    let started = std::time::Instant::now();
    sim.step_with(
        game.as_deref_mut(),
        ui.as_deref_mut(),
        isolation.as_deref().copied().unwrap_or_default(),
        performance.as_deref(),
    );
    sim.last_step_ms = started.elapsed().as_secs_f64() * 1000.;
    if ui.is_some_and(|u| u.quit_requested) {
        exit.write(AppExit::Success);
    }
}
/// The part of the video settings that the window carries: resolution and display mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowSettings {
    pub width: u32,
    pub height: u32,
    pub display_mode: hl2_ui::config::DisplayMode,
    /// The game frame follows the window's aspect ratio (Video > Aspect Ratio "Fit Display").
    pub follows_window: bool,
}

impl WindowSettings {
    pub fn new(width: u32, height: u32, display_mode: hl2_ui::config::DisplayMode) -> Self {
        Self {
            width,
            height,
            display_mode: display_mode.effective(),
            follows_window: false,
        }
    }

    /// These settings with a follows_window-aspect frame or not.
    pub fn with_follows_window(self, follows_window: bool) -> Self {
        Self {
            follows_window,
            ..self
        }
    }

    pub fn of(video: &hl2_ui::config::VideoSettings) -> Self {
        Self::new(video.width, video.height, video.display_mode)
            .with_follows_window(video.frame_follows_window())
    }
}

/// The console's AI switches and their messages: ai_disable (CC_AI_Disable's DevMsg
/// "AI Disabled." / "AI Enabled.") and notarget (CC_Notarget_f: FL_NOTARGET hides the player
/// from NPC senses).
fn ai_effect(
    game: &mut crate::gameplay::Gameplay,
    ui: &mut crate::ui_host::Console,
    effect: hl2_ui::console::Effect,
) {
    use hl2_ui::console::Effect;
    let message = match effect {
        Effect::AiDisable => {
            let on = set_ai_enabled(game, !game.ai.enabled);
            (if on { "AI Enabled." } else { "AI Disabled." }).to_owned()
        }
        Effect::Notarget => {
            game.ai.ignore_player = !game.ai.ignore_player;
            let on = game.ai.ignore_player;
            (if on { "notarget ON" } else { "notarget OFF" }).to_owned()
        }
        _ => return,
    };
    ui.source.log(message);
}

/// Turns the NPC AI think loop on or off (`ai_disable`, `--no-ai`, plugins); returns the new
/// state.
pub fn set_ai_enabled(game: &mut crate::gameplay::Gameplay, on: bool) -> bool {
    game.ai.enabled = on;
    crate::gameplay::AI_ENABLED.store(on, std::sync::atomic::Ordering::Relaxed);
    on
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        ecs::system::RunSystemOnce,
        input::mouse::AccumulatedMouseMotion,
        window::{CursorGrabMode, CursorOptions, PrimaryWindow},
    };

    fn step_input(app: &mut App) {
        app.world_mut()
            .run_system_once(crate::ui_system::update_ui)
            .unwrap();
        app.world_mut()
            .run_system_once(crate::input::controls)
            .unwrap();
    }

    fn pointer_test_app(cursor: CursorOptions) -> App {
        let mut app = App::new();
        app.insert_resource(Simulation::new(
            &World::default(),
            glam::Vec3::new(0., 0., 128.),
            0.,
            0.,
            false,
            vec![],
        ))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .insert_resource(AccumulatedMouseMotion {
            delta: Vec2::new(100., 100.),
        })
        .add_message::<AppExit>()
        .add_message::<bevy::window::WindowEvent>()
        .add_message::<bevy::input::mouse::MouseWheel>();
        app.world_mut().spawn((
            Window {
                focused: true,
                ..default()
            },
            cursor,
            PrimaryWindow,
        ));
        app
    }

    #[test]
    fn jump_pressed_during_gameplay_warmup_waits_for_release() {
        let mut app = pointer_test_app(CursorOptions {
            grab_mode: CursorGrabMode::Locked,
            visible: false,
            ..default()
        });
        let mut ui = crate::ui_host::Console::new(Default::default());
        ui.source.level_loaded_for_map("hl2", "previous", false);
        ui.source.start_level_change("hl2", "next");
        app.insert_resource(ui)
            .insert_resource(crate::gameplay::Gameplay::synthetic(World::default()));
        {
            let mut sim = app.world_mut().resource_mut::<Simulation>();
            sim.change_map(&World::default(), glam::Vec3::Z * 128., false);
            sim.loading = true;
        }
        step_input(&mut app);
        let space = |app: &mut App, down| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            if down {
                keys.press(KeyCode::Space);
            } else {
                keys.release(KeyCode::Space);
            }
        };
        space(&mut app, true);
        step_input(&mut app);
        assert!(!app.world().resource::<Simulation>().input.jump);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.world_mut().resource_mut::<Simulation>().loading = false;
        app.world_mut()
            .resource_mut::<crate::ui_host::Console>()
            .source
            .level_loaded_for_map("hl2", "next", false);
        step_input(&mut app);
        assert!(!app.world().resource::<Simulation>().input.jump);
        space(&mut app, false);
        step_input(&mut app);
        space(&mut app, true);
        step_input(&mut app);
        assert!(app.world().resource::<Simulation>().input.jump);
    }

    #[test]
    fn capturing_discards_pointer_motion_and_consumes_held_jump_until_release() {
        let mut app = pointer_test_app(CursorOptions::default());
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        step_input(&mut app);
        let sim = app.world().resource::<Simulation>();
        assert!(sim.transition && sim.jump_suppressed);
        assert_eq!((sim.yaw, sim.pitch), (0., 0.));
        assert!(!sim.input.jump);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        step_input(&mut app);
        assert!(!app.world().resource::<Simulation>().input.jump);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Space);
        step_input(&mut app);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        step_input(&mut app);
        assert!(app.world().resource::<Simulation>().input.jump);
    }
    #[test]
    fn ui_open_close_and_resume_consume_pointer_attack_and_held_jump() {
        use hl2_ui::console::Mode;
        let mut app = App::new();
        app.insert_resource(Simulation::new(
            &World::default(),
            glam::Vec3::Z * 128.,
            0.,
            0.,
            false,
            vec![],
        ))
        .insert_resource(crate::gameplay::Gameplay::synthetic(World::default()))
        .insert_resource(crate::ui_host::Console::new(Default::default()))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .insert_resource(AccumulatedMouseMotion {
            delta: Vec2::splat(100.),
        })
        .add_message::<AppExit>()
        .add_message::<bevy::window::WindowEvent>()
        .add_message::<bevy::input::mouse::MouseWheel>();
        app.world_mut().spawn((
            Window {
                focused: true,
                ..default()
            },
            CursorOptions::default(),
            PrimaryWindow,
        ));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Backquote);
        step_input(&mut app);
        assert_eq!(
            app.world()
                .resource::<crate::ui_host::Console>()
                .source
                .mode(),
            Mode::Console
        );
        assert!(app.world().resource::<Simulation>().paused);
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(KeyCode::Escape);
            keys.press(KeyCode::Space);
        }
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        step_input(&mut app);
        let sim = app.world().resource::<Simulation>();
        assert!(!sim.paused && sim.transition && sim.jump_suppressed && !sim.input.jump);
        assert!(!app.world().resource::<crate::gameplay::Gameplay>().primary);
        assert!(
            !app.world()
                .resource::<crate::ui_host::Console>()
                .source
                .console_open()
        );

        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear_just_pressed(KeyCode::Escape);
            keys.release(KeyCode::Escape);
        }
        step_input(&mut app);
        let sim = app.world().resource::<Simulation>();
        assert!(!sim.paused && !sim.input.jump);
        assert_ne!((sim.yaw, sim.pitch), (0., 0.));

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        step_input(&mut app);
        assert!(app.world().resource::<Simulation>().paused);
        assert_eq!(
            app.world()
                .resource::<crate::ui_host::Console>()
                .source
                .mode(),
            Mode::Console
        );

        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            keys.release(KeyCode::Escape);
            keys.press(KeyCode::Backquote);
        }
        step_input(&mut app);
        assert!(
            !app.world()
                .resource::<crate::ui_host::Console>()
                .source
                .console_open()
        );
        assert!(app.world().resource::<Simulation>().transition);
        assert!(!app.world().resource::<Simulation>().paused);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .clear();
        app.world_mut()
            .resource_mut::<crate::ui_host::Console>()
            .source
            .set_mode(Mode::Pause);
        step_input(&mut app);
        assert!(app.world().resource::<Simulation>().paused);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        step_input(&mut app);
        assert!(
            app.world().resource::<Simulation>().paused,
            "click outside Resume cannot close the menu"
        );
        // No entry is armed until the keyboard or pointer selects one; Down arms Resume.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowDown);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Enter);
        step_input(&mut app);
        assert!(app.world().resource::<Simulation>().transition);
        assert!(!app.world().resource::<Simulation>().paused);
    }
    #[test]
    fn console_setpos_preserves_velocity_and_getpos_uses_eye() {
        let mut sim = Simulation::new(
            &World::default(),
            glam::Vec3::Z * 128.,
            0.,
            0.,
            false,
            vec![],
        );
        let mut game = crate::gameplay::Gameplay::synthetic(World::default());
        let mut ui = crate::ui_host::Console::new(Default::default());
        sim.player.velocity = glam::Vec3::new(1., 2., 3.);
        sim.ui_action(
            &mut ui,
            &mut game,
            &crate::ui_host::Action::Command {
                command:
                    "sv_cheats 1; setpos 10 20 30; setang 15 90; getpos; ent_fire missing Open"
                        .into(),
            },
        );
        assert_eq!(sim.player.feet, glam::Vec3::new(10., 20., 30.));
        assert_eq!(sim.player.velocity, glam::Vec3::new(1., 2., 3.));
        assert_eq!(sim.eye, glam::Vec3::new(10., 20., 94.));
        let position = ui
            .source
            .shell
            .panel
            .output
            .iter()
            .find(|s| s.starts_with("setpos 10.000000 20.000000 94.000000; setang "))
            .expect("camera origin log");
        let angles: Vec<_> = position
            .split("setang ")
            .nth(1)
            .unwrap()
            .split_whitespace()
            .collect();
        assert!((angles[0].parse::<f32>().unwrap() - 15.).abs() < 1e-4);
        assert!((angles[1].parse::<f32>().unwrap() - 90.).abs() < 1e-4);
    }
    fn flight_fixture(world: World, fly: bool) -> (Simulation, crate::gameplay::Gameplay) {
        let sim = Simulation::new(&world, glam::Vec3::Z * 128., 0., 0., fly, vec![]);
        (sim, crate::gameplay::Gameplay::synthetic(world))
    }

    #[test]
    fn simultaneous_blasts_end_with_the_tick_even_during_flight() {
        use hl2_simulation::projectiles::{Ballistics, ProjectileKind, ProjectileSpawn};
        for flying in [false, true] {
            let (mut sim, mut game) = flight_fixture(World::default(), flying);
            let blast = Ballistics {
                damage: 20.,
                radius: 64.,
                mass: 1.,
                lifetime: 0.,
            };
            for _ in 0..2 {
                let launch = ProjectileSpawn::basic(
                    ProjectileKind::FragGrenade,
                    sim.player.feet + glam::Vec3::Z * 32.,
                    glam::Vec3::ZERO,
                    game.scene.time,
                    blast,
                );
                game.projectiles.spawn(launch, &mut game.scene);
            }

            sim.step(Some(&mut game), None);
            assert!(game.projectiles.active.is_empty());
            assert_eq!(game.projectiles.diagnostics.damage_events, 2);
            assert!(game.scene.player_damage.is_empty());
            let health = if flying { 100. } else { 60. };
            assert_eq!(game.inventory.health, health);
            sim.set_fly(false);
            sim.step(Some(&mut game), None);
            assert_eq!(
                game.inventory.health, health,
                "retired blasts hit on a later tick"
            );
            assert!(game.scene.player_damage.is_empty());
        }
    }

    #[test]
    fn flight_preserves_ordered_health_inputs_and_heals_but_not_hits() {
        use hl2_simulation::player_damage::{DMG_BLAST, DamageInfo};
        for (target, god, expected) in [(40, false, 47.), (70, false, 77.), (40, true, 67.)] {
            let (mut sim, mut game) = flight_fixture(World::default(), true);
            game.god_mode = god;
            game.inventory.health = 60.;
            game.inventory.armor = 30.;
            let feet = sim.player.feet;
            let blast = DamageInfo::new(25., DMG_BLAST, feet);
            let heal = DamageInfo::new(-7., 0, feet);
            game.scene.player_damage.push(blast);
            assert!(
                game.scene
                    .send_named("!player", "SetHealth", &target.to_string(), 0.)
            );
            sim.step(Some(&mut game), None);

            game.scene.player_damage.extend([heal, blast]);
            sim.step(Some(&mut game), None);
            assert_eq!(game.inventory.health, 60.);
            assert_eq!(
                game.scene.player_damage,
                [DamageInfo::to_health(target as f32, feet), heal]
            );

            sim.set_fly(false);
            for _ in 0..2 {
                sim.step(Some(&mut game), None);
                assert!(game.scene.player_damage.is_empty());
                assert_eq!(game.inventory.health, expected);
                assert_eq!(game.inventory.armor, 30.);
            }
        }
    }

    #[test]
    fn flight_does_not_store_a_pending_hit_impulse_for_walking() {
        let world = World {
            entities: vec![modkit_core::Entity {
                properties: vec![("classname".into(), "info_target".into())],
            }],
            ..Default::default()
        };
        let (mut sim, mut game) = flight_fixture(world, true);
        // Exercise delivery of a queued hit, independently of target selection.
        game.ai
            .player_hits
            .push(hl2_simulation::ai::runtime::PlayerHit {
                attacker: 0,
                damage: 0.,
                punch: glam::Vec3::ZERO,
                impulse: glam::Vec3::X * 100.,
                fade: None,
            });
        sim.step(Some(&mut game), None);
        assert!(game.ai.player_hits.is_empty());
        assert_eq!(game.player_impulse, glam::Vec3::ZERO);

        sim.set_fly(false);
        sim.step(Some(&mut game), None);
        assert_eq!(sim.player.velocity.x, 0.);
    }

    #[test]
    fn the_feet_follow_the_eye_in_flight() {
        let start = glam::Vec3::Z * 128.;
        let mut sim = Simulation::new(&World::default(), start, 0., 0., true, vec![]);
        sim.input.jump = true;
        (0..10).for_each(|_| sim.step_player(None));
        assert!(sim.eye.z > start.z + 10., "{}", sim.eye);
        assert_eq!(sim.feet(), sim.eye - glam::Vec3::Z * 64.);
        let target = glam::Vec3::new(5., 6., 700.);
        sim.set_eye(target);
        assert_eq!((sim.eye, sim.feet().z), (target, 636.));
        sim.set_fly(false);
        assert_eq!((sim.feet().z, sim.player.eye()), (636., target));
    }
    #[test]
    fn pause_does_not_advance_player_and_resume_retains_fixed_tick() {
        let mut sim = Simulation::new(
            &World::default(),
            glam::Vec3::new(0., 0., 128.),
            0.,
            0.,
            false,
            vec![],
        );
        sim.step(None, None);
        let before = sim.player.clone();
        sim.paused = true;
        for _ in 0..10 {
            sim.step(None, None);
        }
        assert_eq!(sim.player.ticks, before.ticks);
        assert_eq!(sim.player.feet, before.feet);
        assert_eq!(sim.player.velocity, before.velocity);
        sim.paused = false;
        sim.step(None, None);
        assert_eq!(sim.player.ticks, before.ticks + 1);
    }
    #[test]
    fn script_ui_entries_keep_running_while_a_menu_dialog_pauses_the_world() {
        let script: Vec<Command> = serde_json::from_value(serde_json::json!([
            {"tick": 2, "label": "options-open"},
            {"tick": 5, "ui": [{"action": "command", "command": "sv_cheats 1"}], "label": "dialog-input"}
        ]))
        .unwrap();
        let mut ui = crate::ui_host::Console::new(Default::default());
        let mut game = crate::gameplay::Gameplay::synthetic(World::default());
        // A map that has started: past its spawn hold, which runs even under a menu.
        game.scene.think_logic_autos_now(&game.world);
        let mut sim = Simulation::new(
            &World::default(),
            glam::Vec3::Z * 128.,
            0.,
            0.,
            false,
            script,
        );
        ui.source.set_mode(hl2_ui::console::Mode::Options);
        sim.paused = ui.source.paused();
        for _ in 0..5 {
            sim.step(Some(&mut game), Some(&mut ui));
        }
        assert!(!sim.world_running());
        assert_eq!(sim.host_tick, 5);
        assert!(sim.finished);
        assert!(ui.source.cheats);
        assert_eq!(ui.source.mode(), hl2_ui::console::Mode::Options);
        let labels: Vec<_> = sim
            .samples
            .iter()
            .map(|s| (s.label.as_str(), s.host_tick))
            .collect();
        assert_eq!(labels, [("options-open", 2), ("dialog-input", 5)]);
    }
    #[test]
    fn background_level_world_runs_behind_the_menu_without_player_input() {
        let forward: Vec<Command> = serde_json::from_str(
            &serde_json::to_string(
                &(1..=20)
                    .map(|tick| serde_json::json!({"tick": tick, "forward": 1.0, "primary": true}))
                    .collect::<Vec<_>>(),
            )
            .unwrap(),
        )
        .unwrap();
        let run = |background: bool| {
            let mut ui = crate::ui_host::Console::new(Default::default());
            ui.source.level_loaded(background);
            if !background {
                ui.source.set_mode(hl2_ui::console::Mode::Pause);
            }
            let mut game = crate::gameplay::Gameplay::synthetic(World::default());
            let start = glam::Vec3::new(0., 0., 128.);
            let mut sim = Simulation::new(&World::default(), start, 0., 0., false, forward.clone());
            sim.paused = ui.source.paused();
            for _ in 0..20 {
                sim.step(Some(&mut game), Some(&mut ui));
            }
            (sim, game.scene.time)
        };

        // Main menu over a background level: the world advances, the player ignores input.
        let (sim, time) = run(true);
        assert!(sim.paused() && sim.world_running());
        assert!(time > 0., "scene time {time}");
        assert_eq!(sim.player.ticks, 20);
        assert_eq!(sim.player.feet.truncate(), glam::Vec2::ZERO);

        // Pause menu over a newly loaded gameplay map: only its spawn hold runs (the logic_auto
        // think at 0.2 s, so its first frame shows behind the menu), the player stays put, then
        // nothing advances.
        let (sim, time) = run(false);
        assert!(sim.paused() && !sim.world_running());
        assert!((time - 0.21).abs() < 1e-6, "scene time {time}");
        assert_eq!(sim.player.feet.truncate(), glam::Vec2::ZERO);
    }
    #[test]
    fn a_frozen_view_ignores_player_actions_but_applies_entity_setup() {
        // d1_trainstation_01 starts under the intro's point_viewcontrol: a fixture's inputs to
        // map entities still arrive, its weapon actions do not.
        let script: Vec<Command> = serde_json::from_value(serde_json::json!([{
            "tick": 1,
            "actions": [
                {"action": "loadout"},
                {"action": "send", "target": "relay", "input": "Trigger"}
            ]
        }]))
        .unwrap();
        let world = World {
            entities: vec![modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "logic_relay".into()),
                    ("targetname".into(), "relay".into()),
                ],
            }],
            ..Default::default()
        };
        let mut game = crate::gameplay::Gameplay::synthetic(world.clone());
        let mut sim = Simulation::new(&world, glam::Vec3::Z * 128., 0., 0., false, script);
        sim.view_control = Some(hl2_simulation::view_control::View {
            freeze_player: true,
            ..Default::default()
        });
        sim.step(Some(&mut game), None);
        assert_eq!(game.scene.diagnostics.inputs_delivered, 1);
        assert!(game.inventory.owned.is_empty());
    }
    #[test]
    fn a_scenes_seat_takes_the_keys_but_leaves_the_player_in_control() {
        let mut sim = Simulation::new(&World::default(), glam::Vec3::Z, 0., 0., false, vec![]);
        assert!(!sim.frozen() && !sim.held());
        let mut seat = vehicle::Seat::default();
        seat.view = Some(vehicle::scene_view(glam::Vec3::Z, glam::Vec3::ZERO));
        sim.vehicle = Some(seat);
        sim.refresh_scripted_view(&crate::gameplay::Gameplay::synthetic(World::default()));
        assert!(sim.view_control.is_some(), "he sees from the seat");
        assert!(sim.frozen() && !sim.held());
        sim.background_level = true;
        assert!(sim.held(), "a menu level holds him wherever he sits");
    }
    #[test]
    fn movement_schedule_uses_fifteen_milliseconds() {
        let mut app = App::new();
        app.add_plugins(MovementPlugin);
        assert_eq!(
            app.world().resource::<Time<Fixed>>().timestep(),
            std::time::Duration::from_millis(15)
        );
    }
    #[test]
    fn config_key_bindings_and_mouse_sensitivity_are_respected() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        let sim = Simulation::new(
            &World::default(),
            glam::Vec3::Z * 128.,
            0.,
            0.,
            false,
            vec![],
        );
        let mut custom_config = hl2_ui::config::Config::default();
        custom_config.mouse.sensitivity = 6.0;
        custom_config.mouse.invert = true;
        custom_config.keys.insert("+forward".into(), "KeyI".into());
        custom_config.keys.insert("+jump".into(), "KeyJ".into());

        let mut ui = crate::ui_host::Console::new(Default::default());
        ui.source.config = custom_config;

        app.insert_resource(sim)
            .insert_resource(ui)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .insert_resource(AccumulatedMouseMotion {
                delta: Vec2::new(50., 50.),
            })
            .add_message::<AppExit>()
            .add_message::<bevy::window::WindowEvent>()
            .add_message::<bevy::input::mouse::MouseWheel>();

        app.world_mut().spawn((
            Window {
                focused: true,
                ..default()
            },
            CursorOptions {
                grab_mode: CursorGrabMode::Locked,
                visible: false,
                ..default()
            },
            PrimaryWindow,
        ));

        // Press remapped keys KeyI and KeyJ
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyI);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyJ);

        app.world_mut()
            .run_system_once(crate::input::controls)
            .unwrap();

        let sim = app.world().resource::<Simulation>();
        assert_eq!(sim.input.forward, 1.0);
        assert!(sim.input.jump);
        // With 6.0 sensitivity (scale 2.0) and inverted pitch:
        // yaw: -50 * 0.001152 * 2.0 = -0.1152
        // pitch: 0 - 50 * 0.001152 * 2.0 * (-1.0) = +0.1152
        assert!((sim.yaw - (-0.1152)).abs() < 1e-4);
        assert!((sim.pitch - 0.1152).abs() < 1e-4);
    }
    #[test]
    fn only_window_setting_changes_queue_a_window_apply() {
        let mut sim = Simulation::new(
            &World::default(),
            glam::Vec3::Z * 128.,
            0.,
            0.,
            false,
            vec![],
        );
        let mut game = crate::gameplay::Gameplay::synthetic(World::default());
        let mut ui = crate::ui_host::Console::new(Default::default());
        sim.applied_window = Some(WindowSettings::of(&ui.source.config.video));
        let mut apply = |sim: &mut Simulation,
                         ui: &mut crate::ui_host::Console,
                         cfg: hl2_ui::config::Config| {
            // As in the real path: the console stores the new configuration before the
            // effect reaches the simulation.
            ui.source.config = cfg.clone();
            sim.console_effects(
                ui,
                &mut game,
                vec![hl2_ui::console::Effect::ApplyConfig(Box::new(cfg))],
            );
            sim.pending_video_config.take().is_some()
        };
        let mut cfg = ui.source.config.clone();
        cfg.mouse.sensitivity += 1.;
        cfg.audio.volume = 0.3;
        cfg.video.fov = 80.;
        cfg.video.gamma = 2.0;
        assert!(
            !apply(&mut sim, &mut ui, cfg.clone()),
            "non-window settings"
        );
        cfg.video.width += 16;
        assert!(apply(&mut sim, &mut ui, cfg.clone()), "resolution");
        cfg.video.display_mode = match cfg.video.display_mode {
            hl2_ui::config::DisplayMode::Windowed => hl2_ui::config::DisplayMode::Fullscreen,
            _ => hl2_ui::config::DisplayMode::Windowed,
        };
        assert!(apply(&mut sim, &mut ui, cfg.clone()), "display mode");
        assert!(!apply(&mut sim, &mut ui, cfg), "same settings again");
    }

    #[test]
    fn config_effect_updates_simulation_fov_and_console_config() {
        let mut sim = Simulation::new(
            &World::default(),
            glam::Vec3::Z * 128.,
            0.,
            0.,
            false,
            vec![],
        );
        let mut game = crate::gameplay::Gameplay::synthetic(World::default());
        let mut ui = crate::ui_host::Console::new(Default::default());
        assert_eq!(sim.fov, 75.0);

        let mut new_config = ui.source.config.clone();
        new_config.video.fov = 90.0;
        new_config.audio.volume = 0.42;

        sim.console_effects(
            &mut ui,
            &mut game,
            vec![hl2_ui::console::Effect::ApplyConfig(Box::new(
                new_config.clone(),
            ))],
        );

        assert_eq!(sim.fov, 90.0);
        assert_eq!(ui.source.config.video.fov, 90.0);
        assert_eq!(ui.source.config.audio.volume, 0.42);
    }

    #[test]
    fn config_effect_detail_change_reloads_active_map() {
        let mut sim = Simulation::new(&World::default(), glam::Vec3::ZERO, 0., 0., false, vec![]);
        let world = World {
            name: "d1_trainstation_01".into(),
            ..Default::default()
        };
        let mut game = crate::gameplay::Gameplay::synthetic(world);
        let mut ui = crate::ui_host::Console::new(Default::default());

        // Settings reach the render budget even when no window setting changes.
        sim.pending_budget = None;
        // First apply initializes applied_detail without reload
        let mut cfg = ui.source.config.clone();
        sim.console_effects(
            &mut ui,
            &mut game,
            vec![hl2_ui::console::Effect::ApplyConfig(Box::new(cfg.clone()))],
        );
        assert_eq!(ui.map_request, None);
        assert_eq!(sim.applied_detail, Some(cfg.video.load_detail()));
        assert_eq!(sim.pending_budget, Some(cfg.video.render_budget()));

        // Change model detail -> triggers map reload
        cfg.video.advanced.model_detail = hl2_ui::config::ModelDetail::Low;
        sim.console_effects(
            &mut ui,
            &mut game,
            vec![hl2_ui::console::Effect::ApplyConfig(Box::new(cfg.clone()))],
        );
        assert_eq!(ui.map_request.as_deref(), Some("d1_trainstation_01"));
        assert!(sim.loading);
        ui.map_request = None;
        sim.loading = false;

        // Change texture detail -> triggers map reload
        cfg.video.advanced.texture_detail = hl2_ui::config::TextureDetail::Low;
        sim.console_effects(
            &mut ui,
            &mut game,
            vec![hl2_ui::console::Effect::ApplyConfig(Box::new(cfg.clone()))],
        );
        assert_eq!(ui.map_request.as_deref(), Some("d1_trainstation_01"));
        assert!(sim.loading);
    }

    #[test]
    fn config_effect_hdr_change_reloads_only_when_the_frame_kind_changes() {
        use hl2_ui::config::HdrMode;
        let mut sim = Simulation::new(&World::default(), glam::Vec3::ZERO, 0., 0., false, vec![]);
        let world = World {
            name: "d1_trainstation_01".into(),
            ..Default::default()
        };
        let mut game = crate::gameplay::Gameplay::synthetic(world);
        let mut ui = crate::ui_host::Console::new(Default::default());
        let mut cfg = ui.source.config.clone();
        let mut apply = |sim: &mut Simulation, cfg: &hl2_ui::config::Config| {
            sim.console_effects(
                &mut ui,
                &mut game,
                vec![hl2_ui::console::Effect::ApplyConfig(Box::new(cfg.clone()))],
            );
            let reloaded = ui.map_request.take().is_some();
            sim.loading = false;
            reloaded
        };
        assert!(!apply(&mut sim, &cfg), "the first apply only records");
        cfg.video.hdr = HdrMode::Bloom;
        assert!(apply(&mut sim, &cfg), "Full to Bloom leaves HDR");
        cfg.video.hdr = HdrMode::None;
        assert!(!apply(&mut sim, &cfg), "Bloom and None are both LDR");
        cfg.video.hdr = HdrMode::Full;
        assert!(apply(&mut sim, &cfg), "back to HDR");
    }

    #[test]
    fn console_effects_routes_play_sound_to_ui_sound_requests() {
        let mut sim = Simulation::new(&World::default(), glam::Vec3::ZERO, 0., 0., false, vec![]);
        let mut game = crate::gameplay::Gameplay::synthetic(World::default());
        let mut ui = crate::ui_host::Console::new(Default::default());

        sim.console_effects(
            &mut ui,
            &mut game,
            vec![
                hl2_ui::console::Effect::PlaySound("ui/buttonrollover.wav".into()),
                hl2_ui::console::Effect::PlaySound("ui/buttonclickrelease.wav".into()),
            ],
        );

        assert_eq!(game.sound_requests.len(), 2);
        assert_eq!(
            game.sound_requests[0],
            hl2_simulation::sounds::SoundRequest::ui("ui/buttonrollover.wav")
        );
        assert!(game.sound_requests[0].ui);
        assert_eq!(
            game.sound_requests[1],
            hl2_simulation::sounds::SoundRequest::ui("ui/buttonclickrelease.wav")
        );
        assert!(game.sound_requests[1].ui);
    }

    #[test]
    fn background_map_setting_does_not_interrupt_gameplay_map_load() {
        let mut sim = Simulation::new(
            &World::default(),
            glam::Vec3::Z * 128.,
            0.,
            0.,
            false,
            vec![],
        );
        let mut game = crate::gameplay::Gameplay::synthetic(World::default());
        let mut ui = crate::ui_host::Console::new(Default::default());

        // Simulate gameplay map load requested
        sim.console_effects(
            &mut ui,
            &mut game,
            vec![hl2_ui::console::Effect::Map("ep1_citadel_00".into())],
        );
        assert!(sim.loading);
        assert_eq!(ui.map_request.as_deref(), Some("ep1_citadel_00"));
        assert!(!ui.background_request);

        // Attempting to set a background map while gameplay map is loading must NOT overwrite the gameplay load
        sim.console_effects(
            &mut ui,
            &mut game,
            vec![hl2_ui::console::Effect::MainMenuMap(
                hl2_ui::console::GameMap::new("hl2", "background02"),
            )],
        );
        assert!(sim.loading);
        assert_eq!(ui.map_request.as_deref(), Some("ep1_citadel_00"));
        assert!(!ui.background_request);
        assert!(
            ui.source
                .shell
                .panel
                .output
                .iter()
                .any(|s| s.contains("Gameplay map load in progress"))
        );
    }
    #[test]
    fn running_background_worker_does_not_drop_new_background_request() {
        let mut sim = Simulation::new(
            &World::default(),
            glam::Vec3::Z * 128.,
            0.,
            0.,
            false,
            vec![],
        );
        let mut game = crate::gameplay::Gameplay::synthetic(World::default());
        let mut ui = crate::ui_host::Console::new(Default::default());
        sim.loading = true;
        ui.source.start_background_loading("hl2", "background01");
        // The campaign has consumed the first request while its worker remains active.
        assert!(!ui.background_request);
        sim.console_effects(
            &mut ui,
            &mut game,
            vec![hl2_ui::console::Effect::MainMenuMap(
                hl2_ui::console::GameMap::new("ep2", "ep2_background01"),
            )],
        );
        assert_eq!(ui.map_request.as_deref(), Some("ep2_background01"));
        assert_eq!(ui.map_request_game.as_deref(), Some("ep2"));
        assert!(ui.background_request);
    }

    #[test]
    fn global_set_toggles_invulnerability_and_player_weaponstrip_strips_suit_and_flashlight() {
        let mut sim = Simulation::new(&World::default(), glam::Vec3::ZERO, 0., 0., false, vec![]);
        let mut game = crate::gameplay::Gameplay::synthetic(World::default());
        let mut ui = crate::ui_host::Console::new(Default::default());
        game.scene.globals.set_state(
            "gordon_invulnerable",
            hl2_simulation::globals::GlobalState::On,
        );
        game.inventory.suit = true;
        game.inventory.armor = 100.;
        game.inventory.active = "weapon_smg1".into();
        game.inventory.owned.insert("weapon_smg1".into(), 45);
        game.inventory.reserve_ammo.insert("SMG1".into(), 90);
        game.inventory.pistol_ammo = 18;
        let light = game.scene.flashlight.step(
            1,
            true,
            None,
            hl2_simulation::flashlight::Context {
                suit: true,
                ..Default::default()
            },
        );
        assert!(light.on);

        let info = || hl2_simulation::player_damage::DamageInfo::new(10., 0, glam::Vec3::ZERO);
        let mut player = Player::new(glam::Vec3::ZERO);
        game.scene.player_damage.push(info());
        assert!(!game.player_outcome(&mut player));
        assert_eq!(game.inventory.health, 100.);

        let effects = ui
            .source
            .submit("sv_cheats 1; global_set gordon_invulnerable 0");
        sim.console_effects(&mut ui, &mut game, effects);
        game.scene.player_damage.push(info());
        assert!(!game.player_outcome(&mut player));
        assert!(game.inventory.health < 100.);

        let health_after_hit = game.inventory.health;
        let effects = ui.source.submit("global_set gordon_invulnerable 1");
        sim.console_effects(&mut ui, &mut game, effects);
        game.scene.player_damage.push(info());
        assert!(!game.player_outcome(&mut player));
        assert_eq!(game.inventory.health, health_after_hit);

        let effects = ui.source.submit(
            "ent_create player_weaponstrip; ent_fire player_weaponstrip StripWeaponsAndSuit",
        );
        sim.console_effects(&mut ui, &mut game, effects);
        let mut physics = hl2_simulation::physics::Physics::default();
        game.tick(
            &mut physics,
            &player,
            glam::Vec3::ZERO,
            glam::Vec3::X,
            false,
        );
        assert!(game.inventory.owned.is_empty());
        assert!(game.inventory.active.is_empty());
        assert!(game.inventory.reserve_ammo.is_empty());
        assert_eq!(game.inventory.pistol_ammo, 0);
        assert!(!game.inventory.suit);
        assert_eq!(game.inventory.armor, 0.);
        let light = game.scene.flashlight.step(
            0,
            true,
            None,
            hl2_simulation::flashlight::Context {
                suit: game.inventory.suit,
                ..Default::default()
            },
        );
        assert!(!light.on);
    }

    #[test]
    fn impulse_101_and_loadout_action_keep_active_weapon_and_refill_ammo() {
        use hl2_simulation::gameplay::Weapon;

        let mut sim = Simulation::new(&World::default(), glam::Vec3::ZERO, 0., 0., false, vec![]);
        let mut game = crate::gameplay::Gameplay::synthetic(World::default());
        let mut ui = crate::ui_host::Console::new(Default::default());
        game.weapons.insert(
            "weapon_crowbar".into(),
            Weapon {
                class: "weapon_crowbar".into(),
                magazine: -1,
                ammo_type: "None".into(),
                ..Default::default()
            },
        );
        game.weapons.insert(
            "weapon_smg1".into(),
            Weapon {
                class: "weapon_smg1".into(),
                magazine: 45,
                default_clip: 45,
                ammo_type: "SMG1".into(),
                ammo_max: 225,
                secondary_ammo_type: "SMG1_Grenade".into(),
                secondary_ammo_max: 3,
                ..Default::default()
            },
        );
        game.precached_weapons.insert("weapon_crowbar".into());
        game.precached_weapons.insert("weapon_smg1".into());

        // Unarmed: `impulse 101` equips the crowbar, fills weapons and reserve ammo.
        let effects = ui.source.submit("sv_cheats 1; impulse 101");
        sim.console_effects(&mut ui, &mut game, effects);
        assert_eq!(game.inventory.active, "weapon_crowbar");
        assert!(game.inventory.owned.contains_key("weapon_smg1"));
        assert_eq!(
            game.inventory.reserve_for("weapon_smg1", &game.weapons),
            225
        );

        // Armed with SMG1: spend clip and reserve ammo, then `impulse 101` refills without
        // resetting the active weapon back to the crowbar or overwriting `previous`.
        game.inventory
            .give("weapon_smg1", &game.weapons, game.scene.time);
        assert_eq!(game.inventory.active, "weapon_smg1");
        assert_eq!(game.inventory.previous, "weapon_crowbar");
        game.inventory.owned.insert("weapon_smg1".into(), 12);
        game.inventory.reserve_ammo.insert("SMG1".into(), 10);
        game.inventory.reserve_ammo.insert("SMG1_Grenade".into(), 0);

        let effects = ui.source.submit("impulse 101");
        sim.console_effects(&mut ui, &mut game, effects);
        assert_eq!(game.inventory.active, "weapon_smg1");
        assert_eq!(game.inventory.previous, "weapon_crowbar");
        assert_eq!(game.inventory.owned.get("weapon_smg1"), Some(&12));
        assert_eq!(
            game.inventory.reserve_for("weapon_smg1", &game.weapons),
            225
        );
        assert_eq!(
            game.inventory.secondary_for("weapon_smg1", &game.weapons),
            3
        );

        // `Action::Loadout` (F3) uses the same path and likewise keeps `weapon_smg1` active.
        game.inventory.reserve_ammo.insert("SMG1".into(), 5);
        game.inventory.reserve_ammo.insert("SMG1_Grenade".into(), 1);
        game.actions.push(crate::gameplay::Action::Loadout);
        let mut physics = hl2_simulation::physics::Physics::default();
        let player = Player::new(glam::Vec3::ZERO);
        game.tick(
            &mut physics,
            &player,
            glam::Vec3::ZERO,
            glam::Vec3::X,
            false,
        );
        assert_eq!(game.inventory.active, "weapon_smg1");
        assert_eq!(game.inventory.previous, "weapon_crowbar");
        assert_eq!(
            game.inventory.reserve_for("weapon_smg1", &game.weapons),
            225
        );
        assert_eq!(
            game.inventory.secondary_for("weapon_smg1", &game.weapons),
            3
        );

        // Uncached crowbar while already holding SMG1: queued without switching away on arrival.
        game.precached_weapons.remove("weapon_crowbar");
        game.inventory.owned.remove("weapon_crowbar");
        game.weapon_requests.clear();
        assert!(!game.request_loadout());
        let crowbar_req = game
            .weapon_requests
            .iter()
            .find(|r| r.weapon_id == "weapon_crowbar")
            .expect("crowbar queued");
        assert!(!crowbar_req.equip);
        assert!(!crowbar_req.priority);
        assert_eq!(game.inventory.active, "weapon_smg1");
    }

    fn trigger_center(game: &crate::gameplay::Gameplay, class: &str) -> (usize, glam::Vec3) {
        let id = game
            .world
            .entities
            .iter()
            .position(|e| e.class() == class)
            .unwrap_or_else(|| panic!("missing {class}"));
        let model = game.world.entities[id]
            .get("model")
            .and_then(|s| s.strip_prefix('*'))
            .and_then(|s| s.parse::<usize>().ok())
            .expect("trigger brush model");
        let bm = game
            .world
            .brush_models
            .iter()
            .find(|m| m.id == model)
            .expect("brush model");
        let local = bm
            .brushes
            .first()
            .and_then(|brush| {
                let axis = |dir: glam::Vec3| {
                    brush
                        .planes
                        .iter()
                        .find(|p| (p.normal - dir).length_squared() < 1e-4)
                        .map(|p| p.distance)
                };
                let (x0, x1) = (-axis(-glam::Vec3::X)?, axis(glam::Vec3::X)?);
                let (y0, y1) = (-axis(-glam::Vec3::Y)?, axis(glam::Vec3::Y)?);
                let (z0, z1) = (-axis(-glam::Vec3::Z)?, axis(glam::Vec3::Z)?);
                Some(glam::Vec3::new(x0 + x1, y0 + y1, z0 + z1) * 0.5)
            })
            .unwrap_or_else(|| (bm.mins + bm.maxs) * 0.5);
        let state = &game.scene.states[id];
        (id, state.rotation * local + state.origin)
    }

    fn verify_coast_watery_death(root: &std::path::Path) {
        let mut coast = crate::assets::load(root, "hl2", "d2_coast_01").unwrap();
        let game = &mut coast.gameplay;
        let (_, center) = trigger_center(game, "trigger_waterydeath");
        game.inventory.suit = true;
        game.inventory.health = 100.;
        game.inventory.armor = 0.;
        game.player_damage.take_scale = 2.0; // Hard skill must NOT double self-DMG_GENERIC.
        let mut physics = hl2_simulation::physics::Physics::default();
        let mut player = Player::new(center + glam::Vec3::Z * 28.);
        let mut saw_play = false;
        // Bites come 0.3 s after the touch and after each other, on the first tick past that time.
        for _ in 0..44 {
            game.sound_requests.clear();
            game.tick(&mut physics, &player, center, glam::Vec3::X, false);
            saw_play |= game
                .sound_requests
                .iter()
                .any(|s| s.name == "coast.leech_bites_loop" && s.patch.is_some());
            game.player_outcome(&mut player);
        }
        assert!(
            saw_play,
            "leech loop did not start inside trigger_waterydeath"
        );
        assert_eq!(game.inventory.health, 94.);
        player.feet = glam::Vec3::new(0., 0., 2000.);
        game.sound_requests.clear();
        game.tick(&mut physics, &player, player.feet, glam::Vec3::X, false);
        for cue in hl2_simulation::entities::WATERY_DEATH_SOUNDS {
            assert!(game.sound_requests.iter().any(|s| {
                s.name == cue
                    && s.patch == Some(hl2_simulation::sounds::PatchOp::FadeOut { seconds: 0.5 })
            }));
        }
    }

    fn verify_citadel_weapon_strip(root: &std::path::Path) {
        let mut citadel = crate::assets::load(root, "hl2", "d3_citadel_03").unwrap();
        let game = &mut citadel.gameplay;
        let (strip_id, center) = trigger_center(game, "trigger_weapon_strip");
        game.inventory.suit = true;
        game.inventory.armor = 50.;
        game.inventory
            .give("weapon_smg1", &game.weapons, game.scene.time);
        game.inventory.reserve_ammo.insert("SMG1".into(), 90);
        let mut player = Player::new(center + glam::Vec3::Z * 28.);
        let mut physics = hl2_simulation::physics::Physics::default();

        game.tick(&mut physics, &player, center, glam::Vec3::X, false);
        assert!(game.inventory.owned.contains_key("weapon_smg1"));
        assert!(!game.scene.prevent_weapon_pickup());

        game.scene.send(strip_id, "Enable", "");
        game.tick(&mut physics, &player, center, glam::Vec3::X, false);
        game.tick(&mut physics, &player, center, glam::Vec3::X, false);
        assert!(game.inventory.owned.is_empty());
        assert!(game.inventory.suit);
        assert_eq!(game.inventory.armor, 50.);
        assert_eq!(game.inventory.reserve_ammo.get("SMG1"), Some(&90));
        assert!(game.scene.prevent_weapon_pickup());

        player.feet = glam::Vec3::new(0., 0., -2000.);
        game.tick(&mut physics, &player, player.feet, glam::Vec3::X, false);
        assert!(!game.scene.prevent_weapon_pickup());
    }

    #[test]
    #[ignore = "requires an owned Half-Life 2 installation"]
    fn owned_coast_and_citadel_hazard_triggers() {
        let Ok(root) = source_assets::install::discover() else {
            return;
        };
        if !root.join("hl2/maps/d2_coast_01.bsp").is_file()
            || !root.join("hl2/maps/d3_citadel_03.bsp").is_file()
        {
            return;
        }
        verify_coast_watery_death(&root);
        verify_citadel_weapon_strip(&root);
    }
}
