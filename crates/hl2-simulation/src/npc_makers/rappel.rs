//! NPCs that rope down (Source SDK `ai_behavior_rappel.cpp`): they hang where they were placed until
//! BeginRappel, then slide to the ground, the slower the nearer it is. Meanwhile nothing else moves
//! them or thinks for them. Not done: they do not shoot on their way, and they do not clear the
//! spot for the next one (SCHED_CLEAR_RAPPEL_POINT).

pub mod line;

use super::{npc_hull, NpcMakers};
use crate::entities::Scene;
use crate::npc_probe::{Hull, NpcCollisionWorld, Query};
use crate::physics::Physics;
use crate::projectile_visuals::Quad;
use glam::Vec3;
use modkit_core::{Entity, World};

/// RAPPEL_MAX_SPEED, RAPPEL_MIN_SPEED and RAPPEL_DECEL_DIST.
const FASTEST: f32 = 600.;
const SLOWEST: f32 = 60.;
const SLOWS_WITHIN: f32 = 240.;
/// TASK_RAPPEL looks at the ground again with every think.
const THINK: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Roped {
    /// BeginRappel came.
    begun: bool,
    /// Where he hung when it came: m_vecRopeAnchor.
    anchor: Option<Vec3>,
    speed: f32,
    looks_at: f64,
}

/// "waitingtorappel" is read with atoi: a map's "Yes" is a no.
pub(super) fn waits(npc: &Entity) -> bool {
    let digits = |v: &str| v.trim().parse::<i32>().is_ok_and(|n| n != 0);
    npc.get("waitingtorappel").is_some_and(digits)
}

/// How fast somebody slides who is this far above the ground.
fn speed(height: f32) -> f32 {
    if height > SLOWS_WITHIN {
        FASTEST
    } else {
        (FASTEST * height / SLOWS_WITHIN).max(SLOWEST)
    }
}

pub(super) fn hang(
    roped: &mut std::collections::BTreeMap<usize, Roped>,
    world: &World,
    scene: &mut Scene,
    id: usize,
) {
    roped.insert(id, Roped::default());
    scene.animate_activity_if_present(world, id, "ACT_RAPPEL_LOOP");
}

impl NpcMakers {
    pub fn roped(&self, id: usize) -> bool {
        self.roped.contains_key(&id)
    }

    /// The NPC's BeginRappel; it may come in the tick the NPC is made in.
    pub(crate) fn begin_rappel(&mut self, id: usize) {
        self.roped.entry(id).or_default().begun = true;
    }

    /// The lines of those who slide, and of those who are down.
    pub fn rappel_lines(&self, scene: &Scene, world: &World, eye: Vec3, out: &mut Vec<Quad>) {
        for (&id, rope) in &self.roped {
            let shown = rope.anchor.filter(|_| !scene.states[id].killed);
            out.extend(shown.and_then(|at| line::taut(scene, world, id, at, eye)));
        }
        for line in &self.dropped {
            line.quads(eye, out);
        }
    }

    pub(super) fn slide(&mut self, world: &World, scene: &mut Scene, physics: &Physics, dt: f32) {
        let now = scene.time;
        self.dropped.retain_mut(|line| line.fall(now, dt));
        let mut down = Vec::new();
        for (&id, rope) in &mut self.roped {
            let state = &scene.states[id];
            if state.killed {
                down.push((id, false));
                continue;
            }
            let hull = npc_hull(world.entities[id].class());
            let Some((mins, maxs)) = hull.filter(|_| rope.begun && state.visible) else {
                continue;
            };
            let query = || Query {
                excluded_entities: std::slice::from_ref(&id),
                ..Default::default()
            };
            let feet = state.origin;
            rope.anchor.get_or_insert(feet);
            if now >= rope.looks_at {
                let line = Hull {
                    mins: Vec3::ZERO,
                    maxs: Vec3::ZERO,
                };
                let deep = feet - Vec3::Z * 8192.;
                let ground = physics.npc_trace_hull(feet, deep, line, query());
                rope.speed = speed(8192. * ground.trace.fraction);
                rope.looks_at = now + THINK;
            }
            let next = feet - Vec3::Z * rope.speed * dt;
            let step = physics.npc_trace_hull(feet, next, Hull { mins, maxs }, query());
            scene.states[id].origin = feet.lerp(next, step.trace.fraction);
            if step.trace.fraction < 1. {
                down.push((id, true));
            }
        }
        for (id, landed) in down {
            // CutZipline, also of one who died on it (CleanupOnDeath).
            let anchor = self.roped.remove(&id).and_then(|rope| rope.anchor);
            let feet = scene.states[id].origin;
            self.dropped
                .extend(anchor.map(|at| line::Dropped::new(id, at, feet, now)));
            if landed {
                scene.fire(id, "OnRappelTouchdown", id);
                scene.animate_activity_if_present(world, id, "ACT_IDLE");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_waits_slides_brakes_and_reports_his_landing() {
        let own = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        let floor = modkit_core::Brush {
            contents: 1,
            planes: [
                (Vec3::X, 999.),
                (Vec3::NEG_X, 999.),
                (Vec3::Y, 999.),
                (Vec3::NEG_Y, 999.),
                (Vec3::Z, 0.),
                (Vec3::NEG_Z, 16.),
            ]
            .map(|(normal, distance)| modkit_core::Plane { normal, distance })
            .to_vec(),
        };
        let world = World {
            brushes: vec![floor],
            entities: vec![
                own(&[
                    ("classname", "npc_metropolice"),
                    ("targetname", "cop"),
                    ("waitingtorappel", "1"),
                    ("origin", "0 0 500"),
                    ("OnRappelTouchdown", "relay,Trigger,,0,-1"),
                ]),
                own(&[("classname", "logic_relay"), ("targetname", "relay")]),
                own(&[
                    ("classname", "npc_metropolice"),
                    ("waitingtorappel", "Yes"),
                    ("origin", "300 0 40"),
                ]),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        let run = |scene: &mut Scene, ticks: usize| {
            let mut fastest = 0f32;
            for _ in 0..ticks {
                scene.tick(&world, Vec3::ZERO, 0.015);
                let before = scene.states[0].origin.z;
                crate::npc_makers::tick(&world, scene, &physics, None, 0.015);
                fastest = fastest.max((before - scene.states[0].origin.z) / 0.015);
            }
            fastest
        };
        run(&mut scene, 40);
        assert_eq!(scene.states[0].origin.z, 500.);
        assert!(scene.makers.roped(0) && !scene.makers.roped(2));
        assert!(scene.states[2].origin.z < 1., "he just stands");
        scene.send_named("cop", "BeginRappel", "", 0.);
        let fastest = run(&mut scene, 40);
        assert!((fastest - 600.).abs() < 1., "{fastest}");
        assert!(scene.makers.roped(0));
        let lines = |scene: &Scene| {
            let mut quads = Vec::new();
            let eye = Vec3::new(300., 0., 64.);
            scene.makers.rappel_lines(scene, &world, eye, &mut quads);
            quads.len()
        };
        // His model is not here, so neither is the harness the taut line runs to.
        assert_eq!(lines(&scene), 0);
        run(&mut scene, 260);
        assert!(!scene.makers.roped(0));
        assert!(lines(&scene) > 0, "the line comes down after him");
        run(&mut scene, 220);
        assert_eq!(lines(&scene), 0, "and is removed");
        assert!(
            scene.states[0].origin.z.abs() < 0.1,
            "{}",
            scene.states[0].origin
        );
    }

    #[test]
    fn the_last_twenty_feet_brake() {
        assert_eq!([500., 240., 120., 10.].map(speed), [600., 600., 300., 60.]);
    }
}
