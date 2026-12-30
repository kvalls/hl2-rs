//! The glow at the start of a lamp's or scanner's beam: a kRenderGlow sprite, drawn through walls
//! and dimmed by how much of its pixel-visibility proxy lies on the screen and in the open (Source
//! SDK client/view_beams.cpp DrawBeamWithHalo, c_pixel_visibility.cpp). A lamp beyond the edge of
//! the screen has none; without that the corridor behind Barney's door in d1_trainstation_01 was
//! full of haze under its lamp.
use super::{ProjectileVisuals, GLOW_SUFFIX};
use crate::ai::scanner::spotlight::HALO_SPRITE;
use crate::env_lightglow::{Coverage, Sight, Visibility};
use glam::Vec3;
use std::collections::BTreeMap;

/// How brightly the glows of entities shine, one each. Who shows none for a frame is forgotten.
#[derive(Default)]
pub(super) struct Seen(BTreeMap<usize, (Visibility, bool)>);

impl Seen {
    /// The share of the glow at `at` that shows this frame, by its square proxy's radius, the
    /// seconds since the last frame and whether to look again.
    pub(super) fn of<T: Into<Coverage>>(
        &mut self,
        entity: usize,
        (at, proxy): (Vec3, f32),
        (elapsed, refresh): (f32, bool),
        open: impl Fn(Vec3, f32, f32) -> T,
    ) -> f32 {
        let (seen, shown) = self.0.entry(entity).or_default();
        *shown = true;
        seen.prepare(1);
        let mut sight = Sight {
            seen,
            elapsed,
            refresh,
            open,
        };
        sight.of(0, at, proxy, 1.)
    }

    pub(super) fn end_frame(&mut self) {
        self.0.retain(|_, (_, shown)| std::mem::take(shown));
    }
}

impl ProjectileVisuals {
    /// The halos of this frame's beams, seen from `eye`.
    pub fn halos<T: Into<Coverage>>(
        &mut self,
        (eye, right, up): (Vec3, Vec3, Vec3),
        frame: (f32, bool),
        open: impl Fn(Vec3, f32, f32) -> T,
    ) {
        let halos = self.beams.iter().filter_map(|beam| beam.halo(eye));
        for halo in halos.collect::<Vec<_>>() {
            let proxy = (halo.at, halo.proxy);
            let seen = self.halos_seen.of(halo.entity, proxy, frame, &open);
            if seen <= 0. {
                continue;
            }
            let before = self.quads.len();
            let brightness = halo.brightness * seen;
            self.quad(HALO_SPRITE, halo.at, (right, up), halo.size, 0., brightness);
            if let Some(quad) = self.quads.get_mut(before) {
                quad.material.push_str(GLOW_SUFFIX);
                for (channel, tint) in quad.color.iter_mut().zip(halo.color) {
                    *channel = (u16::from(*channel) * u16::from(tint) / 255) as u8;
                }
            }
        }
        self.halos_seen.end_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::scanner::spotlight::Beam;

    /// A lamp's halo is as bright as the part of its proxy that is on the screen and in the open.
    #[test]
    fn a_halo_goes_with_its_lamp_off_the_screen() {
        let mut visuals = crate::projectile_visuals::eyes::tests::with_sprites(&[HALO_SPRITE]);
        visuals.beams.push(Beam {
            entity: 4,
            start: Vec3::new(50., 0., 30.),
            end: Vec3::new(50., 0., -30.),
            width: 32.,
            end_width: 32.,
            color: [200, 100, 50],
            intensity: 64.,
            halo_size: 60.,
            halo_hdr: 1.,
        });
        let mut shade = |frame, open, on_screen| {
            visuals.quads.clear();
            let axes = (Vec3::ZERO, -Vec3::Y, Vec3::Z);
            visuals.halos(axes, frame, |at, radius, aspect| {
                assert_eq!((at, radius, aspect), (Vec3::new(50., 0., 30.), 8., 1.));
                Coverage { open, on_screen }
            });
            visuals.quads.first().map(|quad| quad.color)
        };
        assert_eq!(shade((1., true), 1., 1.), Some([200, 100, 50, 255]));
        // The edge of the screen cuts it at once; what covers it does so within 0.0625 s.
        assert_eq!(shade((0., true), 1., 0.5), Some([100, 50, 25, 255]));
        assert_eq!(shade((0., true), 1., 0.), None);
        assert_eq!(shade((0.03125, true), 0., 1.), Some([100, 50, 25, 255]));
        assert_eq!(shade((1., true), 0., 1.), None);
    }
}
