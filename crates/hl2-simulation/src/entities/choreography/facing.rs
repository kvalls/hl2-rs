//! What scenes make their actors look at and face. A LOOKAT event refreshes a look target. A FACE
//! event (CAI_BaseActor::ProcessSceneEvent) leads with the spine and torso; the feet follow in the
//! second half of its ramp, unless the event locks the body or the NPC's AI keeps it.
use super::super::next_script::SF_SCRIPT_NOINTERRUPT;
use super::super::{angle_diff, clamp_yaw, number, Choreography, Playback, Scene};
use crate::attention::{scene_importance, Target};
use crate::physics;
use glam::Vec3;
use modkit_core::{animation::simple_spline, World};
use source_assets::scenes::{ChoreoScene, Event, EventType};

/// The most the spine, and after it the torso, turn on their own (degrees).
const TWIST: f32 = 30.;
/// The time between NPC thinks, which the SDK's per-think factors are for.
const THINK: f32 = 0.1;
/// What a think leaves of a twist no event asks for.
const TWIST_DECAY: f32 = 0.8;

/// How far an actor's upper body is turned from its feet (m_goalSpineYaw, m_goalBodyYaw).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Twist {
    pub spine: f32,
    pub body: f32,
}
impl Twist {
    /// A turn taken by the spine first, then by the torso; the feet get the rest.
    fn of(turn: f32) -> Self {
        let spine = turn.clamp(-TWIST, TWIST);
        let body = (turn - spine).clamp(-TWIST, TWIST);
        Self { spine, body }
    }
    fn blend(&mut self, to: Self, weight: f32) {
        self.spine += (to.spine - self.spine) * weight;
        self.body += (to.body - self.body) * weight;
    }
}

/// A running FACE event (CSceneEventInfo).
#[derive(Clone, Copy, Debug)]
pub(in crate::entities) struct Facing {
    /// The yaw its turn started from, latched while the scene has the actor.
    initial: f32,
    /// The yaw it wants by now.
    target: f32,
    moving: bool,
}

/// A FACE event's intensity: held at its value 0.1 s before the end, eased in over half a second.
fn face_intensity(scene: &ChoreoScene, event: &Event, at: f32) -> f32 {
    let end = event.end.unwrap_or(event.start) - 0.1;
    let intensity = event.intensity(scene, at.min(end).max(event.start));
    let eased = simple_spline(((at - event.start) / 0.5).clamp(0., 1.));
    intensity.clamp(0., eased)
}

impl Scene {
    /// Preserve start-dispatch order for overlapping events. Pause freezes scene elapsed time
    /// while the global actor interest lifetime continues to refresh.
    pub(super) fn process_looks(&mut self, id: usize, scene: &Choreography, play: &Playback) {
        for &index in scene.order.iter().take(play.next) {
            let event = &scene.data.events[index];
            if !event.covers(play.elapsed) {
                continue;
            }
            match event.kind {
                EventType::LookAt => {}
                EventType::Generic => {
                    self.process_order(event, index, play);
                    continue;
                }
                _ => continue,
            }
            let Some(target) = play.look_targets.get(&index).copied() else {
                continue;
            };
            let Some(actor) = event.actor.and_then(|a| play.actors[a]) else {
                continue;
            };
            if self.states[actor].killed
                || matches!(target, Target::Entity(t) if self.states[t].killed)
            {
                continue;
            }
            let at = play.elapsed as f32;
            let importance = scene_importance(event.intensity(&scene.data, at), at - event.start);
            self.look_targets
                .refresh(actor, target, importance, self.time, id, index);
        }
    }

    /// Whether a scene may turn an actor's feet: an AI or a script that cannot be interrupted
    /// keeps them.
    fn scene_turns(&self, world: &World, actor: usize) -> bool {
        let interruptable = |script: usize| {
            number(self.ent(world, script), "spawnflags", 0.) as u32 & SF_SCRIPT_NOINTERRUPT == 0
        };
        !self.scene_refused(actor) && self.states[actor].scripted_by.is_none_or(interruptable)
    }

    /// Twists nobody asks for ease out (CAI_BaseActor::MaintainLookTargets).
    pub(super) fn relax_twists(&mut self, dt: f32) {
        let kept = TWIST_DECAY.powf(dt / THINK);
        self.scene_actors.twists.retain(|_, twist| {
            twist.blend(Twist::default(), 1. - kept);
            twist.spine.abs() + twist.body.abs() > 0.01
        });
    }

    /// The scene's running FACE events. They turn a standing actor's feet here; a walking one
    /// takes its facing targets into account at its next step (`facing_queue`).
    pub(super) fn process_faces(
        &mut self,
        world: &World,
        scene: &Choreography,
        play: &mut Playback,
        dt: f32,
    ) {
        // The feet's turns, weighted by intensity where events overlap (AccumulateIdealYaw).
        let mut turns: Vec<(usize, f32, f32)> = Vec::new();
        for &index in scene.order.iter().take(play.next) {
            let event = &scene.data.events[index];
            if event.kind != EventType::Face || !event.covers(play.elapsed) {
                continue;
            }
            let (Some(target), Some(actor)) = (
                play.face_targets.get(&index).copied(),
                event.actor.and_then(|a| play.actors[a]),
            ) else {
                continue;
            };
            let position = match target {
                Target::Player => self.player_feet,
                Target::Entity(t) => self.states[t].origin,
                Target::Position(p) => p,
            };
            let state = &self.states[actor];
            let delta = position - state.origin;
            if state.killed || delta.truncate().length_squared() < 1e-6 {
                continue;
            }
            let forward = state.rotation * Vec3::X;
            let yaw = forward.y.atan2(forward.x).to_degrees();
            let moving = state.movement_animation.is_some();
            let turns_feet = !event.lock_body_facing() && self.scene_turns(world, actor);
            let facing = play.faces.entry(index).or_insert(Facing {
                initial: yaw,
                target: yaw,
                moving,
            });
            if !turns_feet || facing.moving != moving {
                facing.initial = yaw;
            }
            facing.moving = moving;
            let intensity = face_intensity(&scene.data, event, play.elapsed as f32);
            if !event.lock_body_facing() {
                let queue = &mut self.states[actor].facing;
                queue.add((self.time, 0.2), target, position, intensity);
            }
            // The upper body makes up for what the feet have left to turn.
            let weight = 1. - (1. - intensity).powf(dt / THINK);
            let missing = Twist::of(angle_diff(facing.target, yaw));
            self.scene_actors
                .twists
                .entry(actor)
                .or_default()
                .blend(missing, weight);
            let goal = delta.y.atan2(delta.x).to_degrees();
            let turn = angle_diff(goal, facing.initial) * intensity;
            facing.target = facing.initial + turn;
            if turns_feet && !moving {
                let led = Twist::of(turn * (1. - ((intensity - 0.5) / 0.5).max(0.)));
                let feet = facing.initial + turn - led.spine - led.body;
                turns.push((actor, angle_diff(feet, yaw) * intensity, intensity));
            }
        }
        while let Some((actor, mut delta, mut scale)) = turns.pop() {
            turns.retain(|(other, d, s)| {
                if *other == actor {
                    delta += d;
                    scale += s;
                }
                *other != actor
            });
            if scale > 0. {
                let forward = self.states[actor].rotation * Vec3::X;
                let yaw = forward.y.atan2(forward.x).to_degrees();
                let yaw = clamp_yaw(450. * dt.min(0.2), yaw, yaw + delta / scale);
                self.states[actor].rotation = physics::angles(Vec3::new(0., yaw, 0.));
            }
        }
    }
}
