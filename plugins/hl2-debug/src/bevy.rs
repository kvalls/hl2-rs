//! Optional Bevy adapter; no dependency on the application host.
pub mod agent;
pub mod background;
mod drones;
mod geometry;
pub mod host;
pub mod input;
mod map_dump;
mod messages;
pub mod objectives;
pub mod perf_record;
mod prompt;
pub mod repeat;

pub fn install(app: &mut bevy::prelude::App) {
    hl2_bevy::rcon::install(app);
    messages::install(app);
}
/// The developer runtime; the application injects it before startup settings are applied.
pub fn runtime() -> Box<dyn hl2_bevy::extensions::RuntimeExtension> {
    Box::<host::State>::default()
}
