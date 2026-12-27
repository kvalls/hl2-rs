//! Glass bursts share the bounded impact particle pool and the map's sprite batches.
use super::{Kind, Motion, Particle, Particles, Random, MAX_PARTICLES};
use crate::breakable_surf::{BreakableSurfs, Event};
use glam::Vec3;

pub const MATERIALS: [&str; 2] = ["effects/fleck_glass1", "effects/fleck_glass2"];

impl Particles {
    pub fn glass_bursts(&mut self, windows: &BreakableSurfs) {
        if windows.serial == self.glass_serial {
            return;
        }
        for (serial, at, event) in &windows.breaks {
            if *serial <= self.glass_serial {
                continue;
            }
            let (id, corner, force) = match event {
                Event::Shatter {
                    id,
                    position,
                    force,
                    ..
                } => (*id, *position, *force),
                Event::Drop { id, position, .. } => (*id, *position, Vec3::ZERO),
                _ => continue,
            };
            let Some(grid) = windows.get(id).and_then(|w| w.grid.as_ref()) else {
                continue;
            };
            let mut rng = Random(serial.wrapping_mul(0x9e3779b97f4a7c15) ^ at.to_bits());
            let size = if force.length_squared() >= 3000. * 3000. {
                7.
            } else {
                4.
            };
            let center = corner
                + (grid.width_dir * grid.panel_width + grid.height_dir * grid.panel_height) * 0.5;
            for x in 0..(grid.panel_width / size) as usize {
                for y in 0..(grid.panel_height / size) as usize {
                    if self.particles.len() >= MAX_PARTICLES {
                        self.diagnostics.capacity_rejections += 1;
                        self.glass_serial = windows.serial;
                        return;
                    }
                    let material = MATERIALS[rng.int(0, 1) as usize];
                    let mut shard = Particle::at(
                        Kind::Debris,
                        material,
                        (*serial, *at, center),
                        rng.float(2., 5.),
                    );
                    shard.position = corner
                        + size
                            * ((x as f32 + 0.5) * grid.width_dir
                                + (y as f32 + 0.5) * grid.height_dir);
                    let velocity = if rng.int(0, 3) == 0 {
                        Vec3::ZERO
                    } else {
                        force * (40. / shard.position.distance_squared(center).max(40.))
                    };
                    shard.velocity = velocity + rng.vector(-25., 25.);
                    shard.sizes = [size * rng.float(0.5, 1.5); 2];
                    shard.roll_rate = rng.float(-400., 400.);
                    shard.motion = Motion::Trail {
                        gravity: 500.,
                        drag: 0.,
                        bounce: 0.3,
                        collide: true,
                    };
                    self.add(shard);
                }
            }
        }
        self.glass_serial = windows.serial;
    }
}
