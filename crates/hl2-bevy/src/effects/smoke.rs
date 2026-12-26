//! The smoke of `func_smokevolume`, the trails of `env_effectscript` and the glow of the
//! Citadel's energy cores: quads of their own, drawn after the frame's other sprites and kept from
//! frame to frame, as a map with smoke has hundreds of them.
use super::quads::QuadLayer;
use crate::{gameplay::Gameplay, simulation::Simulation};
use glam::Vec3;
use hl2_simulation::map_effects::{
    Corner, View,
    scripted_effects::ScriptedEffects,
    smoke_volume::{Eye, Sheet, SmokeVolumes},
};
use hl2_simulation::projectile_visuals::{ProjectileVisuals, Quad};

#[derive(Default)]
pub(super) struct Smoke {
    /// The map's volumes, from its first frame on.
    volumes: Option<SmokeVolumes>,
    pub(super) scripted: ScriptedEffects,
    pub(super) quads: Quads,
    pub(super) layer: QuadLayer,
}

/// This frame's quads, in the places (and the names' memory) of the last one's.
#[derive(Default)]
pub(super) struct Quads {
    all: Vec<Quad>,
    used: usize,
}

impl Quads {
    pub(super) fn shown(&self) -> &[Quad] {
        &self.all[..self.used]
    }
    /// One quad a corner's alpha apart from end to end shows their mean.
    fn put(&mut self, material: &str, corners: &[Corner; 4]) {
        let [r, g, b, near] = corners[0].color;
        let alpha = (u16::from(near) + u16::from(corners[2].color[3])) / 2;
        let positions = corners.map(|c| c.position);
        let (color, uv) = ([r, g, b, alpha as u8], corners.map(|c| c.uv));
        if let Some(quad) = self.all.get_mut(self.used) {
            quad.material.clear();
            quad.material.push_str(material);
            (quad.positions, quad.color, quad.uv) = (positions, color, uv);
        } else {
            self.all.push(Quad {
                material: material.to_owned(),
                positions,
                color,
                uv,
            });
        }
        self.used += 1;
    }
    fn put_all(&mut self, material: &str, corners: &[Corner]) {
        for quad in corners.as_chunks::<4>().0 {
            self.put(material, quad);
        }
    }
}

impl Smoke {
    pub(super) fn new(scripted: ScriptedEffects) -> Self {
        Self {
            scripted,
            ..Default::default()
        }
    }

    /// Moves the smoke on and gathers what `view` sees of it.
    pub(super) fn gather(
        &mut self,
        (game, sim): (&Gameplay, &Simulation),
        source: &ProjectileVisuals,
        view: View,
        visible: impl Fn(Vec3) -> bool,
    ) {
        let (scene, world) = (&game.scene, &game.world);
        self.quads.used = 0;
        let volumes = (self.volumes).get_or_insert_with(|| SmokeVolumes::new(scene, world));
        volumes.update(scene, world, &sim.physics);
        let eye = Eye {
            position: view.eye,
            forward: view.up.cross(view.right),
            right: view.right,
            up: view.up,
        };
        for (_, material, sheets) in volumes.draws(scene, eye) {
            for corners in sheets.iter().map(Sheet::corners) {
                self.quads.put(material, &corners);
            }
        }
        for ((_, material), corners) in self.scripted.trails(eye) {
            let look = source.sprites.get(material).map(|sprite| sprite.look);
            let picture = look.unwrap_or_default().frame(material, scene.time);
            self.quads.put_all(&picture, &corners);
        }
        for ((_, material), corners) in scene.map_effects.cores.sprites(view, visible) {
            self.quads.put_all(material, &corners);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quads_of_the_last_frame_are_used_again() {
        let corner = |alpha| Corner {
            position: Vec3::ZERO,
            uv: [0.; 2],
            color: [9, 8, 7, alpha],
        };
        let mut quads = Quads::default();
        let ribbon = [corner(200), corner(200), corner(100), corner(100)];
        quads.put_all("a", &[ribbon, ribbon].concat());
        assert_eq!(quads.shown().len(), 2);
        assert_eq!(quads.shown()[0].color, [9, 8, 7, 150]);
        let place = quads.all.as_ptr();
        quads.used = 0;
        quads.put("b", &[corner(20); 4]);
        assert_eq!(quads.shown().len(), 1);
        let shown = &quads.shown()[0];
        assert_eq!((shown.material.as_str(), shown.color[3]), ("b", 20));
        assert_eq!(quads.all.as_ptr(), place);
    }
}
