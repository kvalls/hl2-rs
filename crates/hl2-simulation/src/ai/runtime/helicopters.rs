//! Hunter-choppers in the world: `ai::attack_helicopter` flies, this stage tells each whom it
//! hunts and what it sees, carries its body every tick and plays its rotors. Like barnacles they
//! sit beside the schedule actors.

use super::super::attack_helicopter::fleet::Fleet;
use super::super::attack_helicopter::{Enemy, Helicopter, ROTOR_BLAST, SEARCH_DISTANCE};
use super::super::base_helicopter;
use super::super::host::flight_trace;
use super::super::track_pather::View;
use super::{center_z, AiRuntime, Disposition, PlayerState, PLAYER};
use crate::ai_hull::HullType;
use crate::entities::Scene;
use crate::physics::{angles, Physics};
use crate::sounds::{entity_emitter, PatchOp, SoundRequest};
use glam::Vec3;
use modkit_core::World;

/// UpdateRotorWashVolume: from silent to full in this long.
const ROTOR_FADE: f32 = 3.;
/// A flight slides along at most this many surfaces a tick (PhysicsTryMove).
const SLIDES: usize = 4;

/// What this stage needs on every helicopter.
struct Stage<'a> {
    world: &'a World,
    physics: &'a Physics,
    player: PlayerState,
    precriminal: bool,
}

impl Stage<'_> {
    /// CTraceFilterChopper: it looks through bodies, props and what breaks.
    fn sees(&self, from: Vec3, to: Vec3) -> bool {
        let keep = |entity: usize| {
            let class = (self.world.entities.get(entity)).map_or("", |e| e.class());
            let through = class.starts_with("npc_") || class.starts_with("prop_physics");
            !through && !matches!(class, "func_breakable" | "func_physbox")
        };
        self.physics.filtered_ray(from, to, &keep).is_none()
    }
}

/// Its first tick in the world: a maker may have put it elsewhere than the map did.
fn place(h: &mut Helicopter, scene: &Scene, id: usize) {
    if std::mem::replace(&mut h.placed, true) {
        return;
    }
    let state = &scene.states[id];
    let forward = state.rotation * Vec3::X;
    h.body.origin = state.origin;
    h.body.angles = Vec3::new(
        -forward.z.clamp(-1., 1.).asin().to_degrees(),
        forward.y.atan2(forward.x).to_degrees(),
        0.,
    );
    h.pather.desired = state.origin;
    h.last_step = scene.time;
    if !h.awaits_input() {
        h.start(scene.time);
    }
}

fn view<'a>(
    h: &Helicopter,
    fleet: (&'a super::super::track_pather::Paths, f64),
    enemy: Option<Vec3>,
    sees: &'a dyn Fn(Vec3, Vec3) -> bool,
) -> View<'a> {
    View {
        now: fleet.1,
        paths: fleet.0,
        origin: h.body.origin,
        center: h.body.origin,
        velocity: h.body.velocity,
        enemy,
        sees,
    }
}

/// One tick of its body: through the air, along what it runs into.
fn carry(h: &mut Helicopter, physics: &Physics, scene: &mut Scene, id: usize) {
    let mut dt = (scene.time - h.last_step).clamp(0., 0.1) as f32;
    h.last_step = scene.time;
    if !h.started {
        return;
    }
    h.body.turn(dt);
    for _ in 0..SLIDES {
        let (from, way) = (h.body.origin, h.body.velocity * dt);
        if way.length_squared() < 1e-8 {
            break;
        }
        let hull = HullType::LargeCentered.bounds();
        let hit = flight_trace(physics, (from, from + way), hull, id).trace;
        if hit.start_solid || hit.fraction >= 1. {
            // Stuck, it flies on: our hull may touch what the game's clears.
            h.body.origin = from + way;
            break;
        }
        h.body.origin = from + way * hit.fraction;
        dt *= 1. - hit.fraction;
        h.body.velocity -= hit.normal * h.body.velocity.dot(hit.normal).min(0.);
    }
    scene.states[id].origin = h.body.origin;
    scene.states[id].rotation = angles(h.body.angles);
}

/// InitializeRotorSound, UpdateRotorSoundPitch and UpdateRotorWashVolume after a think.
fn rotor_sound(h: &mut Helicopter, scene: &mut Scene, id: usize, player: PlayerState) {
    let origin = Some(scene.states[id].origin);
    let mut say = |name: &str, op: PatchOp| {
        scene.sounds.push(SoundRequest {
            origin,
            ..SoundRequest::patch(name, entity_emitter(id), op)
        });
    };
    let volume = if h.silent { 0. } else { 1. };
    if h.rotor_volume.is_none() {
        let play = |volume| PatchOp::Play { volume, pitch: 100. };
        say(h.rotor(), play(0.));
        say(ROTOR_BLAST, play(0.));
        h.rotor_volume = Some(0.);
    }
    let pitch = base_helicopter::doppler(&h.body, player.feet, player.velocity);
    say(h.rotor(), PatchOp::Pitch { pitch, seconds: 0.1 });
    if h.rotor_volume != Some(volume) {
        h.rotor_volume = Some(volume);
        let seconds = ROTOR_FADE;
        say(h.rotor(), PatchOp::Volume { volume, seconds });
    }
}

/// StopLoopingSounds.
fn silence(h: &mut Helicopter, scene: &mut Scene, id: usize) {
    if h.rotor_volume.take().is_none() {
        return;
    }
    for name in [h.rotor(), ROTOR_BLAST] {
        scene.sounds.push(SoundRequest {
            origin: Some(scene.states[id].origin),
            ..SoundRequest::patch(name, entity_emitter(id), PatchOp::Destroy)
        });
    }
}

impl AiRuntime {
    pub(super) fn tick_helicopters(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        if scene.parts.helicopters.scan(world) {
            self.applied_relationships.stale = true;
        }
        if scene.parts.helicopters.machines.is_empty() {
            return;
        }
        let stage = Stage {
            world,
            physics,
            player,
            precriminal: scene.globals.is_on("gordon_precriminal"),
        };
        let mut fleet = std::mem::take(&mut scene.parts.helicopters);
        fleet.paths.refresh(&scene.trains.path_enabled);
        let ids: Vec<usize> = fleet.machines.keys().copied().collect();
        for id in ids {
            self.tick_helicopter(&stage, scene, &mut fleet, id);
        }
        scene.parts.helicopters = fleet;
    }

    fn tick_helicopter(&mut self, stage: &Stage, scene: &mut Scene, fleet: &mut Fleet, id: usize) {
        let Fleet {
            machines,
            paths,
            spheres,
            ..
        } = fleet;
        let Some(h) = machines.get_mut(&id) else {
            return;
        };
        let state = &scene.states[id];
        if state.killed || !state.visible {
            silence(h, scene, id);
            return;
        }
        place(h, scene, id);
        if h.gone_at.is_some_and(|at| scene.time >= at) {
            silence(h, scene, id);
            let state = &mut scene.states[id];
            (state.killed, state.visible, state.enabled) = (true, false, false);
            return;
        }
        if h.started && scene.time >= h.next_think {
            let enemy = self.helicopter_enemy(id, h, stage, scene);
            let sees = |from: Vec3, to: Vec3| stage.sees(from, to);
            let view = view(h, (paths, scene.time), enemy.map(|e| e.center), &sees);
            for node in h.think(&view, enemy.as_ref(), spheres) {
                scene.fire(node, "OnPass", id);
            }
            rotor_sound(h, scene, id, stage.player);
        }
        carry(h, stage.physics, scene, id);
    }

    /// UpdateEnemy: the best of those it hates and sees within its reach, else the one it had.
    fn helicopter_enemy(
        &self,
        id: usize,
        h: &mut Helicopter,
        stage: &Stage,
        scene: &Scene,
    ) -> Option<Enemy> {
        let (world, player) = (stage.world, stage.player);
        let class = self.npc_class(world, id, stage.precriminal);
        let origin = h.body.origin;
        let reached = |at: Vec3| at.distance(origin) < SEARCH_DISTANCE;
        let mut found: Vec<(i32, f32, Enemy)> = Vec::new();
        let hates = match self.relationship_overrides.get(&(id, PLAYER)) {
            Some(disposition) => *disposition == Disposition::HT,
            None => self.hates(class, crate::ai::relationships::Class::Player),
        };
        let mut note = |priority: i32, eye: Vec3, enemy: Enemy| {
            let visible = reached(enemy.center) && stage.sees(origin, eye);
            if visible || h.enemy == Some(enemy.entity) {
                let far = enemy.center.distance(origin);
                found.push((priority, far, Enemy { visible, ..enemy }));
            }
        };
        if hates && !player.noclip && !player.dead {
            let enemy = Enemy {
                entity: PLAYER,
                center: player.center(),
                velocity: player.velocity,
                visible: false,
                in_vehicle: false,
            };
            let priority = self.priority(class, crate::ai::relationships::Class::Player);
            note(priority, player.eye(), enemy);
        }
        for (other, e) in world.entities.iter().enumerate() {
            if other == id || !crate::npc_makers::is_npc_class(e.class()) {
                continue;
            }
            let state = &scene.states[other];
            let hated = || self.npc_disposition(world, id, other, stage.precriminal);
            if state.dead() || !state.visible || hated() != Disposition::HT {
                continue;
            }
            let center = state.origin + Vec3::Z * center_z(world, other);
            let enemy = Enemy {
                entity: other,
                center,
                velocity: Vec3::ZERO,
                visible: false,
                in_vehicle: false,
            };
            let theirs = self.npc_class(world, other, stage.precriminal);
            note(self.priority(class, theirs), center, enemy);
        }
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
        let best = found.first().map(|(_, _, enemy)| *enemy);
        h.enemy = best.map(|e| e.entity);
        best
    }

    /// An input of `attack_helicopter::INPUTS`.
    pub(super) fn helicopter_input(
        &mut self,
        world: &World,
        scene: &mut Scene,
        id: usize,
        (input, parameter): (&str, &str),
    ) {
        scene.parts.helicopters.scan(world);
        let mut fleet = std::mem::take(&mut scene.parts.helicopters);
        fleet.paths.refresh(&scene.trains.path_enabled);
        if let Some(h) = fleet.machines.get_mut(&id) {
            place(h, scene, id);
            let sees = |_: Vec3, _: Vec3| true;
            let view = view(h, (&fleet.paths, scene.time), None, &sees);
            if !h.input(&view, input, parameter) {
                scene.unsupported_input("npc_helicopter", input);
            }
        }
        scene.parts.helicopters = fleet;
    }
}

#[cfg(test)]
mod tests;
