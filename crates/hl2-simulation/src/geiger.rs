//! Geiger counter radiation proximity (`CTriggerHurt::RadiationThink`,
//! `CBasePlayer::UpdateGeigerCounter`, and client `CHudGeiger`).
use crate::{player_damage::DMG_RADIATION, sounds::SoundRequest};
use modkit_core::World;

/// Soundscript cues emitted by `CHudGeiger::Paint`.
pub const SOUNDS: &[&str] = &["Geiger.BeepLow", "Geiger.BeepHigh"];

const GEIGER_DELAY: f64 = 0.25;
const SOUND_TEST_INTERVAL: f64 = 0.06;
const OUT_OF_RANGE: f32 = 1000.;

/// Server-side range tracking (`m_flgeigerRange`) and client-side click evaluation
/// (`m_iGeigerRange` / `CHudGeiger::Paint`).
#[derive(Clone, Debug)]
pub struct Geiger {
    min_range: f32,
    notified: bool,
    next_update: f64,
    client_range: i32,
    last_sound_test: f64,
    rng: u64,
}

impl Default for Geiger {
    fn default() -> Self {
        Self {
            min_range: OUT_OF_RANGE,
            notified: false,
            next_update: 0.,
            client_range: 0,
            last_sound_test: -9999.,
            rng: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

impl Geiger {
    fn next_rand_127(&mut self) -> u8 {
        self.rng = self
            .rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.rng >> 32) & 0x7f) as u8
    }

    /// `CBasePlayer::NotifyNearbyRadiationSource`: records the closest active radiation source
    /// (`CalcDistanceFromPoint * 3.0`).
    pub fn notify(&mut self, scaled_range: f32) {
        if !scaled_range.is_finite() {
            return;
        }
        let clamped = scaled_range.max(0.);
        if clamped < self.min_range {
            self.min_range = clamped;
        }
        if clamped < OUT_OF_RANGE {
            self.notified = true;
        }
    }

    /// Quantized client range (`m_iGeigerRange = byte << 2`, `0` or `>= 1000` when silent).
    pub fn range(&self) -> i32 {
        self.client_range
    }

    /// `CBasePlayer::UpdateGeigerCounter`: quantizes the nearest source every `0.25` s.
    pub fn update_range(&mut self, time: f64) {
        if !time.is_finite() {
            return;
        }
        if time < self.next_update {
            if self.next_update - time > GEIGER_DELAY {
                self.next_update = time;
            } else {
                return;
            }
        }
        self.next_update = time + GEIGER_DELAY;
        let byte = if self.notified && self.min_range < OUT_OF_RANGE {
            // Keep standing inside a trigger active (`1 * 4 = 4`) rather than matching `0` sentinel.
            ((self.min_range / 4.).floor() as i32).clamp(1, 255) as u8
        } else {
            250
        };
        self.client_range = i32::from(byte) * 4;
        self.min_range = OUT_OF_RANGE;
        self.notified = false;
    }

    /// Client `CHudGeiger::Paint` piecewise probability (`pct` of `128`), base volume, and
    /// `Geiger.BeepHigh` vs `Geiger.BeepLow` selection.
    pub fn classify(range: i32) -> Option<(u8, f32, bool)> {
        if range <= 0 || range >= 1000 || range > 800 {
            return None;
        }
        Some(if range > 600 {
            (2, 0.2, false)
        } else if range > 500 {
            (4, 0.25, false)
        } else if range > 400 {
            (8, 0.3, true)
        } else if range > 300 {
            (8, 0.35, true)
        } else if range > 200 {
            (28, 0.39, true)
        } else if range > 150 {
            (40, 0.40, true)
        } else if range > 100 {
            (60, 0.425, true)
        } else if range > 75 {
            (80, 0.45, true)
        } else if range > 50 {
            (90, 0.475, false)
        } else {
            (95, 0.5, false)
        })
    }

    /// `CHudGeiger::ShouldDraw` + `CHudGeiger::Paint`: every `>= 0.06` s while wearing the suit
    /// and alive, rolls click probability and pushes `"Geiger.BeepLow"` or `"Geiger.BeepHigh"`.
    pub fn tick_clicks(
        &mut self,
        suit: bool,
        alive: bool,
        time: f64,
        sounds: &mut Vec<SoundRequest>,
    ) {
        if !suit || !alive || !time.is_finite() {
            return;
        }
        if time < self.last_sound_test {
            self.last_sound_test = -9999.;
        }
        if time - self.last_sound_test < SOUND_TEST_INTERVAL {
            return;
        }
        self.last_sound_test = time;
        let Some((pct, base_vol, high)) = Self::classify(self.client_range) else {
            return;
        };
        let vol_rand = self.next_rand_127();
        let click_rand = self.next_rand_127();
        let volume = (base_vol * f32::from(vol_rand) / 255.) + 0.25;
        if click_rand < pct {
            let cue = if high {
                "Geiger.BeepHigh"
            } else {
                "Geiger.BeepLow"
            };
            sounds.push(SoundRequest {
                volume: Some(volume),
                ..cue.into()
            });
        }
    }
}

/// Returns `true` when any entity on `world` is a `trigger_hurt` carrying `DMG_RADIATION`.
pub fn has_radiation_trigger(world: &World) -> bool {
    world.entities.iter().any(|e| {
        e.class() == "trigger_hurt"
            && e.get("damagetype")
                .and_then(|v| v.trim().parse::<f32>().ok())
                .is_some_and(|v| (v as u32) & DMG_RADIATION != 0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::Scene;
    use glam::Vec3;
    use modkit_core::{BrushModel, Entity};

    #[test]
    fn classify_matches_sdk_geiger_thresholds() {
        assert_eq!(Geiger::classify(0), None);
        assert_eq!(Geiger::classify(801), None);
        assert_eq!(Geiger::classify(1000), None);
        assert_eq!(Geiger::classify(800), Some((2, 0.2, false)));
        assert_eq!(Geiger::classify(600), Some((4, 0.25, false)));
        assert_eq!(Geiger::classify(500), Some((8, 0.3, true)));
        assert_eq!(Geiger::classify(400), Some((8, 0.35, true)));
        assert_eq!(Geiger::classify(300), Some((28, 0.39, true)));
        assert_eq!(Geiger::classify(200), Some((40, 0.40, true)));
        assert_eq!(Geiger::classify(150), Some((60, 0.425, true)));
        assert_eq!(Geiger::classify(100), Some((80, 0.45, true)));
        assert_eq!(Geiger::classify(75), Some((90, 0.475, false)));
        assert_eq!(Geiger::classify(50), Some((95, 0.5, false)));
        assert_eq!(Geiger::classify(4), Some((95, 0.5, false)));
    }

    #[test]
    fn update_range_quantizes_clamps_inside_trigger_and_resets_when_clear() {
        let mut g = Geiger::default();
        g.notify(0.);
        g.update_range(0.0);
        assert_eq!(g.range(), 4, "zero distance inside trigger stays active");

        // Ignored before 0.25 s delay elapses.
        g.notify(240.);
        g.update_range(0.2);
        assert_eq!(g.range(), 4);

        g.update_range(0.25);
        assert_eq!(g.range(), 240);

        // No nearby sources leaves range silent (>= 1000) on the next update.
        g.update_range(0.5);
        assert_eq!(g.range(), 1000);
    }

    #[test]
    fn tick_clicks_requires_suit_and_clicks_faster_closer_to_radiation() {
        let mut g = Geiger::default();
        let mut sounds = Vec::new();

        // Without suit or when dead: silent.
        g.notify(30.);
        g.update_range(0.);
        g.tick_clicks(false, true, 1.0, &mut sounds);
        g.tick_clicks(true, false, 1.1, &mut sounds);
        assert!(sounds.is_empty());

        // High intensity vs low intensity click rates over 200 samples.
        let count_for = |range: f32| {
            let mut geiger = Geiger::default();
            let mut hits = Vec::new();
            for i in 0..200 {
                let t = f64::from(i) * 0.06;
                geiger.notify(range);
                geiger.update_range(t);
                geiger.tick_clicks(true, true, t, &mut hits);
            }
            hits
        };
        let far = count_for(650.);
        let near = count_for(40.);
        assert!(
            near.len() > far.len() * 5,
            "near={} must click much more often than far={}",
            near.len(),
            far.len()
        );
        assert!(near.iter().all(|s| {
            SOUNDS.contains(&s.name.as_str())
                && s.volume.is_some_and(|v| (0.25..=0.75).contains(&v))
        }));
    }

    #[test]
    fn scene_radiation_trigger_measures_obb_distance_and_honors_enable_and_kill() {
        let world = World {
            brush_models: vec![
                BrushModel {
                    id: 1,
                    mins: Vec3::new(-50., -50., -50.),
                    maxs: Vec3::new(50., 50., 50.),
                    ..Default::default()
                },
                BrushModel {
                    id: 2,
                    mins: Vec3::new(-50., -50., -50.),
                    maxs: Vec3::new(50., 50., 50.),
                    ..Default::default()
                },
            ],
            entities: vec![
                Entity {
                    properties: vec![
                        ("classname".into(), "trigger_hurt".into()),
                        ("targetname".into(), "rad".into()),
                        ("model".into(), "*1".into()),
                        ("damagetype".into(), DMG_RADIATION.to_string()),
                    ],
                },
                Entity {
                    properties: vec![
                        ("classname".into(), "trigger_hurt".into()),
                        ("model".into(), "*2".into()),
                        ("origin".into(), "200 0 0".into()),
                        ("damagetype".into(), "0".into()),
                    ],
                },
            ],
            ..Default::default()
        };
        assert!(has_radiation_trigger(&world));
        let mut scene = Scene::with_campaign(&world, crate::entities::MapLoad::Transition);
        // Player center is at feet + (0, 0, 36); place feet so center is at x=100 (dist=50 -> *3 = 150 -> quantized 148).
        scene.tick(&world, Vec3::new(100., 0., -36.), 0.25);
        assert_eq!(scene.geiger.range(), 148);

        // Non-radiation trigger is closer (dist=50 from x=150 vs x=100), must not affect geiger.
        scene.tick(&world, Vec3::new(150., 0., -36.), 0.25);
        // x=150 -> dist to *1 is 100 -> *3 = 300 -> quantized 300.
        assert_eq!(scene.geiger.range(), 300);

        // Disabling clears radiation detection.
        scene.send_named("rad", "Disable", "", 0.);
        scene.tick(&world, Vec3::new(100., 0., -36.), 0.25);
        scene.tick(&world, Vec3::new(100., 0., -36.), 0.25);
        assert_eq!(scene.geiger.range(), 1000);
    }
}
