//! A dropship's soldiers on their way out (SpawnTroop and InputNPCFinishDustoff): each is made
//! inside the container, runs out by a scripted_sequence and goes to his dust-off point.

use super::super::super::dropship::Awaited;
use super::super::navlinks::overlaps;
use super::{
    flight_trace_past, itself, named, parts, player_box, sound, AiRuntime, Dropship, Hull,
    HullType, Mat4, Noise, Scene, Stage, Vec3, BRIEFLY,
};
use crate::ai::schedule::Interruptability;
use crate::ai::state::NpcState;
use crate::npc_makers::brought::Brought;
use crate::physics::npc_hull;
use glam::Quat;

/// The end of the run (`deploy_landpoint`) and its start.
const ATTACHMENTS: [&str; 2] = ["deploy_landpoint", "deploy_start"];
/// Around the hull of a soldier when it looks whether there is room.
const BLOAT: f32 = 4.;
/// GetDropoffFinishPosition looks this far above for ground.
const STEP: f32 = 32.;
/// A soldier who is copied is there after this, or will not come.
const COPIED_BY: f64 = 1.;

/// Where one of them starts and ends his run.
struct Way {
    end: Vec3,
    start: Vec3,
    facing: Quat,
}

impl Stage<'_> {
    fn way_out(&self, scene: &Scene, load: usize) -> Way {
        let frames = scene.attachment_frames(self.world, load, &ATTACHMENTS);
        let state = &scene.states[load];
        let still = Mat4::from_rotation_translation(state.rotation, state.origin);
        let start = frames[1].unwrap_or(still);
        // He stands upright.
        let ahead = start.transform_vector3(Vec3::X);
        Way {
            end: frames[0].unwrap_or(still).w_axis.truncate(),
            start: start.w_axis.truncate(),
            facing: Quat::from_rotation_z(ahead.y.atan2(ahead.x)),
        }
    }

    /// GetDropoffFinishPosition: on the ground there.
    fn finish(&self, at: Vec3, hull: Hull, past: &[usize]) -> Vec3 {
        let from = at + Vec3::Z * STEP;
        let hit = flight_trace_past(self.physics, (from, at), hull, past).trace;
        if hit.fraction < 1. && !hit.start_solid {
            return from.lerp(at, hit.fraction) + Vec3::Z;
        }
        at
    }

    /// Whether an NPC or the player stands in a soldier's place there.
    fn taken(&self, scene: &Scene, at: Vec3, hull: Hull, past: &[usize]) -> bool {
        let (low, high) = (at + hull.mins, at + hull.maxs);
        let stands =
            |feet: Vec3, hull: Hull| overlaps(low, high, feet + hull.mins, feet + hull.maxs);
        let player = player_box(&self.player);
        let mut others = self.world.entities.iter().enumerate();
        stands(player.feet, player.hull)
            || others.any(|(id, e)| {
                let state = &scene.states[id];
                let there = !state.killed && state.visible && !past.contains(&id);
                let is_npc = crate::npc_makers::is_npc_class(e.class());
                let hull = npc_hull(e.class()).filter(|_| there && is_npc);
                hull.is_some_and(|(mins, maxs)| stands(state.origin, Hull { mins, maxs }))
            })
    }
}

fn soldier_hull(bloat: f32) -> Hull {
    let hull = HullType::Human.bounds();
    Hull {
        mins: hull.mins - bloat,
        maxs: hull.maxs + bloat,
    }
}

impl AiRuntime {
    /// SpawnTroop for a soldier who is due: he is made unless somebody stands in his way.
    pub(super) fn let_out(
        &mut self,
        soldier: usize,
        (stage, scene): (&Stage, &mut Scene),
        ship: &mut Dropship,
        id: usize,
    ) {
        let (Some(load), Some(name)) = (ship.carried, ship.templates[soldier].clone()) else {
            return ship.troop_out(None);
        };
        let past = itself(ship, id);
        let way = stage.way_out(scene, load);
        let hull = soldier_hull(BLOAT);
        let end = stage.finish(way.end, hull, &past);
        scene.noises.push(Noise {
            kind: sound::DANGER,
            at: end,
            volume: 120.,
            duration: 2.,
        });
        if stage.taken(scene, end, hull, &past) {
            return ship.troop_blocked(scene.time);
        }
        match scene.bring_template(&name, (way.start, way.facing)) {
            Brought::Here(npc) => {
                ship.troop_out(Some(npc));
                run_out(npc, soldier, (stage, scene), (id, load));
            }
            Brought::Copied => {
                ship.troop_out(None);
                ship.awaited = Some(Awaited {
                    soldier,
                    after: stage.world.entities.len(),
                    until: scene.time + COPIED_BY,
                });
            }
            Brought::Missing => {
                scene.unsupported_input(super::super::super::dropship::CLASS, "missing-template");
                ship.troop_out(None);
            }
        }
    }

    /// InputNPCFinishDustoff: he is outside and goes to his point; without one he only makes the
    /// others move.
    pub(super) fn dust_off(
        &mut self,
        npc: usize,
        goal: &str,
        (stage, scene): (&Stage, &mut Scene),
    ) {
        if scene.states[npc].killed {
            return;
        }
        let at = scene.states[npc].origin;
        scene.states[npc].origin = stage.finish(at, soldier_hull(0.), &[npc]);
        let Some(goal) = named(stage.world, goal) else {
            scene.noises.push(Noise {
                kind: sound::MOVE_AWAY,
                at,
                volume: 128.,
                duration: BRIEFLY,
            });
            return;
        };
        let to = scene.states[goal].origin;
        if let Some(actor) = self.actors.get_mut(&npc) {
            actor.npc.set_state(NpcState::Alert);
            // The ship gives the goal before it sets the schedule; ours has a first task for it.
            actor.npc.script_goal = Some((to, false));
            actor.npc.force_schedule("SCHED_DROPSHIP_DUSTOFF");
            (actor.npc).ignore_interrupts(Interruptability::Death);
        }
    }
}

/// A soldier who had to be copied is there, or will not come.
pub(super) fn look_for_troop(ship: &mut Dropship, stage: &Stage, scene: &mut Scene, id: usize) {
    let Some(Awaited {
        soldier,
        after,
        until,
    }) = ship.awaited
    else {
        return;
    };
    let name = ship.templates[soldier].as_deref().unwrap_or("");
    let mut new = stage.world.entities.iter().enumerate().skip(after);
    let npc = new.find_map(|(npc, e)| e.is_named(name).then_some(npc));
    if npc.is_none() && scene.time < until {
        return;
    }
    ship.awaited = None;
    ship.last_troop = npc;
    if let (Some(npc), Some(load)) = (npc, ship.carried) {
        run_out(npc, soldier, (stage, scene), (id, load));
    }
}

/// He runs out of the container by his script.
fn run_out(
    npc: usize,
    soldier: usize,
    (stage, scene): (&Stage, &mut Scene),
    (id, load): (usize, usize),
) {
    let way = stage.way_out(scene, load);
    let script = parts::script_of(&stage.world.entities[id], soldier);
    for who in [Some(npc), script].into_iter().flatten() {
        let state = &mut scene.states[who];
        (state.origin, state.rotation) = (way.start, way.facing);
    }
    if let Some(script) = script {
        scene.send_delayed(script, "BeginSequence", "", 0.);
    }
}
