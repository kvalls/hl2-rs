//! The particle system definitions the game plays, and what their materials need.
use super::{BURNING_CHARACTER, CHARGE_TOKEN, HAND_GLOW};
use source_assets::pcf::{particle_systems, ParticleSystem};
use source_assets::vpk::Vfs;
use source_assets::vtf::SheetSequence;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The installed systems the game's own code plays, by file; their children come with them.
const FILES: &[(&str, &[&str])] = &[
    ("particles/burning_fx.pcf", &[BURNING_CHARACTER]),
    ("particles/fire_01.pcf", FIRES),
    (
        "particles/water_impact.pcf",
        &["slime_splash_01", "slime_splash_02", "slime_splash_03"],
    ),
    ("particles/vortigaunt_fx.pcf", &[CHARGE_TOKEN, HAND_GLOW]),
];
/// The files a game loads its other systems from.
const MANIFEST: &str = "particles/particles_manifest.txt";
/// C_FireSmoke's systems.
pub(super) const FIRES: &[&str] = &[
    "env_fire_tiny",
    "env_fire_small",
    "env_fire_medium",
    "env_fire_large",
    "env_fire_tiny_smoke",
    "env_fire_small_smoke",
    "env_fire_medium_smoke",
    "env_fire_large_smoke",
];

/// A material path from a PCF ("particle\\x\\y.vmt" -> "particle/x/y").
pub fn material_name(path: &str) -> String {
    let name = path.replace('\\', "/").to_ascii_lowercase();
    let name = name.strip_prefix("materials/").unwrap_or(&name);
    name.strip_suffix(".vmt").unwrap_or(name).to_owned()
}

/// Definitions by name (in small letters: names do not mind them) and each material's sheet.
#[derive(Default)]
pub struct Library {
    pub systems: BTreeMap<String, Arc<ParticleSystem>>,
    pub sheets: BTreeMap<String, Vec<SheetSequence>>,
    /// SpriteCard $OVERBRIGHTFACTOR per material.
    pub overbright: BTreeMap<String, f32>,
    /// SpriteCard $STARTFADESIZE and $ENDFADESIZE per material (fractions of the screen).
    pub fade_size: BTreeMap<String, (f32, f32)>,
    /// The height in texels of the textures that ropes run along.
    pub heights: BTreeMap<String, f32>,
    /// A map's own systems are among them.
    pub placed: bool,
    /// `time to sleep when not drawn` per system that sets it.
    pub sleep: BTreeMap<String, f32>,
}

impl Library {
    /// A system's `time to sleep when not drawn` (CParticleSystemDefinition default 8 s).
    pub fn sleep_time(&self, system: &str) -> f32 {
        self.sleep.get(system).copied().unwrap_or(8.)
    }
    pub fn overbright(&self, material: &str) -> f32 {
        self.overbright.get(material).copied().unwrap_or(1.)
    }
    pub(super) fn sheet(&self, system: &ParticleSystem) -> Option<&Vec<SheetSequence>> {
        self.sheets.get(system.material.as_deref()?)
    }
    /// Keeps the systems of a file that are played, and their children.
    fn take(&mut self, systems: Vec<ParticleSystem>, played: &[&str]) {
        let mut all: BTreeMap<_, _> = systems.into_iter().map(named).collect();
        self.keep(&mut all, played.iter().map(|s| s.to_ascii_lowercase()));
    }
    fn keep(
        &mut self,
        all: &mut BTreeMap<String, ParticleSystem>,
        played: impl Iterator<Item = String>,
    ) {
        let mut wanted: Vec<String> = played.collect();
        while let Some(name) = wanted.pop() {
            let Some(system) = all.remove(&name) else {
                continue;
            };
            wanted.extend(system.children.iter().map(|(child, _)| child.clone()));
            if let Some(time) = system.float("time to sleep when not drawn") {
                self.sleep.insert(name.clone(), time);
            }
            self.systems.insert(name, Arc::new(system));
        }
    }
    /// Every material the systems draw with.
    pub fn materials(&self) -> BTreeSet<String> {
        let drawn = self.systems.values().filter(|s| !s.renderers.is_empty());
        drawn.filter_map(|s| s.material.clone()).collect()
    }
    /// The materials of ropes: their texture repeats along them.
    pub fn rope_materials(&self) -> BTreeSet<String> {
        let rope =
            |s: &&Arc<ParticleSystem>| s.renderers.iter().any(|r| r.function == "render_rope");
        let ropes = self.systems.values().filter(rope);
        ropes.filter_map(|s| s.material.clone()).collect()
    }
    /// Reads what a material says about its sprites, and its texture's sheet.
    fn read_material(&mut self, vfs: &Vfs, material: &str) -> anyhow::Result<()> {
        // A material can keep a value for machines that are not short of fill rate.
        let value = |key: &str| {
            let full = format!("!lowfill?{key}");
            let mut values = [key, &full].into_iter();
            let value = values.find_map(|key| vfs.material_value(material, key).ok().flatten());
            value.and_then(|v| v.trim().parse::<f32>().ok())
        };
        if let (Some(start), Some(end)) = (value("$startfadesize"), value("$endfadesize")) {
            self.fade_size.insert(material.to_owned(), (start, end));
        }
        // Only SpriteCard has the parameter; lightning says it to Sprite, which does not
        // (stdshaders/spritecard.cpp, sprite_dx9.cpp).
        let card = vfs.material_shader(material)?.as_deref() == Some("spritecard");
        if let Some(v) = value("$overbrightfactor").filter(|_| card) {
            self.overbright.insert(material.to_owned(), v);
        }
        let Some(base) = vfs.base_texture(material).ok().flatten() else {
            return Ok(());
        };
        let path = format!("materials/{}.vtf", base.trim_end_matches(".vtf"));
        let Some(data) = vfs.read(&path).ok().flatten() else {
            return Ok(());
        };
        if let Some(sheet) = source_assets::vtf::sheet(&data)? {
            self.sheets.insert(material.to_owned(), sheet);
        }
        Ok(())
    }
}

/// A definition under its name in small letters, its children's and its material's written the
/// way they are looked up.
fn named(mut system: ParticleSystem) -> (String, ParticleSystem) {
    for (child, _) in &mut system.children {
        child.make_ascii_lowercase();
    }
    system.name.make_ascii_lowercase();
    system.material = system.material.as_deref().map(material_name);
    (system.name.clone(), system)
}

/// The files a game's manifest names; "!" marks those it loads at once.
fn manifest(vfs: &Vfs) -> Vec<String> {
    let text = vfs.read(MANIFEST).ok().flatten().unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let quoted = text.split('"').filter(|s| s.ends_with(".pcf"));
    quoted
        .map(|s| s.trim_start_matches('!').to_owned())
        .collect()
}

/// Loads the systems the game's code plays and those named in `placed` (a map's own), with
/// their materials' sheets. The other files are only read for a map that places a system.
pub fn load(vfs: &Vfs, placed: &BTreeSet<String>) -> (Library, Vec<String>) {
    let mut library = Library {
        placed: !placed.is_empty(),
        ..Default::default()
    };
    let mut errors = Vec::new();
    for (file, played) in FILES {
        match read(vfs, file) {
            Ok(systems) => library.take(systems, played),
            Err(e) => errors.push(e),
        }
    }
    let missing = |library: &Library| -> Vec<String> {
        let systems = placed.iter().filter(|s| !library.systems.contains_key(*s));
        systems.cloned().collect()
    };
    if !missing(&library).is_empty() {
        let mut all = BTreeMap::new();
        for file in manifest(vfs) {
            match read(vfs, &file) {
                Ok(systems) => all.extend(systems.into_iter().map(named)),
                Err(e) => errors.push(e),
            }
        }
        let wanted = missing(&library).into_iter();
        library.keep(&mut all, wanted);
        for name in missing(&library) {
            errors.push(format!("particle system {name}: not in {MANIFEST}"));
        }
    }
    for material in library.materials() {
        if let Err(e) = library.read_material(vfs, &material) {
            errors.push(format!("{material}: {e:#}"));
        }
    }
    (library, errors)
}

fn read(vfs: &Vfs, file: &str) -> Result<Vec<ParticleSystem>, String> {
    let data = vfs.read(file).ok().flatten();
    let data = data.ok_or_else(|| format!("{file}: missing"))?;
    particle_systems(&data).map_err(|e| format!("{file}: {e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an owned installed Half-Life 2 copy"]
    fn owned_only_sprite_cards_are_overbright() {
        let game = source_assets::install::discover().unwrap();
        let vfs = Vfs::mount_game(&game, "ep2").unwrap();
        let mut library = Library::default();
        // Both say a factor: 15 to Sprite, 0.5 to SpriteCard.
        for (material, factor) in [
            ("particle/bendibeam_nofog", 1.),
            ("particle/particle_glow_07", 0.5),
        ] {
            library.read_material(&vfs, material).unwrap();
            assert_eq!(library.overbright(material), factor, "{material}");
        }
    }
}
