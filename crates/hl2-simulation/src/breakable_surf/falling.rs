//! Loose window pieces use fly gravity until their first solid contact.
use super::{BreakableSurfs, Event};
use crate::physics::{Physics, ProjectileHull};
use glam::{Mat3, Quat, Vec3};

pub const MODEL: &str = "models/brokenglass_piece.mdl";
pub const BODIES: i32 = 3;

pub struct Piece {
    pub id: u64,
    pub position: Vec3,
    pub rotation: Quat,
    pub body: i32,
    window: usize,
    pane: (usize, usize),
    velocity: Vec3,
    spin: Vec3,
}

impl BreakableSurfs {
    pub(super) fn drop_piece(
        &mut self,
        window: usize,
        pane: (usize, usize),
        position: Vec3,
        at: f64,
    ) {
        let Some(grid) = self.get(window).and_then(|w| w.grid.as_ref()) else {
            return;
        };
        let rotation = Quat::from_mat3(&Mat3::from_cols(
            -grid.normal,
            -grid.width_dir,
            grid.height_dir,
        ));
        let sample = |axis| crate::fire::roll(window, at, self.serial * 4 + axis);
        let spin = (Vec3::new(sample(0), sample(1), sample(2)) * 2. - Vec3::ONE) * 120.;
        self.pieces.push(Piece {
            id: u64::MAX - self.serial,
            window,
            pane,
            position,
            rotation,
            body: ((sample(3) * BODIES as f32) as i32).min(BODIES - 1),
            velocity: Vec3::ZERO,
            spin,
        });
    }

    pub fn tick_pieces(&mut self, physics: &Physics, at: f64, dt: f32) {
        self.pieces.retain_mut(|piece| {
            let half_gravity = 300. * dt;
            piece.velocity.z -= half_gravity;
            let next = piece.position + piece.velocity * dt;
            piece.velocity.z -= half_gravity;
            if let Some(hit) = physics.projectile_sweep(
                piece.position,
                next,
                ProjectileHull::Box(Vec3::splat(0.5)),
                &[piece.window],
            ) {
                self.serial += 1;
                self.breaks.push((
                    self.serial,
                    at,
                    Event::Shatter {
                        id: piece.window,
                        pane: piece.pane,
                        position: hit.position,
                        force: piece.velocity,
                    },
                ));
                return false;
            }
            piece.position = next;
            piece.rotation = (piece.rotation * crate::physics::angles(piece.spin * dt)).normalize();
            // Out of the playable world, with no floor below this window.
            next.z >= -16384.
        });
    }
}
