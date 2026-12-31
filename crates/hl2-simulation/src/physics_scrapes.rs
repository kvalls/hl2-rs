//! Continuous physics scraping sounds (`CCollisionEvent::Friction`, `UpdateFrictionSounds`,
//! and `PhysFrictionSound` in Source SDK `game/server/physics.cpp` and `game/shared/physics_shared.cpp`).

use crate::sounds::{entity_emitter, PatchOp, SoundRequest};
use glam::Vec3;
use std::collections::BTreeMap;

/// Maximum simultaneous physics friction sound patches (`m_current[4]` in `physics_collisionevent.h`).
pub const MAX_SLOTS: usize = 4;
/// Minimum Source friction energy (`kg * in^2 / s^2`, `PhysFrictionSound`).
pub const MIN_ENERGY: f32 = 75.;
/// `ENERGY_VOLUME_SCALE` from `game/shared/physics_shared.h`.
pub const ENERGY_VOLUME_SCALE: f32 = 1. / 15500.;
/// Quietest sustained scrape (`1.0 / 128.0` in `PhysFrictionSound`).
pub const MIN_VOLUME: f32 = 1. / 128.;
/// Minimum starting volume for a new scrape patch (`0.1` in `PhysFrictionSound`), the script's
/// volume counted in.
pub const START_MIN_VOLUME: f32 = 0.1;
/// Stop active scrapes after this many seconds without friction (`0.1` s in `UpdateFrictionSounds`).
pub const STOP_AFTER: f64 = 0.1;
/// Envelope ramp duration for scrape volume/pitch updates (`0.1` s in `PhysFrictionSound`).
pub const RAMP_SECONDS: f32 = 0.1;

/// One resolved sliding scrape candidate emitted by `Impacts::physics_friction_sounds`.
#[derive(Clone, Debug)]
pub struct ScrapeEvent {
    pub entity: usize,
    pub cue: String,
    pub origin: Vec3,
    pub energy: f32,
}

#[derive(Clone, Debug)]
struct ActiveScrape {
    entity: usize,
    cue: String,
    last_update: f64,
    last_volume: f32,
}

/// Evaluates `volume` in `[0, 1]` from friction `energy` (`(energy / 15500)^2`).
pub fn friction_volume(energy: f32) -> f32 {
    if energy < MIN_ENERGY {
        return 0.;
    }
    (energy * ENERGY_VOLUME_SCALE).powi(2).clamp(0., 1.)
}

/// What the sound script says about a scrape (`CSoundParameters`): its volume and the interval of
/// its pitch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrapeCue {
    pub volume: f32,
    pub pitch: (f32, f32),
}

impl Default for ScrapeCue {
    fn default() -> Self {
        Self {
            volume: 1.,
            pitch: (90., 110.),
        }
    }
}

impl ScrapeCue {
    /// How loud the patch plays for a friction of `volume`: `PhysFrictionSound` hands it the
    /// script's volume times that, and the patch multiplies by the script's volume once more
    /// (`CSoundPatch::m_flScriptVolume`).
    pub fn loudness(self, volume: f32) -> f32 {
        self.volume * self.volume * volume
    }

    /// The harder it scrapes, the higher.
    pub fn pitch(self, volume: f32) -> f32 {
        let (low, high) = self.pitch;
        low + (high - low) * volume.clamp(0., 1.)
    }

    /// `CSoundParameters::pitch`, which a scrape starts with: drawn from the interval there, its
    /// middle here.
    fn first_pitch(self) -> f32 {
        self.pitch(0.5)
    }
}

/// Tracks up to 4 active continuous entity scrape loops and drives `PatchOp` updates/shutdowns.
#[derive(Clone, Debug, Default)]
pub struct ScrapeTracker {
    slots: Vec<ActiveScrape>,
    /// The scripts of the map's scrapes by cue, in lower case; none until the host has read them.
    cues: Option<BTreeMap<String, ScrapeCue>>,
}

impl ScrapeTracker {
    pub fn knows_cues(&self) -> bool {
        self.cues.is_some()
    }

    /// The sound scripts of the map's scrapes.
    pub fn learn(&mut self, cues: impl IntoIterator<Item = (String, ScrapeCue)>) {
        let cues = cues.into_iter();
        self.cues = Some(
            cues.map(|(name, cue)| (name.to_ascii_lowercase(), cue))
                .collect(),
        );
    }

    fn cue(&self, name: &str) -> ScrapeCue {
        let cues = self.cues.as_ref();
        let known = cues.and_then(|cues| cues.get(&name.to_ascii_lowercase()));
        known.copied().unwrap_or_default()
    }

    /// Updates active scrape patches for this tick's friction events and expires idle/killed ones.
    pub fn update(
        &mut self,
        events: &[ScrapeEvent],
        alive: impl Fn(usize) -> bool,
        now: f64,
        out: &mut Vec<SoundRequest>,
    ) {
        let mut strongest: BTreeMap<usize, &ScrapeEvent> = BTreeMap::new();
        for event in events {
            let replace = strongest
                .get(&event.entity)
                .is_none_or(|prev| event.energy > prev.energy);
            if replace {
                strongest.insert(event.entity, event);
            }
        }
        for event in strongest.into_values() {
            let volume = friction_volume(event.energy);
            if volume <= MIN_VOLUME {
                continue;
            }
            self.apply_event(event, volume, now, out);
        }
        self.slots.retain(|slot| {
            let keep = alive(slot.entity) && slot.last_update + STOP_AFTER >= now;
            if !keep {
                out.push(SoundRequest::patch(
                    &slot.cue,
                    entity_emitter(slot.entity),
                    PatchOp::Destroy,
                ));
            }
            keep
        });
    }

    fn apply_event(
        &mut self,
        event: &ScrapeEvent,
        volume: f32,
        now: f64,
        out: &mut Vec<SoundRequest>,
    ) {
        let emitter = entity_emitter(event.entity);
        let cue = self.cue(&event.cue);
        if let Some(idx) = self.slots.iter().position(|s| s.entity == event.entity) {
            if self.slots[idx].cue == event.cue {
                self.slots[idx].last_update = now;
                if (volume - self.slots[idx].last_volume).abs() > 0.01 {
                    self.slots[idx].last_volume = volume;
                    out.push(SoundRequest::patch(
                        &event.cue,
                        emitter,
                        PatchOp::Volume {
                            volume: cue.loudness(volume),
                            seconds: RAMP_SECONDS,
                        },
                    ));
                    out.push(SoundRequest::patch(
                        &event.cue,
                        emitter,
                        PatchOp::Pitch {
                            pitch: cue.pitch(volume),
                            seconds: RAMP_SECONDS,
                        },
                    ));
                }
                return;
            }
            let old = self.slots.remove(idx);
            out.push(SoundRequest::patch(&old.cue, emitter, PatchOp::Destroy));
        }
        if self.slots.len() >= MAX_SLOTS || cue.volume * volume <= START_MIN_VOLUME {
            return;
        }
        let op = PatchOp::Play {
            volume: cue.loudness(volume),
            pitch: cue.first_pitch(),
        };
        out.push(SoundRequest {
            origin: Some(event.origin),
            ..SoundRequest::patch(&event.cue, emitter, op)
        });
        self.slots.push(ActiveScrape {
            entity: event.entity,
            cue: event.cue.clone(),
            last_update: now,
            last_volume: volume,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(entity: usize, cue: &str, energy: f32) -> ScrapeEvent {
        ScrapeEvent {
            entity,
            cue: cue.into(),
            origin: Vec3::ZERO,
            energy,
        }
    }

    #[test]
    fn enforces_start_threshold_updates_pitch_volume_and_caps_slots() {
        let mut tracker = ScrapeTracker::default();
        let mut out = Vec::new();
        // Low-energy scrape (volume ~0.04 <= 0.1) does not start a new patch.
        tracker.update(&[ev(0, "Wood.ScrapeRough", 3100.)], |_| true, 1.0, &mut out);
        assert!(out.is_empty());

        // Strong scrapes fill at most 4 slots.
        let five: Vec<_> = (0..5)
            .map(|id| ev(id, "Wood.ScrapeRough", 15500.))
            .collect();
        tracker.update(&five, |_| true, 1.0, &mut out);
        assert_eq!(out.len(), 4);
        assert!(out
            .iter()
            .all(|r| matches!(r.patch, Some(PatchOp::Play { .. }))));
        out.clear();

        // Quieting down modulates the running patch down toward threshold.
        tracker.update(
            &[ev(0, "Wood.ScrapeRough", 6200.)],
            |_| true,
            1.05,
            &mut out,
        );
        assert_eq!(out.len(), 2);
        assert!(matches!(out[0].patch, Some(PatchOp::Volume { .. })));
        assert!(matches!(out[1].patch, Some(PatchOp::Pitch { .. })));
        out.clear();

        // Cue switch destroys the old patch and starts the new one.
        tracker.update(
            &[ev(0, "Wood.ScrapeSmooth", 12000.)],
            |_| true,
            1.08,
            &mut out,
        );
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "Wood.ScrapeRough");
        assert!(matches!(out[0].patch, Some(PatchOp::Destroy)));
        assert_eq!(out[1].name, "Wood.ScrapeSmooth");
        assert!(matches!(out[1].patch, Some(PatchOp::Play { .. })));
    }

    #[test]
    fn the_sound_script_says_how_loud_and_how_high_a_scrape_is() {
        let mut tracker = ScrapeTracker::default();
        assert!(!tracker.knows_cues());
        let wood = ScrapeCue {
            volume: 0.5,
            pitch: (96., 104.),
        };
        tracker.learn([("Wood.ScrapeRough".to_owned(), wood)]);
        let mut out = Vec::new();
        // 0.19 of the full friction is 0.095 with the script's volume: too quiet to start.
        let energy = |volume: f32| volume.sqrt() / ENERGY_VOLUME_SCALE;
        let rough = |volume: f32| [ev(3, "wood.scraperough", energy(volume))];
        tracker.update(&rough(0.19), |_| true, 1., &mut out);
        assert!(out.is_empty(), "{out:?}");
        tracker.update(&rough(1.), |_| true, 1., &mut out);
        let start = PatchOp::Play {
            volume: 0.25,
            pitch: 100.,
        };
        assert_eq!(out.remove(0).patch, Some(start));
        tracker.update(&rough(0.25), |_| true, 1.015, &mut out);
        let ops = out.iter().filter_map(|r| r.patch).collect::<Vec<_>>();
        let [PatchOp::Volume { volume, .. }, PatchOp::Pitch { pitch, .. }] = ops[..] else {
            panic!("{ops:?}");
        };
        assert!((volume - 0.0625).abs() < 1e-4 && (pitch - 98.).abs() < 1e-2);
    }

    #[test]
    fn shuts_down_idle_and_killed_scrapes() {
        let mut tracker = ScrapeTracker::default();
        let mut out = Vec::new();
        tracker.update(
            &[
                ev(1, "Metal.ScrapeRough", 15500.),
                ev(2, "Wood.ScrapeRough", 15500.),
            ],
            |_| true,
            2.0,
            &mut out,
        );
        out.clear();
        // Entity 1 killed immediately, entity 2 still within 0.1 s hold window.
        tracker.update(&[], |id| id != 1, 2.08, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].emitter, Some(entity_emitter(1)));
        assert!(matches!(out[0].patch, Some(PatchOp::Destroy)));
        out.clear();
        // Past 0.1 s idle window: entity 2 shuts down cleanly.
        tracker.update(&[], |_| true, 2.11, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].emitter, Some(entity_emitter(2)));
        assert!(matches!(out[0].patch, Some(PatchOp::Destroy)));
    }

    fn sliding_crate_world() -> modkit_core::World {
        use modkit_core::{
            Brush, ConvexPiece, Entity, ModelInstance, PhysicsSolid, Plane, SurfaceMaterial, World,
        };
        let corners = [
            Vec3::new(-20., -20., -20.),
            Vec3::new(20., -20., -20.),
            Vec3::new(20., 20., -20.),
            Vec3::new(-20., 20., -20.),
            Vec3::new(-20., -20., 20.),
            Vec3::new(20., -20., 20.),
            Vec3::new(20., 20., 20.),
            Vec3::new(-20., 20., 20.),
        ];
        let floor = Brush {
            contents: 1,
            planes: [
                (Vec3::X, 500.),
                (-Vec3::X, 500.),
                (Vec3::Y, 500.),
                (-Vec3::Y, 500.),
                (Vec3::Z, 0.),
                (-Vec3::Z, 16.),
            ]
            .into_iter()
            .map(|(normal, distance)| Plane { normal, distance })
            .collect(),
        };
        let instance = ModelInstance {
            background: false,
            model: "synthetic_crate.mdl".into(),
            origin: Vec3::new(0., 0., 20.),
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "prop_physics".into(),
            solid: true,
            solid_mode: Some(6),
            entity: Some(0),
            look: String::new(),
        };
        let surface = modkit_core::Surface {
            flex_source: None,
            background: false,
            material: "synthetic".into(),
            lightmap: None,
            vertices: corners
                .iter()
                .map(|&position| modkit_core::Vertex {
                    normal: Vec3::Z,
                    position,
                    uv: glam::Vec2::ZERO,
                    light_uv: glam::Vec2::ZERO,
                    color: [255; 4],
                    skin: None,
                })
                .collect(),
            indices: vec![0, 2, 1, 0, 3, 2],
        };
        let key = instance.asset_key();
        let mut world = World {
            brushes: vec![floor],
            entities: vec![Entity {
                properties: vec![("classname".into(), "prop_physics".into())],
            }],
            model_assets: std::collections::BTreeMap::from([(key.clone(), vec![surface])]),
            model_collision: std::collections::BTreeMap::from([(
                key.clone(),
                vec![ConvexPiece {
                    vertices: corners.to_vec(),
                    indices: vec![
                        [0, 2, 1],
                        [0, 3, 2],
                        [4, 5, 6],
                        [4, 6, 7],
                        [0, 1, 5],
                        [0, 5, 4],
                        [1, 2, 6],
                        [1, 6, 5],
                        [2, 3, 7],
                        [2, 7, 6],
                        [3, 0, 4],
                        [3, 4, 7],
                    ],
                }],
            )]),
            model_physics: std::collections::BTreeMap::from([(
                key,
                PhysicsSolid {
                    mass: 35.,
                    damping: 0.,
                    rotdamping: 0.2,
                    inertia: 2.,
                    surfaceprop: "synthetic_wood".into(),
                    ..Default::default()
                },
            )]),
            model_instances: vec![instance],
            ..Default::default()
        };
        world.surface_materials.insert(
            "default".into(),
            SurfaceMaterial {
                friction: 0.5,
                roughness_factor: 0.6,
                ..Default::default()
            },
        );
        world.surface_materials.insert(
            "synthetic_wood".into(),
            SurfaceMaterial {
                friction: 0.4,
                rough_threshold: 0.3,
                scrape_rough: Some("Synthetic.WoodRough".into()),
                scrape_smooth: Some("Synthetic.WoodSmooth".into()),
                ..Default::default()
            },
        );
        world
    }

    /// A broken board's fragment is no entity of the map: its scrape lasts as long as it slides,
    /// starts once, and ends with it.
    #[test]
    fn a_sliding_fragment_scrapes_once_and_ends_when_it_rests_or_goes() {
        use crate::{entities::Scene, gibs::GIB_ID_BASE, impacts::Impacts, physics::Physics};
        let world = sliding_crate_world();
        for goes in [false, true] {
            let mut physics = Physics::new(&world);
            let mut scene = Scene::new(&world);
            let impacts = Impacts::default();
            let body = physics.dynamic[&0];
            let id = crate::physics::projectile_entity(GIB_ID_BASE + 1);
            physics.bind_projectile_entity(body, id);
            let mut heard = Vec::new();
            for tick in 0..200 {
                if tick == 10 {
                    physics.impulse(0, Vec3::X, 250.);
                }
                if tick == 16 && goes {
                    physics.remove_body(body);
                    assert!(physics.entity_body(id).is_none());
                }
                physics.tick(0.015);
                scene.tick(&world, Vec3::ZERO, 0.015);
                impacts.physics_friction_sounds(&physics, &world, &mut scene);
                heard.extend(scene.sounds.drain(..).filter_map(|s| {
                    assert_eq!(s.emitter, Some(entity_emitter(id)));
                    s.patch.map(|op| (tick, op))
                }));
            }
            let is = |wanted: fn(&PatchOp) -> bool| {
                let ticks = heard.iter().filter(move |(_, op)| wanted(op));
                ticks.map(|(tick, _)| *tick).collect::<Vec<_>>()
            };
            let starts = is(|op| matches!(op, PatchOp::Play { .. }));
            let ends = is(|op| matches!(op, PatchOp::Destroy));
            assert_eq!((starts.len(), ends.len()), (1, 1), "{heard:?}");
            assert!((10..13).contains(&starts[0]), "{heard:?}");
            assert_eq!(ends[0] == 16, goes, "{heard:?}");
            assert!(ends[0] >= 16, "{heard:?}");
        }
    }

    #[test]
    fn sliding_prop_on_floor_plays_and_stops_scrape_patch() {
        use crate::{entities::Scene, impacts::Impacts, physics::Physics};
        let world = sliding_crate_world();
        let mut physics = Physics::new(&world);
        let mut scene = Scene::new(&world);
        let impacts = Impacts::default();
        // Settle onto the floor: resting contacts emit no scrape friction.
        for _ in 0..10 {
            physics.tick(0.015);
            scene.tick(&world, Vec3::ZERO, 0.015);
            impacts.physics_friction_sounds(&physics, &world, &mut scene);
        }
        assert!(physics.frictions.is_empty());
        assert!(scene.sounds.is_empty());

        // Shove horizontally so the box slides along the floor.
        physics.impulse(0, Vec3::X, 250.);
        let mut played = false;
        let mut max_energy = 0f32;
        let mut seen_frictions = 0usize;
        for _ in 0..10 {
            physics.tick(0.015);
            scene.tick(&world, Vec3::ZERO, 0.015);
            seen_frictions += physics.frictions.len();
            for f in &physics.frictions {
                max_energy = max_energy.max(f.energy);
            }
            impacts.physics_friction_sounds(&physics, &world, &mut scene);
            if scene.sounds.iter().any(|s| {
                s.name == "Synthetic.WoodRough" && matches!(s.patch, Some(PatchOp::Play { .. }))
            }) {
                played = true;
            }
        }
        assert!(
            played,
            "sliding crate should start Synthetic.WoodRough (frictions={seen_frictions}, max_energy={max_energy}, props={:?}, sounds={:?})",
            physics.frictions,
            scene.sounds.iter().map(|s| (&s.name, &s.patch)).collect::<Vec<_>>()
        );

        // Zero velocity so the crate comes to rest and wait past 0.1 s stop delay.
        if let Some(body) = physics
            .dynamic
            .get(&0)
            .and_then(|h| physics.bodies.get_mut(*h))
        {
            body.set_linvel(Default::default(), true);
            body.set_angvel(Default::default(), true);
        }
        scene.sounds.clear();
        for _ in 0..15 {
            physics.tick(0.015);
            scene.tick(&world, Vec3::ZERO, 0.015);
            impacts.physics_friction_sounds(&physics, &world, &mut scene);
        }
        assert!(scene.sounds.iter().any(|s| {
            s.name == "Synthetic.WoodRough" && matches!(s.patch, Some(PatchOp::Destroy))
        }));
    }
}
