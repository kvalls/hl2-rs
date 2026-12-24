//! A new game chosen in the menu, then played with the keyboard and the mouse.
use super::{Campaign, loading_owned_tests::init_map_assets, poll, tests::test_options};
use crate::{gameplay::Gameplay, simulation::Simulation, ui_host};
use bevy::{
    input::mouse::AccumulatedMouseMotion,
    prelude::{
        App, AppExit, ButtonInput, IntoScheduleConfigs, KeyCode, MouseButton, ResMut, Update,
        Window,
    },
    window::{CursorOptions, PrimaryWindow},
};
use std::time::{Duration, Instant};

fn fixed_step(
    mut sim: ResMut<Simulation>,
    mut game: ResMut<Gameplay>,
    mut ui: ResMut<ui_host::Console>,
) {
    sim.step(Some(&mut game), Some(&mut ui));
}

/// The main menu over nothing, with the systems that carry live input to the player.
fn menu(root: &std::path::Path) -> App {
    let mut app = App::new();
    init_map_assets(&mut app)
        .init_resource::<crate::Status>()
        .init_resource::<crate::rendering::actor_poses::ActorPoses>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<Campaign>()
        .add_message::<AppExit>()
        .add_message::<bevy::window::WindowEvent>()
        .add_message::<bevy::input::mouse::MouseWheel>()
        .insert_resource(test_options(root))
        .insert_resource(Gameplay::synthetic(Default::default()))
        .insert_resource(Simulation::new(
            &Default::default(),
            glam::Vec3::ZERO,
            0.,
            0.,
            false,
            vec![],
        ));
    let vfs = source_assets::vpk::Vfs::mount(root).expect("mount game");
    let mut console = hl2_ui::console::Console::load(&vfs, Default::default());
    console.level_loaded(true);
    app.insert_resource(ui_host::Console::new(console));
    app.world_mut().spawn((
        Window {
            focused: true,
            ..Default::default()
        },
        CursorOptions::default(),
        PrimaryWindow,
    ));
    app.add_systems(
        Update,
        (
            poll,
            crate::ui_system::update_ui,
            crate::input::controls,
            fixed_step,
        )
            .chain(),
    );
    app
}

fn tap(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.clear();
    keys.release(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
}

/// Opens `game`'s New Game dialog, accepts its first chapter and waits until play starts.
fn new_game(app: &mut App, game: &str, map: &str) {
    let effects = app
        .world_mut()
        .resource_mut::<ui_host::Console>()
        .source
        .submit(&format!("gamemenucommand OpenNewGameDialog {game}"));
    assert!(effects.is_empty(), "{effects:?}");
    app.update();
    tap(app, KeyCode::Enter);
    let deadline = Instant::now() + Duration::from_secs(60);
    while app.world().resource::<Gameplay>().world.name != map
        || app.world().resource::<Simulation>().loading()
    {
        assert!(Instant::now() < deadline, "{game}/{map} did not load");
        std::thread::sleep(Duration::from_millis(2));
        app.update();
    }
}

fn feet(app: &App) -> glam::Vec3 {
    let feet = app.world().resource::<Simulation>().player.feet;
    glam::Vec3::from_array(feet.to_array())
}

/// Lost Coast starts with a `point_viewcontrol` on the player who gets up (`blackout`); the
/// trigger that its last frame enables moves the player to the beach and gives the view back.
#[test]
#[ignore = "requires owned HL2 installation"]
fn lost_coast_new_game_gives_the_player_control_after_the_intro() {
    let root = source_assets::install::discover().expect("owned install");
    let mut app = menu(&root);
    new_game(&mut app, "lostcoast", "d2_lostcoast");
    let start = feet(&app);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);
    let mut views = Vec::new();
    let mut freed = None;
    for tick in 0..700 {
        app.update();
        match app.world().resource::<Simulation>().view_control {
            Some(view) => views.push(view),
            None if freed.is_none() && !views.is_empty() => freed = Some((tick, feet(&app))),
            _ => {}
        }
    }
    let (tick, landed) = freed.expect("the view returns to the player");
    assert!((400..460).contains(&tick), "{tick}");
    // Until then the view is that of someone lying on their back who rolls over and gets up,
    // and ends in the eyes the player gets.
    let (first, last) = (views[0], views[views.len() - 1]);
    assert!(first.pitch < -60., "{first:?}");
    assert!(views.iter().any(|v| v.roll > 20.), "never rolls over");
    assert!(last.pitch.abs() < 3. && last.roll.abs() < 3., "{last:?}");
    let eye = landed + glam::Vec3::Z * 64.;
    assert!(last.origin.distance(eye) < 30., "{last:?} {eye}");
    assert!(landed.distance(start) > 200., "{landed}");
    assert!(feet(&app).distance(landed) > 200., "{}", feet(&app));
}
