//! What the effects of a map need, read before the map is installed.
use super::{gib_models, model_reading, read_effect_model_lod, sprite_modes, sun_depth};
use hl2_simulation::{
    map_effects::{path_effects, scripted_effects::ScriptedEffects, smoke_volume},
    projectile_visuals::ProjectileVisuals,
};
use modkit_core::Surface;
use source_assets::vpk::Vfs;
use std::collections::BTreeMap;

pub struct PreparedEffects {
    pub(crate) sun_depth: sun_depth::Depth,
    pub sprites: ProjectileVisuals,
    pub scripted: ScriptedEffects,
    /// Rendered projectile and gib models (SMG grenade, frag grenade, the map's
    /// breakable-prop gibs) by model path.
    pub models: BTreeMap<String, Vec<Surface>>,
    pub(super) model_errors: Vec<String>,
    pub(super) map_sprites: sprite_modes::MapSprites,
}

impl PreparedEffects {
    pub fn empty() -> Self {
        let mut sprites = ProjectileVisuals::new(&Vfs::default());
        sprites.errors.clear();
        Self {
            sprites,
            scripted: Default::default(),
            models: BTreeMap::new(),
            model_errors: Vec::new(),
            sun_depth: Default::default(),
            map_sprites: Default::default(),
        }
    }

    #[allow(dead_code)]
    pub fn load(vfs: &Vfs, world: &modkit_core::World) -> Self {
        Self::load_with_lod(vfs, world, 0)
    }

    pub fn load_with_lod(vfs: &Vfs, world: &modkit_core::World, root_lod: usize) -> Self {
        let all: std::collections::BTreeSet<String> = hl2_simulation::gameplay::IMPLEMENTED
            .into_iter()
            .map(str::to_owned)
            .collect();
        Self::load_with_lod_for_weapons(vfs, world, root_lod, &all)
    }

    /// Loads only the projectile models required by `precached_weapons` (plus Combine soldier
    /// frag grenades when present), alongside the map's breakable-prop gibs.
    pub fn load_with_lod_for_weapons(
        vfs: &Vfs,
        world: &modkit_core::World,
        root_lod: usize,
        precached_weapons: &std::collections::BTreeSet<String>,
    ) -> Self {
        let mut model_errors = Vec::new();
        let mut loaded = BTreeMap::new();
        let gibs = gib_models(world);
        // npc_launcher missiles (their MissileModel keyvalues).
        let launcher_models = hl2_simulation::launchers::missile_models(world);
        let npc_shells = hl2_simulation::npc_weapons::required_npc_weapons(
            world,
            &std::collections::BTreeSet::new(),
        );
        let fixed = precached_weapons
            .iter()
            .flat_map(|c| {
                hl2_simulation::gameplay::projectile_models(c)
                    .iter()
                    .copied()
            })
            .chain(
                npc_shells
                    .iter()
                    .filter_map(|c| hl2_simulation::shells::npc_weapon_shell(c).map(|k| k.model())),
            )
            .chain(hl2_simulation::gameplay::thrown_models(world))
            .chain(launcher_models.iter().map(String::as_str))
            .map(|path| (path.to_string(), 0));
        for (path, skin) in fixed.chain(gibs) {
            let key = hl2_simulation::gibs::render_key(&path, skin);
            if loaded.contains_key(&key) {
                continue;
            }
            match read_effect_model_lod(vfs, &path, skin, root_lod) {
                Ok(surfaces) => {
                    loaded.insert(key, surfaces);
                }
                Err(e) => model_errors.push(format!("{key}: {e:#}")),
            }
        }
        if world
            .entities
            .iter()
            .any(|e| e.class() == "func_breakable_surf")
        {
            model_reading::load_panes(vfs, root_lod, &mut loaded, &mut model_errors);
        }
        let placed = hl2_simulation::placed_systems::names(world);
        let mut sprites = ProjectileVisuals::for_map(vfs, &placed);
        let map_sprites = sprite_modes::load_map_sprites(vfs, world, &mut sprites);
        for name in smoke_volume::materials(world) {
            sprites.add_sprite(vfs, &name);
        }
        let scripted = ScriptedEffects::load(vfs, world, &mut model_errors);
        let scripts = scripted.materials().into_iter().map(str::to_owned);
        for name in path_effects::materials(world).into_iter().chain(scripts) {
            sprites.add_animated_sprite(vfs, &name);
        }
        Self {
            sprites,
            scripted,
            models: loaded,
            model_errors,
            sun_depth: Default::default(),
            map_sprites,
        }
    }
}
