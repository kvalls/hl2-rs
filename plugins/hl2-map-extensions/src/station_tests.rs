//! The installed Station 02 for the tests that need it, read and built once for all of them.

use crate::{MapExtensions, NO_MODELS};
use modkit_core::{World, world_extension::WorldExtension};
use source_assets::{bsp::Bsp, install, vpk::Vfs};
use std::sync::LazyLock;

pub(crate) const STATION: &str = "d1_trainstation_02";

pub(crate) fn installed_files() -> &'static Vfs {
    static FILES: LazyLock<Vfs> =
        LazyLock::new(|| Vfs::mount_game(&install::discover().unwrap(), "hl2").unwrap());
    &FILES
}

/// The map as installed.
pub(crate) fn installed_station() -> &'static World {
    static WORLD: LazyLock<World> = LazyLock::new(|| {
        let map = installed_files().read(&format!("maps/{STATION}.bsp"));
        Bsp::parse(&map.unwrap().unwrap())
            .unwrap()
            .world(STATION)
            .unwrap()
    });
    &WORLD
}

/// The map with the built-in extensions; the light takes half a minute to bake.
pub(crate) fn extended_station() -> &'static World {
    static WORLD: LazyLock<World> = LazyLock::new(|| {
        let mut world = installed_station().clone();
        let extensions = MapExtensions::builtin().unwrap();
        extensions.extend("hl2", STATION, &mut world, &NO_MODELS);
        world
    });
    &WORLD
}
