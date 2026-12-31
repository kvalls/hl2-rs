//! Striders in the world: `ai::strider` decides, this stage stands them on the ground, walks them
//! along the path_corners a map names and plays their animations and steps. Like barnacles they
//! sit beside the schedule actors. Nobody gives them an enemy yet, so their gun only sways.

use super::goal_inputs::scripted::{named, next_corner, place};
use super::{AiActor, AiRuntime, PlayerState};
use crate::ai::base_helicopter::take_inputs;
use crate::ai::strider::{minigun, walk, Command, Event, Facts, Strider, FEET, THINK};
use crate::ai_hull::{body_box, HullType};
use crate::entities::Scene;
use crate::gameplay::ray_box;
use crate::map_effects::dust;
use crate::physics::Physics;
use crate::sounds::{entity_emitter, SoundRequest};
use glam::{Mat4, Quat, Vec3};
use modkit_core::{movement::TICK, World};
use std::collections::{BTreeMap, BTreeSet};

/// The ground speed of the installed model's walk.
const WALK_SPEED: f32 = 101.2;
/// MoveToGround looks this far down.
const DROP: f32 = 2048.;
/// FootFX's dust, three times around a foot: its size and speed.
const DUST: (f32, f32) = (12., 50.);
/// FootFX's UTIL_ScreenShake: amplitude, frequency, seconds and radius.
const STEP_SHAKE: (f32, f32, f32, f32) = (4., 1., 0.5, 1000.);

/// Farther off than this nobody is in its way: his box, its own and what it looks ahead.
const NEAR: f32 = 200.;

type Actors = BTreeMap<usize, AiActor>;

struct Stage<'a> {
    world: &'a World,
    physics: &'a Physics,
    player: PlayerState,
}

impl Stage<'_> {
    /// The map's ground under `at`.
    fn ground(&self, at: Vec3) -> Vec3 {
        let brush = |entity: usize| {
            let model = self.world.entities.get(entity).map(|e| e.get("model"));
            model.is_none_or(|m| m.is_some_and(|m| m.starts_with('*')))
        };
        let hit = self.physics.filtered_ray(at, at - Vec3::Z * DROP, &brush);
        hit.map_or(at, |hit| hit.position)
    }

    /// SetTargetPath: the corner of that path nearest to `at`.
    fn nearest(&self, scene: &Scene, path: &str, at: Vec3) -> Option<usize> {
        let mut seen = BTreeSet::new();
        let first = named(self.world, path);
        let next = |&corner: &usize| next_corner(self.world, corner);
        let corners = std::iter::successors(first, next).take_while(|&corner| seen.insert(corner));
        let away = |corner: usize| place(self.world, scene, corner).distance(at);
        corners.min_by(|&a, &b| away(a).total_cmp(&away(b)))
    }

    fn way_to(&self, scene: &Scene, corner: usize) -> walk::Walk {
        walk::Walk {
            corner,
            goal: walk::over(self.ground(place(self.world, scene, corner))),
            goes_on: next_corner(self.world, corner).is_some(),
        }
    }

    /// How far its box (HULL_LARGE_CENTERED) can go on toward `goal` before it meets one of the
    /// characters: only flyers are that high up.
    fn clear(&self, scene: &Scene, actors: &Actors, (at, goal): (Vec3, Vec3)) -> f32 {
        let along = (goal - at).truncate().normalize_or_zero().extend(0.);
        let own = HullType::LargeCentered.bounds();
        let near = actors.keys().filter_map(|&other| {
            let state = &scene.states[other];
            if state.dead() || !state.visible || state.origin.distance_squared(at) > NEAR * NEAR {
                return None;
            }
            let (mins, maxs) = body_box(self.world.entities.get(other)?.class())?;
            let (mins, maxs) = (mins - own.maxs, maxs - own.mins);
            ray_box(at, along, state.origin + mins, state.origin + maxs)
        });
        near.filter(|&away| away < walk::LOOKS_AHEAD)
            .fold(f32::INFINITY, f32::min)
    }

    /// Along its path, for one tick. Each corner it passes hears of it.
    fn walk(&self, scene: &mut Scene, id: usize, s: &mut Strider, actors: &Actors) {
        let at = scene.states[id].origin;
        if let Some(path) = s.path.take() {
            let corner = self.nearest(scene, &path, at);
            s.walk = corner.map(|corner| self.way_to(scene, corner));
        }
        let Some(way) = s.walk else { return };
        let clear = self.clear(scene, actors, (at, way.goal));
        if !s.halt.walks(scene.time, clear) {
            s.gait = walk::Gait::default();
            return;
        }
        let facing = scene.states[id].rotation * Vec3::X;
        let yaw = facing.y.atan2(facing.x).to_degrees();
        let speeds = (WALK_SPEED, clear);
        let (at, yaw, there) = walk::step(&way, &mut s.gait, (at, yaw), speeds, TICK);
        let state = &mut scene.states[id];
        (state.origin, state.rotation) = (at, Quat::from_rotation_z(yaw.to_radians()));
        if there {
            let next = next_corner(self.world, way.corner);
            s.walk = next.map(|corner| self.way_to(scene, corner));
            scene.pass_corner(way.corner, id);
        }
    }

    /// HandleAnimEvent: a foot that comes down, one that swings, and the joints.
    fn steps(&self, scene: &mut Scene, id: usize, s: &mut Strider) {
        let since = std::mem::replace(&mut s.events_until, scene.time);
        let events = scene.ai_events_of_rounds(self.world, id, (since, scene.time));
        for event in events.iter().filter_map(|(_, event)| Event::new(*event)) {
            let (sound, foot) = event.sound();
            let frames = scene.attachment_frames(self.world, id, &[FEET[foot]]);
            let frame = frames.first().copied().flatten();
            let mut at = frame.map_or(scene.states[id].origin, |f| f.w_axis.truncate());
            if let Event::Footstep(_) = event {
                at = self.ground(at + Vec3::Z * 48.);
                let raised = |i: u8| Quat::from_rotation_z(f32::from(i) * 2.1) * Vec3::X;
                for i in 0..3 {
                    let away = (raised(i) + Vec3::Z * 0.25).normalize();
                    dust(scene, self.world, (at, away), DUST.0, DUST.1);
                }
                let feet = self.player.feet;
                scene.shakes.start(at, STEP_SHAKE, feet, scene.time);
            }
            speak(scene, id, sound, at);
        }
    }

    fn facts(&self, scene: &Scene, id: usize) -> Facts {
        let state = &scene.states[id];
        Facts {
            gun: minigun::Facts {
                now: scene.time,
                dt: THINK as f32,
                // Idle aiming has no target and never reads the animated attachment.
                mount: Mat4::from_rotation_translation(state.rotation, state.origin),
                eye: state.origin,
                facing: state.rotation * Vec3::X,
                enemy: None,
                ordered: None,
            },
            finished: scene.ai_activity_finished(id),
            scripted: scene.ai_scripted(id),
        }
    }
}

/// Its animations go round as fast as their mixture for its height does.
fn play_on(world: &World, scene: &mut Scene, ids: &[usize]) {
    for &id in ids {
        let mut models = world.model_instances.iter();
        let model = models.find(|i| i.entity == Some(id));
        let Some(rig) = model.and_then(|i| world.rigs.get(&i.asset_key())) else {
            continue;
        };
        let Some(clip) = rig.clips.get(&scene.states[id].animation) else {
            continue;
        };
        let duration = clip.duration();
        let round = if clip.layer.blend.is_some() {
            clip.duration_at(&scene.actor_pose_values(rig, id), &rig.pose_parameters)
        } else {
            duration
        };
        let rate = duration / round.max(TICK);
        scene.play_at_rate(id, rate, TICK);
        let strider = scene.parts.striders.walkers.get_mut(&id).expect("strider");
        strider.events_until += f64::from((1. - rate) * TICK);
    }
}

fn speak(scene: &mut Scene, id: usize, sound: &str, at: Vec3) {
    scene.sounds.push(SoundRequest {
        emitter: Some(entity_emitter(id)),
        origin: Some(at),
        ..sound.into()
    });
}

impl AiRuntime {
    pub(super) fn tick_striders(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        if scene.parts.striders.scan(world) {
            self.applied_relationships.stale = true;
        }
        if scene.parts.striders.walkers.is_empty() {
            return;
        }
        let stage = Stage {
            world,
            physics,
            player,
        };
        let mut pack = std::mem::take(&mut scene.parts.striders);
        let mut active = std::mem::take(&mut pack.active);
        for (&id, strider) in &mut pack.walkers {
            let inputs = take_inputs(&mut pack.inputs, id);
            let state = &scene.states[id];
            if state.dead() {
                continue;
            }
            if !state.visible {
                // A later reveal must not replay events from every missed loop.
                strider.events_until = scene.time;
                continue;
            }
            self.tick_strider(&stage, scene, (id, strider), &inputs);
            active.push(id);
        }
        scene.parts.striders = pack;
        play_on(world, scene, &active);
        active.clear();
        scene.parts.striders.active = active;
    }

    fn tick_strider(
        &mut self,
        stage: &Stage,
        scene: &mut Scene,
        (id, s): (usize, &mut Strider),
        inputs: &[(String, String)],
    ) {
        let now = scene.time;
        if !std::mem::replace(&mut s.stands, true) {
            // Spawn: up to its full height over the ground under it.
            scene.states[id].origin = walk::over(stage.ground(scene.states[id].origin));
            (s.next_think, s.events_until) = (now, now);
        }
        for (input, parameter) in inputs {
            s.input(input, parameter, now, &mut || self.random());
        }
        if s.free() {
            stage.walk(scene, id, s, &self.actors);
        }
        if now + 1e-6 >= s.next_think {
            let facts = stage.facts(scene, id);
            for command in s.think(&facts, &mut || self.random()) {
                match command {
                    Command::Sound(sound) => speak(scene, id, sound, scene.states[id].origin),
                    Command::Play(activity) => {
                        scene.ai_set_activity(stage.world, id, activity);
                    }
                    Command::Shoot(_) => {}
                }
            }
        }
        stage.steps(scene, id, s);
    }
}

#[cfg(test)]
mod tests;
