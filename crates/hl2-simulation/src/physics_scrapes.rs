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
/// Minimum starting volume for a new scrape patch (`0.1` in `PhysFrictionSound`).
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

/// Evaluates scrape pitch (`90..=110`) from normalized `volume`.
pub fn friction_pitch(volume: f32) -> f32 {
    90. + 20. * volume.clamp(0., 1.)
}

/// Tracks up to 4 active continuous entity scrape loops and drives `PatchOp` updates/shutdowns.
#[derive(Clone, Debug, Default)]
pub struct ScrapeTracker {
    slots: Vec<ActiveScrape>,
}

impl ScrapeTracker {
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
        let pitch = friction_pitch(volume);
        if let Some(idx) = self.slots.iter().position(|s| s.entity == event.entity) {
            if self.slots[idx].cue == event.cue {
                self.slots[idx].last_update = now;
                if (volume - self.slots[idx].last_volume).abs() > 0.01 {
                    self.slots[idx].last_volume = volume;
                    out.push(SoundRequest::patch(
                        &event.cue,
                        emitter,
                        PatchOp::Volume {
                            volume,
                            seconds: RAMP_SECONDS,
                        },
                    ));
                    out.push(SoundRequest::patch(
                        &event.cue,
                        emitter,
                        PatchOp::Pitch {
                            pitch,
                            seconds: RAMP_SECONDS,
                        },
                    ));
                }
                return;
            }
            let old = self.slots.remove(idx);
            out.push(SoundRequest::patch(&old.cue, emitter, PatchOp::Destroy));
        }
        if self.slots.len() >= MAX_SLOTS || volume <= START_MIN_VOLUME {
            return;
        }
        out.push(SoundRequest {
            origin: Some(event.origin),
            ..SoundRequest::patch(&event.cue, emitter, PatchOp::Play { volume, pitch })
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
