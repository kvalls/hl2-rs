//! Env-headcrabcanister visuals: the flight sprite trail (CSpriteTrail over
//! `sprites/smoke`, points fed in world coordinates with the skybox segment
//! pre-converted by the caller) and landed-smoke puffs (SmokeTrail at the
//! `smoke` attachment, drawn with the rocket puffs next frame).
use super::{ProjectileVisuals, Puff};
use glam::Vec3;

impl ProjectileVisuals {
    /// Canister visuals after `frame`: flight trails per flying canister and
    /// landed-smoke puffs for smoking canisters.
    pub fn frame_canisters(
        &mut self,
        flights: &[(usize, Vec3)],
        smokes: &[(usize, Vec3, Vec3)],
        eye: Vec3,
        time: f64,
        paused: bool,
    ) {
        self.canister_points
            .retain(|id, _| flights.iter().any(|(f, _)| f == id));
        for (id, position) in flights {
            let points = self.canister_points.entry(*id).or_default();
            if points
                .back()
                .is_none_or(|&(_, last)| last.distance_squared(*position) > 4.)
            {
                points.push_back((time, *position));
            }
            while points.front().is_some_and(|&(at, _)| time - at > 3.) {
                points.pop_front();
            }
            let owned: Vec<(f64, Vec3)> = points.iter().copied().collect();
            self.sprite_trail(
                "sprites/smoke",
                [224, 224, 255],
                &owned,
                eye,
                time,
                (3., 32., 200., 0.002),
            );
        }
        self.smoke_next
            .retain(|id, _| smokes.iter().any(|(s, _, _)| s == id));
        if paused {
            return;
        }
        for (id, position, forward) in smokes {
            let due = {
                let next = self.smoke_next.entry(*id).or_insert(time);
                let mut count = 0;
                while time >= *next && count < 8 {
                    *next += 0.125;
                    count += 1;
                }
                count
            };
            for _ in 0..due {
                let puff = {
                    let mut r = || self.random();
                    Puff {
                        born: time,
                        life: 2.,
                        position: *position
                            + Vec3::new(r() * 2. - 1., r() * 2. - 1., r() * 2. - 1.) * 8.,
                        velocity: *forward * (32. + 32. * r())
                            + Vec3::new(r() * 8., r() * 8., r() * 8.),
                        sizes: (32. * (0.75 + 0.5 * r()), 64. * (1. + 0.25 * r())),
                        alpha: (0.35 * (0.75 + 0.5 * r())).clamp(0., 1.),
                        color: (0.7 * 255.) as u8,
                        roll: r() * std::f32::consts::TAU,
                        roll_delta: (r() * 2. - 1.) * 8.,
                        material: usize::from(r() >= 0.5),
                    }
                };
                if self.puffs.len() < 2048 {
                    self.puffs.push(puff);
                }
            }
        }
    }
}
