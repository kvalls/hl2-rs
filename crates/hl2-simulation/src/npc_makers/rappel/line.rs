//! The line somebody ropes down on: taut while he slides (Source SDK `ai_behavior_rappel.cpp`,
//! CreateZipline's CBeam), then coming down after him (CutZipline's CRopeAnchor, which holds a
//! CRopeKeyframe of five points by its upper end).

use crate::entities::Scene;
use crate::projectile_visuals::Quad;
use glam::Vec3;
use modkit_core::World;

pub const MATERIAL: &str = "cable/cable";
/// Where it runs through his harness.
const HARNESS: &str = "zipline";
/// The beam is tied this far above where he hung; it and the rope are so wide.
const TIED_ABOVE: f32 = 80.;
const TAUT_WIDTH: f32 = 0.3;
const LOOSE_WIDTH: f32 = 1.;
/// SetColor of the beam; the rope has the color of its material.
const TAUT: u8 = 150;
const LOOSE: u8 = 255;
/// CRopeAnchor: it lets go 0.2 s after he is down, and is removed 3 s later.
const LETS_GO: f64 = 0.2;
const REMOVED: f64 = 3.2;
/// The anchor falls with sv_gravity and drifts up to 30 units a second; the rope below it hangs
/// under the client's own ROPE_GRAVITY.
const GRAVITY: f32 = 600.;
const DRIFT: f32 = 30.;
const ROPE_GRAVITY: f32 = 1500.;
const POINTS: usize = 5;

/// A line whose man is down, or dead.
#[derive(Clone, Debug)]
pub(in crate::npc_makers) struct Dropped {
    since: f64,
    floor: f32,
    spacing: f32,
    drift: Vec3,
    /// From the anchor down: where each point is, and where it was a tick ago.
    points: [(Vec3, Vec3); POINTS],
}

impl Dropped {
    /// CutZipline: as long as he slid, hanging straight down from where he had hung.
    pub(super) fn new(id: usize, anchor: Vec3, feet: Vec3, time: f64) -> Self {
        let spacing = (anchor.z - feet.z).abs() / (POINTS - 1) as f32;
        let roll = |salt: u64| (crate::fire::roll(id, time, salt) * 2. - 1.) * DRIFT;
        Self {
            since: time,
            floor: feet.z + LOOSE_WIDTH * 0.5,
            spacing,
            drift: Vec3::new(roll(7), roll(8), 0.),
            points: std::array::from_fn(|i| {
                let at = anchor - Vec3::Z * spacing * i as f32;
                (at, at)
            }),
        }
    }

    /// One tick; false once it is removed.
    pub(super) fn fall(&mut self, time: f64, dt: f32) -> bool {
        if time - self.since >= LETS_GO {
            self.drift.z -= GRAVITY * dt;
            self.points[0].0 += self.drift * dt;
        }
        for i in 1..POINTS {
            let (at, before) = self.points[i];
            let next = at + (at - before) * 0.98 - Vec3::Z * ROPE_GRAVITY * dt * dt;
            // No point is farther from the one above it than the rope is long between them.
            let above = self.points[i - 1].0;
            let next = above + (next - above).clamp_length_max(self.spacing);
            self.points[i] = (next, at);
        }
        for (at, _) in &mut self.points {
            at.z = at.z.max(self.floor);
        }
        time - self.since < REMOVED
    }

    pub(super) fn quads(&self, eye: Vec3, out: &mut Vec<Quad>) {
        for pair in self.points.windows(2) {
            out.extend(strip(pair[0].0, pair[1].0, LOOSE_WIDTH, LOOSE, eye));
        }
    }
}

/// The taut line of `id`, who hung with his feet at `anchor`.
pub(super) fn taut(
    scene: &Scene,
    world: &World,
    id: usize,
    anchor: Vec3,
    eye: Vec3,
) -> Option<Quad> {
    let harness = scene.attachment_frames(world, id, &[HARNESS])[0]?;
    let top = anchor + Vec3::Z * TIED_ABOVE;
    strip(top, harness.w_axis.truncate(), TAUT_WIDTH, TAUT, eye)
}

/// A strip from `a` to `b` that shows its width to the eye.
fn strip(a: Vec3, b: Vec3, width: f32, gray: u8, eye: Vec3) -> Option<Quad> {
    let along = b - a;
    let side = along.cross(a - eye).normalize_or_zero() * width * 0.5;
    if side == Vec3::ZERO {
        return None;
    }
    let v = along.length() * 0.01;
    Some(Quad {
        material: MATERIAL.into(),
        positions: [a - side, a + side, b + side, b - side],
        color: [gray, gray, gray, 255],
        uv: [[0., 0.], [1., 0.], [1., v], [0., v]],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_hangs_then_comes_down_after_him_and_is_removed() {
        let (anchor, feet) = (Vec3::new(0., 0., 500.), Vec3::ZERO);
        let mut line = Dropped::new(3, anchor, feet, 10.);
        let step = |line: &mut Dropped, until: f64, from: f64| {
            let ticks = ((until - from) / 0.015).round() as usize;
            (1..=ticks).all(|i| line.fall(10. + from + i as f64 * 0.015, 0.015))
        };
        assert!(step(&mut line, 0.18, 0.));
        assert_eq!(line.points[0].0, anchor, "it still hangs");
        assert!((line.points[4].0.z - 0.5).abs() < 1e-3);
        assert!(step(&mut line, 1.2, 0.18));
        // Half of 600 a second squared, for a second: some 300 units down.
        assert!(
            (150. ..260.).contains(&line.points[0].0.z),
            "{:?}",
            line.points[0]
        );
        assert!(step(&mut line, 3.1, 1.2));
        assert!(line.points.iter().all(|(at, _)| at.z < 1. && at.z > 0.));
        let ends = line.points[0].0.distance(line.points[4].0);
        assert!(ends <= 500., "{ends}");
        let eye = Vec3::new(300., 0., 64.);
        let mut quads = Vec::new();
        line.quads(eye, &mut quads);
        assert!(!quads.is_empty() && quads.iter().all(|q| q.material == MATERIAL));
        assert!(!step(&mut line, 3.4, 3.1), "it is gone");
    }

    #[test]
    fn the_taut_line_is_three_tenths_of_a_unit_wide_and_faces_the_eye() {
        let eye = Vec3::new(300., 0., 64.);
        let quad = strip(Vec3::Z * 580., Vec3::Z * 60., TAUT_WIDTH, TAUT, eye).unwrap();
        let across = quad.positions[1] - quad.positions[0];
        assert!((across.length() - 0.3).abs() < 1e-3);
        assert!(across.normalize().dot(Vec3::X).abs() < 1e-3);
        assert_eq!(quad.color, [150, 150, 150, 255]);
        assert!(strip(Vec3::Z, Vec3::Z, 1., 255, eye).is_none());
    }
}
