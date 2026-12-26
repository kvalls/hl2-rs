//! App-loop setup and rendering policy before map cameras are created.
use bevy::{
    ecs::schedule::IntoScheduleConfigs,
    prelude::{App, Startup, Update},
};

pub(crate) fn make_app(options: &crate::Options) -> App {
    let mut app = App::new();
    if options.background {
        app.add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(
            crate::performance::background_interval(options.profile, options.max_fps),
        ));
    }
    app.add_systems(
        Startup,
        crate::rendering::drawing::configure.before(crate::setup),
    );
    app.add_systems(
        Update,
        crate::audio::deferred::poll.after(crate::campaign::poll),
    );
    app
}
