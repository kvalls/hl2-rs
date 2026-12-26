//! trigger_look (SDK triggers.cpp CTriggerLook): fires OnTrigger once the player inside it has
//! looked at its `target` for `LookTime` seconds, or OnTimeout when he has not within `timeout`
//! seconds. (No map of the campaign lets it judge the way he moves, spawnflag 256.)

use super::{number, Scene, PLAYER};
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

/// SF_TRIGGERLOOK_FIREONCE.
const FIRE_ONCE: u32 = 128;

/// One trigger while the player is inside.
#[derive(Clone, Copy, Debug, Default)]
struct Look {
    /// Since when he looks at the target without a break (m_flLookTimeTotal).
    since: Option<f64>,
    timeout_at: Option<f64>,
    timed_out: bool,
}
/// The triggers the player is in, and where he looks.
#[derive(Clone, Debug, Default)]
pub struct Looks {
    /// The player's EyePosition and EyeDirection3D, from the host before each tick.
    pub view: (Vec3, Vec3),
    inside: BTreeMap<usize, Look>,
}

impl Scene {
    /// CTriggerLook's StartTouch, Touch, TimeoutThink and EndTouch.
    pub(super) fn trigger_look(&mut self, world: &World, id: usize) {
        if !self.states[id].touchers.contains(&PLAYER) {
            self.parts.looks.inside.remove(&id);
            return;
        }
        let (e, now) = (self.ent(world, id), self.time);
        let timeout = f64::from(number(e, "timeout", 0.));
        let mut look = *(self.parts.looks.inside).entry(id).or_insert(Look {
            timeout_at: (timeout != 0.).then_some(now + timeout),
            ..Default::default()
        });
        let looks = !look.timed_out && self.looks_at_target(world, id);
        look.since = looks.then(|| look.since.unwrap_or(now));
        let fired = if look.timeout_at.is_some_and(|at| now >= at) {
            look.timed_out = true;
            Some("OnTimeout")
        } else {
            let long_enough = f64::from(number(e, "LookTime", 0.));
            let done = look.since.is_some_and(|since| now - since >= long_enough);
            done.then_some("OnTrigger")
        };
        if fired.is_some() {
            (look.since, look.timeout_at) = (None, None);
        }
        self.parts.looks.inside.insert(id, look);
        let Some(output) = fired else {
            return;
        };
        self.fire(id, output, PLAYER);
        if number(e, "spawnflags", 0.) as u32 & FIRE_ONCE != 0 {
            // SUB_Remove: its touches end without outputs.
            self.parts.looks.inside.remove(&id);
            let state = &mut self.states[id];
            (state.enabled, state.killed) = (false, true);
            state.touchers.clear();
        }
    }

    /// The target lies within the cone `FieldOfView` (a cosine) around the player's view.
    fn looks_at_target(&self, world: &World, id: usize) -> bool {
        let e = self.ent(world, id);
        let name = e.get("target").map_or("", str::trim);
        let target = (0..self.states.len())
            .find(|&n| !self.states[n].killed && self.ent(world, n).is_named(name));
        let Some(target) = target.filter(|_| !name.is_empty()) else {
            return false;
        };
        let (eye, direction) = self.parts.looks.view;
        let to = (self.states[target].origin - eye).normalize_or_zero();
        direction.dot(to) > number(e, "FieldOfView", 0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::{Brush, BrushModel, Entity};

    /// A trigger of 100 units around the origin that watches a mark ahead (+X).
    fn world(keys: &[(&str, &str)]) -> World {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        };
        let mut trigger = vec![
            ("classname", "trigger_look"),
            ("model", "*1"),
            ("target", "mark"),
            ("FieldOfView", "0.9"),
            ("OnTrigger", "seen,Add,1,0,-1"),
            ("OnTimeout", "late,Add,1,0,-1"),
            ("OnEndTouch", "left,Add,1,0,-1"),
        ];
        trigger.extend_from_slice(keys);
        let counter = |name| entity(&[("classname", "math_counter"), ("targetname", name)]);
        World {
            entities: vec![
                entity(&trigger),
                entity(&[
                    ("classname", "info_target"),
                    ("targetname", "mark"),
                    ("origin", "1000 0 64"),
                ]),
                counter("seen"),
                counter("late"),
                counter("left"),
            ],
            brush_models: vec![BrushModel {
                id: 1,
                brushes: vec![Brush::cuboid(Vec3::splat(-100.), Vec3::splat(100.), 0)],
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    /// The counts of (seen, late, left) after `seconds` with the player at `feet` looking `way`.
    fn after(scene: &mut Scene, world: &World, seconds: f32, feet: Vec3, way: Vec3) -> [f32; 3] {
        for _ in 0..(seconds / 0.015).round() as usize {
            scene.parts.looks.view = (feet + Vec3::Z * 64., way);
            scene.tick(world, feet, 0.015);
        }
        [2, 3, 4].map(|id| scene.states[id].value)
    }

    #[test]
    fn it_fires_once_the_player_has_looked_long_enough() {
        let world = world(&[("LookTime", "0.5"), ("spawnflags", "129")]);
        let mut scene = Scene::new(&world);
        let feet = Vec3::ZERO;
        assert_eq!(after(&mut scene, &world, 2., feet, Vec3::Y), [0., 0., 0.]);
        assert_eq!(after(&mut scene, &world, 0.4, feet, Vec3::X), [0., 0., 0.]);
        // A glance away starts the time anew.
        after(&mut scene, &world, 0.03, feet, Vec3::Y);
        assert_eq!(after(&mut scene, &world, 0.4, feet, Vec3::X)[0], 0.);
        assert_eq!(after(&mut scene, &world, 0.2, feet, Vec3::X)[0], 1.);
        assert!(scene.states[0].killed, "SF_TRIGGERLOOK_FIREONCE");
        assert_eq!(after(&mut scene, &world, 2., feet, Vec3::X), [1., 0., 0.]);
    }

    #[test]
    fn without_fire_once_it_fires_every_look_time_and_tells_when_he_leaves() {
        let world = world(&[("LookTime", "0.3"), ("spawnflags", "1")]);
        let mut scene = Scene::new(&world);
        let seen = after(&mut scene, &world, 1., Vec3::ZERO, Vec3::X)[0];
        assert!((2. ..=3.).contains(&seen), "{seen}");
        let away = Vec3::X * 500.;
        assert_eq!(after(&mut scene, &world, 1., away, Vec3::X), [seen, 0., 1.]);
    }

    #[test]
    fn who_does_not_look_in_time_sets_off_the_timeout() {
        let world = world(&[("LookTime", "0.1"), ("spawnflags", "1"), ("Timeout", "2")]);
        let mut scene = Scene::new(&world);
        let feet = Vec3::ZERO;
        assert_eq!(after(&mut scene, &world, 1.9, feet, Vec3::Y)[1], 0.);
        assert_eq!(after(&mut scene, &world, 0.2, feet, Vec3::Y)[1], 1.);
        // Too late to look now, until he comes back.
        assert_eq!(after(&mut scene, &world, 1., feet, Vec3::X), [0., 1., 0.]);
        after(&mut scene, &world, 0.1, Vec3::X * 500., Vec3::X);
        assert!(after(&mut scene, &world, 0.2, feet, Vec3::X)[0] >= 1.);
    }
}
