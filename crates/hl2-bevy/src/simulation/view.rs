//! Resolve authored cameras without advancing the fixed simulation clock.
use super::Simulation;
use crate::gameplay::Gameplay;

impl Simulation {
    pub(crate) fn world_camera_fov(&self, view_degrees: f32, aspect: f32) -> f32 {
        if self.background_level {
            crate::camera::background_fov(aspect, self.standard_background)
        } else {
            self.video_policy.0.projection(
                view_degrees,
                self.fov,
                aspect,
                self.projection_parameter,
            )
        }
    }

    /// The roll of the active camera, degrees (positive leans right); the player's view has none.
    pub(crate) fn view_roll(&self) -> f32 {
        self.view_control.map_or(0., |view| view.roll)
    }

    pub(crate) fn prepare_background_view(&mut self, game: &mut Gameplay) {
        game.scene.think_logic_autos_now(&game.world);
        game.scene.tick(&game.world, self.player.feet, 0.);
        self.refresh_scripted_view(game);
    }

    pub(crate) fn refresh_scripted_view(&mut self, game: &Gameplay) {
        let states = &game.scene.states;
        let control = &game.scene.view_control;
        let goal = control.view(
            &game.world,
            |id| {
                states
                    .get(id)
                    .filter(|s| !s.killed)
                    .map(|s| (s.origin, s.rotation))
            },
            |id, name| attachment(game, id, name),
            self.eye,
        );
        let turn = &mut self.camera_turn;
        self.view_control = goal
            .map(|goal| control.follow(&game.world, turn, goal, game.scene.time))
            .or_else(|| game.scene.commentary.view_control_override())
            .or_else(|| self.extensions.iter().find_map(|e| e.view()))
            .or_else(|| self.vehicle.as_ref().and_then(|seat| seat.view));
        // GetFOV with the player's default; a finished return to the default lets it go.
        let time = game.scene.time;
        self.zoom_fov = game.scene.view_control.zoom.clone().and_then(|mut zoom| {
            zoom.default_fov = self.fov;
            let done = zoom.target == 0 && time >= zoom.time + f64::from(zoom.rate);
            (!done).then(|| zoom.get(time))
        });
        self.zoom_fov = (self.zoom_fov).or_else(|| self.vehicle.as_ref()?.fov);
    }
}

/// An entity's animated attachment in world space (CBaseAnimating::GetAttachment).
fn attachment(game: &Gameplay, id: usize, name: &str) -> Option<glam::Vec3> {
    let state = game.scene.states.get(id).filter(|s| !s.killed)?;
    let instance = game
        .world
        .model_instances
        .iter()
        .find(|i| i.entity == Some(id))?;
    let rig = game.world.rigs.get(&instance.asset_key())?;
    let local =
        rig.attachment_matrix(&game.scene.actor_matrices(rig, id), rig.attachment(name)?)?;
    Some(state.origin + state.rotation * local.w_axis.truncate())
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::{Entity, World};

    fn background(delay: f32) -> (Simulation, Gameplay) {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        };
        let output = format!("menu_camera,Enable,,{delay},-1");
        let world = World {
            entities: vec![
                entity(&[("classname", "logic_auto"), ("OnMapSpawn", &output)]),
                entity(&[
                    ("classname", "point_viewcontrol"),
                    ("targetname", "menu_camera"),
                    ("origin", "100 200 300"),
                    ("angles", "0 90 0"),
                ]),
            ],
            ..Default::default()
        };
        let sim = Simulation::new(&world, glam::Vec3::Z * 64., 0., 0., false, vec![]);
        (sim, Gameplay::synthetic(world))
    }

    #[test]
    fn initial_background_frame_uses_map_spawn_camera_without_advancing_clocks() {
        let (mut sim, mut game) = background(0.);
        sim.refresh_scripted_view(&game);
        assert!(sim.view_control.is_none(), "spawn I/O has not run yet");
        sim.prepare_background_view(&mut game);
        assert_eq!(sim.view_origin().to_array(), [100., 200., 300.]);
        assert!((sim.view_angles().0 - 90f32.to_radians()).abs() < 1e-5);
        assert_eq!(game.scene.time, 0.);
        assert_eq!(sim.player.ticks, 0);
        assert_eq!(sim.host_tick, 0);
        sim.prepare_background_view(&mut game);
        assert_eq!(sim.view_origin().to_array(), [100., 200., 300.]);
    }

    #[test]
    fn a_contributed_view_shows_until_a_camera_of_the_map_is_in_use() {
        struct Watcher(hl2_simulation::view_control::View);
        impl crate::extensions::RuntimeExtension for Watcher {
            fn view(&self) -> Option<hl2_simulation::view_control::View> {
                Some(self.0)
            }
        }
        let (mut sim, mut game) = background(0.);
        let watched = hl2_simulation::view_control::View {
            origin: glam::Vec3::new(7., 8., 9.),
            pitch: 10.,
            yaw: 20.,
            roll: 0.,
            freeze_player: true,
        };
        sim.extensions.push(Box::new(Watcher(watched)));
        let eye = sim.eye();
        sim.refresh_scripted_view(&game);
        assert_eq!(sim.view_origin().to_array(), [7., 8., 9.]);
        // The player stays where they are.
        assert_eq!(sim.eye(), eye);
        sim.prepare_background_view(&mut game);
        assert_eq!(sim.view_origin().to_array(), [100., 200., 300.]);
    }

    #[test]
    fn background_projection_is_stable_across_player_fov_initialization() {
        for fov in [75., 87.3083, 90.] {
            let (mut sim, mut game) = background(0.);
            sim.fov = fov;
            sim.prepare_background_view(&mut game);
            let projection = |game: &Gameplay| {
                crate::camera::world_fov(
                    game.inventory.view_fov(game.scene.time),
                    fov,
                    16. / 9.,
                    90.,
                    true,
                )
            };
            let first = projection(&game);
            game.inventory.fov.default_fov = sim.fov;
            assert_eq!(projection(&game), first);
            assert_eq!(first, crate::video::vertical_fov_for(75., 4. / 3.));
            assert_eq!(game.scene.time, 0.);
            assert_eq!(sim.host_tick, 0);
        }
    }

    #[test]
    fn background_preparation_preserves_authored_delays() {
        let (mut sim, mut game) = background(0.1);
        sim.prepare_background_view(&mut game);
        assert!(sim.view_control.is_none());
        assert_eq!(game.scene.time, 0.);
    }
}
