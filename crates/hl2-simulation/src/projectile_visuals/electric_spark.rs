//! FX_ElectricSpark (Source SDK `game/client/fx_sparks.cpp`) at any magnitude and trail
//! length, and env_spark's bursts and `sprites/glow01` temp sprites.
use super::{ProjectileVisuals, Spark};
use crate::env_spark::{Burst, GLOW_MATERIAL};
use glam::Vec3;

/// te GlowSprite from CEnvSpark::SparkThink: 0.2 s, scale 1.5, brightness 25 of 255,
/// additive (TempSprite kRenderTransAdd).
const GLOW_LIFE: f64 = 0.2;
const GLOW_SCALE: f32 = 1.5;
const GLOW_BRIGHTNESS: f32 = 25. / 255.;

impl ProjectileVisuals {
    /// FX_ElectricSpark(pos, magnitude, trail, dir): magnitude² × RandomFloat(2, 4) big
    /// sparks (magnitude × 1-2 s, 64-300 u/s up-biased, gravity 800, dampen 0.3, width 2-5,
    /// length trail × 0.02-0.05), magnitude × RandomInt(16, 32) little ones (magnitude ×
    /// 0.1-0.2 s, 128-256 u/s, gravity 400, width 2-4, length trail × 0.02-0.03) and two
    /// 0.2 s yellowflare_noz caps sized by magnitude. A direction bends the big sparks by
    /// twice it and the little ones by it, then normalizes them.
    pub fn electric_spark(
        &mut self,
        position: Vec3,
        (magnitude, trail): (u32, u32),
        dir: Option<Vec3>,
        time: f64,
    ) {
        let (m, t) = (magnitude as f32, trail as f32);
        let bend = |d: Vec3, scale: f32| dir.map_or(d, |v| (d + v * scale).normalize_or_zero());
        let big = (m * m * self.range(2., 4.)) as usize;
        for _ in 0..big {
            let d = Vec3::new(
                self.range(-1., 1.),
                self.range(-1., 1.),
                self.range(0.5, 1.),
            );
            let speed = self.range(64., 300.);
            let spark = Spark {
                position,
                velocity: bend(d, 2.) * speed,
                life: 0.,
                die: m * self.range(1., 2.),
                width: self.range(2., 5.),
                length: t * self.range(0.02, 0.05),
                gravity: 800.,
                dampen: 0.3,
            };
            self.sparks.push(spark);
        }
        let little = magnitude as usize * (16 + (self.random() * 17.) as usize).min(32);
        for _ in 0..little {
            let d = Vec3::new(
                self.range(-1., 1.),
                self.range(-1., 1.),
                self.range(-1., 1.),
            );
            let speed = self.range(128., 256.);
            let spark = Spark {
                position,
                velocity: bend(d, 1.) * speed,
                life: 0.,
                die: m * self.range(0.1, 0.2),
                width: self.range(2., 4.),
                length: t * self.range(0.02, 0.03),
                gravity: 400.,
                // The second emitter's m_flVelocityDampen is never Setup (0).
                dampen: 0.,
            };
            self.sparks.push(spark);
        }
        let inner = m * (4 + (self.random() * 5.) as u32).min(8) as f32;
        let outer = m * (32 + (self.random() * 33.) as u32).min(64) as f32;
        let shade = (32 + (self.random() * 33.) as u32).min(64) as f32 / 255.;
        self.spark_glows.push((time, position, inner, 1.));
        self.spark_glows.push((time, position, outer, shade));
    }

    /// env_spark bursts newer than the last one drawn (the scene keeps them a moment).
    pub fn env_sparks(&mut self, bursts: &[Burst]) {
        if bursts.iter().all(|b| b.serial < self.env_spark_serial) && !bursts.is_empty() {
            self.env_spark_serial = 0; // A new map's scene numbers from 1 again.
        }
        let last = self.env_spark_serial;
        for burst in bursts.iter().filter(|b| b.serial > last) {
            let dir = Some(burst.direction);
            self.electric_spark(
                burst.position,
                (burst.magnitude, burst.trail),
                dir,
                burst.time,
            );
            if burst.glow {
                self.env_spark_glows.push((burst.time, burst.position));
            }
            self.env_spark_serial = burst.serial;
        }
    }

    pub(super) fn draw_env_spark_glows(&mut self, axes: (Vec3, Vec3), time: f64) {
        self.env_spark_glows.retain(|(at, _)| time - at < GLOW_LIFE);
        let Some(width) = self.sprites.get(GLOW_MATERIAL).map(|s| s.image.width) else {
            return;
        };
        let size = f32::from(width) * GLOW_SCALE * 0.5;
        for i in 0..self.env_spark_glows.len() {
            let position = self.env_spark_glows[i].1;
            self.quad(GLOW_MATERIAL, position, axes, size, 0., GLOW_BRIGHTNESS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn burst(serial: u64, magnitude: u32, glow: bool) -> Burst {
        Burst {
            serial,
            time: 0.,
            position: Vec3::ZERO,
            direction: Vec3::Z,
            magnitude,
            trail: 1,
            glow,
        }
    }

    #[test]
    fn magnitude_scales_the_spark_counts() {
        let mut one = ProjectileVisuals::empty();
        one.electric_spark(Vec3::ZERO, (1, 1), None, 0.);
        let mut three = ProjectileVisuals::empty();
        three.electric_spark(Vec3::ZERO, (3, 1), None, 0.);
        assert!((18..=36).contains(&one.sparks.len()));
        assert!(three.sparks.len() >= 3 * 16 + 9 * 2);
    }

    #[test]
    fn direction_bends_and_normalizes_the_sparks() {
        let mut visuals = ProjectileVisuals::empty();
        visuals.electric_spark(Vec3::ZERO, (1, 1), Some(Vec3::Z), 0.);
        assert!(visuals.sparks.iter().all(|s| s.velocity.length() <= 300.01));
    }

    #[test]
    fn env_sparks_draw_each_burst_once_and_reset_on_a_new_map() {
        let mut visuals = ProjectileVisuals::empty();
        visuals.env_sparks(&[burst(1, 1, true), burst(2, 1, false)]);
        let count = visuals.sparks.len();
        assert_eq!(visuals.env_spark_glows.len(), 1);
        visuals.env_sparks(&[burst(2, 1, false)]);
        assert_eq!(visuals.sparks.len(), count);
        visuals.env_sparks(&[burst(1, 1, false)]);
        assert!(
            visuals.sparks.len() > count,
            "serials restart after a map change"
        );
    }
}
