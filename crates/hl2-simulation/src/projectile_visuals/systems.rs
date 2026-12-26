//! The particle systems (`pcf_runtime`) among the sprites: loading them with their materials, and
//! playing those of the frame.
use super::{load_sprite_sized, ProjectileVisuals};
use crate::pcf_runtime::{load, Playing, Views};
use glam::Vec3;
use source_assets::vpk::Vfs;
use std::collections::BTreeSet;

impl ProjectileVisuals {
    /// Loads the systems the game's code plays and those a map places, with their sprites.
    pub(super) fn load_systems(&mut self, vfs: &Vfs, placed: &BTreeSet<String>) {
        let (mut library, errors) = load(vfs, placed);
        if !errors.is_empty() {
            self.errors.insert("pcf".into(), errors.join("; "));
        }
        let ropes = library.rope_materials();
        for name in library.materials() {
            let value = |key: &str| vfs.material_value(&name, key).ok().flatten();
            let on = |key: &str| value(key).is_some_and(|v| v.trim() == "1");
            // Refract materials bend the picture behind them and have no texture of their own:
            // not drawn.
            if value("$refractamount").is_some() {
                self.pcf.diagnostics.not_drawn.insert(name);
                continue;
            }
            match load_sprite_sized(vfs, &name, 1024) {
                Ok(mut sprite) => {
                    // SpriteCard: $addself flames add (ONE, ONE_MINUS_SRC_ALPHA in
                    // spritecard_dx9; approximated as additive), $additive ones do,
                    // smoke alpha-blends.
                    let adds = on("$additive") || value("$addself").is_some();
                    sprite.kind = if adds { 3 } else { 2 };
                    sprite.no_fog = on("$nofog");
                    sprite.ignore_z = on("$ignorez");
                    sprite.repeat = ropes.contains(&name);
                    if sprite.repeat {
                        let height = f32::from(sprite.image.height);
                        library.heights.insert(name.clone(), height);
                    }
                    self.sprites.insert(name, sprite);
                }
                Err(error) => {
                    self.errors.insert(name, format!("{error:#}"));
                }
            }
        }
        self.pcf_library = library;
    }
    /// DispatchParticleEffect: a one-shot particle system at `origin`; `burning` runs it.
    pub fn dispatch(&mut self, system: &str, origin: Vec3) {
        self.pcf.dispatch(system, origin, &self.pcf_library);
    }
    /// The particle systems of this frame, one per key ([`crate::pcf_runtime::Runtime::play`]);
    /// then every effect advances by the scene time since the last frame (0 while
    /// paused) and its sprites join this frame's quads, those of the miniature sky apart from the
    /// world's. `light` is the light at a point (linear). Call after `frame`.
    pub fn play<'a>(
        &mut self,
        playing: impl Iterator<Item = Playing<'a>>,
        (views, light): (&Views, &dyn Fn(Vec3) -> Vec3),
        time: f64,
        paused: bool,
    ) {
        self.sky_quads.clear();
        self.pcf.play(playing, &self.pcf_library, light);
        let dt = if paused {
            0.
        } else {
            (time - self.pcf_time).clamp(0., 0.1) as f32
        };
        self.pcf_time = time;
        if dt > 0. {
            self.pcf.simulate(dt, &self.pcf_library, Some(views));
        }
        let known = |material: &str| self.sprites.contains_key(material);
        let quads = [&mut self.quads, &mut self.sky_quads];
        (self.pcf).draw_layers(views, &self.pcf_library, &known, quads);
    }
}
