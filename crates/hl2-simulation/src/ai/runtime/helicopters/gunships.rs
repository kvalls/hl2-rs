//! Gunships in the world: `ai::gunship` flies, this stage carries the body through the map, tells
//! the path nodes that it passes, plays its sounds and blows away what lies loose under it. Like
//! barnacles they sit beside the schedule actors.

use super::{carry, place, say, view, AiRuntime, PlayerState, Stage};
use crate::ai::base_helicopter;
use crate::ai::gunship::{Gunship, Hum, BLAST, EXHAUST, ROTOR};
use crate::ai::track_pather::Paths;
use crate::ai_hull::HullType;
use crate::entities::Scene;
use crate::physics::Physics;
use crate::sounds::{entity_emitter, PatchOp, SoundRequest};
use glam::Vec3;
use modkit_core::World;

impl AiRuntime {
    pub(in crate::ai::runtime) fn tick_gunships(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        if scene.parts.gunships.scan(world) {
            self.applied_relationships.stale = true;
        }
        if scene.parts.gunships.machines.is_empty() {
            return;
        }
        let stage = Stage {
            world,
            physics,
            player,
        };
        let mut wing = std::mem::take(&mut scene.parts.gunships);
        wing.paths.refresh(&scene.trains);
        for (&id, g) in &mut wing.machines {
            let inputs = base_helicopter::take_inputs(&mut wing.inputs, id);
            self.tick_gunship(&stage, scene, (&wing.paths, g), id, &inputs);
        }
        scene.parts.gunships = wing;
    }

    fn tick_gunship(
        &mut self,
        stage: &Stage,
        scene: &mut Scene,
        (paths, g): (&Paths, &mut Gunship),
        id: usize,
        inputs: &[(String, String)],
    ) {
        let now = scene.time;
        let gone = g.craft.gone_at.is_some_and(|at| now >= at);
        let state = &mut scene.states[id];
        if gone {
            (state.killed, state.visible, state.enabled) = (true, false, false);
        }
        if state.killed || !state.visible {
            silence(g, scene, id);
            return;
        }
        place((&mut g.craft, &mut g.body, &mut g.pather), scene, id);
        let sees = |from: Vec3, to: Vec3| stage.sees(from, to);
        for (input, parameter) in inputs {
            let at = view(&g.body, (paths, now), None, &sees);
            g.input(&at, input, parameter);
        }
        if g.craft.thinks(now) {
            let at = view(&g.body, (paths, now), None, &sees);
            for node in g.think(&at, || self.random()) {
                scene.fire(node, "OnPass", id);
            }
            sound(g, stage, scene, id);
            let washes = g.craft.washes();
            g.craft.wash_at = washes.then(|| stage.under(g.body.origin));
            stage.raise_dust(scene, g.body.origin, g.craft.wash_at);
        }
        let through = (HullType::LargeCentered.bounds(), &[id][..]);
        carry(
            (&mut g.craft, &mut g.body),
            through,
            stage.physics,
            scene,
            id,
        );
        self.blow_away(&mut g.craft, stage, scene);
    }
}

/// Its call, and InitializeRotorSound at the first think; then what changed since the last one.
/// The rotor takes three seconds to come up or fade.
fn sound(g: &mut Gunship, stage: &Stage, scene: &mut Scene, id: usize) {
    if let Some(ping) = g.ping(scene.time) {
        scene.sounds.push(SoundRequest {
            emitter: Some(entity_emitter(id)),
            origin: Some(g.body.origin),
            ..ping.into()
        });
    }
    let frames = scene.attachment_frames(stage.world, id, &["rotor"]);
    let rotor = frames.first().copied().flatten();
    let rotor = rotor.map_or(g.body.origin, |frame| frame.w_axis.truncate());
    let hum = g.hum_for(rotor, stage.player.feet, stage.player.velocity);
    let loops = |h: &Hum| {
        [
            (ROTOR, h.rotor, 3.),
            (EXHAUST, h.exhaust, 0.1),
            (BLAST, h.blast, 0.1),
        ]
    };
    if g.hum.is_none() {
        for (name, ..) in loops(&hum) {
            let (volume, pitch) = (0., 100.);
            say(scene, id, name, PatchOp::Play { volume, pitch });
        }
    }
    let before = g.hum.replace(hum).unwrap_or(Hum {
        pitch: 100.,
        ..Default::default()
    });
    for ((name, volume, seconds), (_, was, _)) in loops(&hum).into_iter().zip(loops(&before)) {
        if volume != was {
            say(scene, id, name, PatchOp::Volume { volume, seconds });
        }
        if hum.pitch != before.pitch {
            let (pitch, seconds) = (hum.pitch, 0.1);
            say(scene, id, name, PatchOp::Pitch { pitch, seconds });
        }
    }
}

/// StopLoopingSounds.
fn silence(g: &mut Gunship, scene: &mut Scene, id: usize) {
    if g.hum.take().is_some() {
        for name in [ROTOR, EXHAUST, BLAST] {
            say(scene, id, name, PatchOp::Destroy);
        }
    }
}

#[cfg(test)]
mod tests;
