//! Stages of `AiRuntime::tick`: yielding to a script and the weapon's events and sounds.
use super::{AiRuntime, NpcState};
use crate::entities::Scene;
use crate::npc::Controller;
use crate::npc_weapons::{self, NpcWeaponDef};
use glam::Vec3;
use modkit_core::World;

/// CNPC_Citizen::HandleAnimEvent: the `takepackage` animation of a food queue's front place.
const GET_PACKAGE: &str = "AE_CITIZEN_GET_PACKAGE";

impl AiRuntime {
    /// CBaseFlex's scene entry: a scene's events do not take an NPC whose current schedule
    /// has no interrupt but COND_PROVOKED ("don't interrupt sequences that don't understand
    /// being interrupted": the actbusy walk and busy schedules); scripted sequences, scene
    /// animations and moves still do, and an NPC already taken stays taken.
    pub(super) fn refuses_scene(&self, id: usize, scene: &Scene) -> bool {
        let Some(actor) = self.actors.get(&id) else {
            return false;
        };
        if actor.npc.state == NpcState::Script || scene.script_holds(id) {
            return false;
        }
        let schedule = actor.npc.schedule.as_deref();
        schedule
            .and_then(|name| self.schedules.0.get(name))
            .is_some_and(|s| {
                let mut mask = s.interrupts;
                mask.clear(super::super::conditions::COND_PROVOKED);
                mask.0 == 0
            })
    }
    /// Whether the NPC does not think now: removed, hidden or held back by a template. A
    /// removed one's walk ends with it.
    pub(super) fn out_of_play(
        &mut self,
        id: usize,
        scene: &mut Scene,
        controller: &mut Controller,
    ) -> bool {
        let state = &scene.states[id];
        let removed = state.killed;
        let held = self.held_npcs.contains(&id) || scene.makers.roped(id);
        let out = removed || !state.visible || held;
        if removed {
            if let Some(key) = self.actors.get_mut(&id).and_then(|a| a.goal.take()) {
                controller.cancel(key);
                controller.forget(key);
                scene.ai_forget_move(key);
            }
        }
        out
    }
    /// Whether a script or a scene has the NPC this tick; its AI then stands back.
    pub(super) fn yields_to_script(
        &mut self,
        id: usize,
        world: &World,
        scene: &mut Scene,
        controller: &mut Controller,
    ) -> bool {
        let taken = scene.ai_scripted(id);
        let refused = taken && self.refuses_scene(id, scene);
        scene.refuse_scene(id, refused);
        if taken && !refused {
            self.yield_to_script(id, world, scene, controller);
            self.diagnostics.scripted_skips += 1;
        }
        taken && !refused
    }
    /// NPC_STATE_SCRIPT: scripts own the actor; its goal stops and its activity is the script's.
    pub(super) fn yield_to_script(
        &mut self,
        id: usize,
        world: &World,
        scene: &mut Scene,
        controller: &mut Controller,
    ) {
        let actor = self.actors.get_mut(&id).expect("actor");
        if actor.npc.state != NpcState::Script {
            actor.npc.set_state(NpcState::Script);
            actor.npc.schedule = None;
        }
        if let Some(key) = actor.goal.take() {
            controller.cancel(key);
            controller.forget(key);
            scene.ai_forget_move(key);
            // SCHED_SCENE_GENERIC's TASK_STOP_MOVING and TASK_SET_ACTIVITY ACT_IDLE: a scene
            // that takes a walking NPC without animating it itself leaves it idle.
            if !scene.script_animates(id) {
                scene.ai_set_activity(world, id, "ACT_IDLE");
            }
        }
        if let Some(cop) = actor.class.cop_mut() {
            cop.scripted = true;
        }
        // The script's sequence sets m_Activity: when the AI takes over, its
        // TASK_SET_ACTIVITY of that same activity keeps the sequence running.
        if let Some(activity) = scene.sequence_activity(world, id) {
            actor.npc.activity = activity;
        }
    }

    /// The weapon's animation events due this tick, after the NPC's own. One of the NPC's own
    /// gives a citizen his weapon: the food package (AE_CITIZEN_GET_PACKAGE).
    pub(super) fn weapon_events(
        &mut self,
        (id, controller): (usize, &mut Controller),
        world: &World,
        now: f64,
        events: &mut Vec<(String, i32)>,
    ) {
        let class = world.entities.get(id).map_or("", |e| e.class());
        if class == "npc_citizen" && events.iter().any(|(name, _)| name == GET_PACKAGE) {
            self.give_weapon(controller, id, class, npc_weapons::PACKAGE);
        }
        // Move and shoot: the restarted ACT_GESTURE_RANGE_ATTACK1's fire event.
        let queued = std::mem::take(&mut self.actors.get_mut(&id).expect("actor").move_fire);
        if queued > 0 {
            if let Some(event) = self.actors[&id]
                .weapon
                .as_ref()
                .and_then(|w| self.weapon_def(&w.class))
                .and_then(|d| d.fire)
                .map(|f| f.event)
            {
                events.extend((0..queued).map(|_| (String::new(), event)));
            }
        }
        // Operator_FrameUpdate: the weapon world model's events go to its operator.
        if let Some(weapon) = self.actors.get_mut(&id).and_then(|a| a.weapon.as_mut()) {
            if let Some(rig) = self
                .weapon_defs
                .get(&weapon.class)
                .and_then(|d| world.rigs.get(&npc_weapons::rig_key(&d.world_model)))
            {
                for (name, event, options) in weapon.due_events(rig, now) {
                    // AE_NPC_MUZZLEFLASH is a client event (DispatchMuzzleEffect).
                    if name.eq_ignore_ascii_case("AE_NPC_MUZZLEFLASH") {
                        self.muzzle_flashes.push((id, options));
                    } else {
                        events.push((name, event));
                    }
                }
            }
        }
    }

    /// The sounds of this tick's shots and reload: `shots` is whether it fired, the times of
    /// its shot sounds and whether it reloaded.
    pub(super) fn weapon_sounds(
        &mut self,
        id: usize,
        def: Option<&NpcWeaponDef>,
        (fired, mut shot_sound_times, reloaded): (bool, Vec<f64>, bool),
        scene: &mut Scene,
        now: f64,
    ) {
        // WeaponSound(SINGLE_NPC / RELOAD_NPC) at the operator; a machine gun's
        // later realtime sounds wait in `delayed_sounds`.
        if fired && shot_sound_times.is_empty() {
            shot_sound_times.push(now);
        }
        let origin = scene.states[id].origin + Vec3::Z * 55.;
        for (times, key) in [
            (shot_sound_times, "single_shot_npc"),
            (if reloaded { vec![now] } else { Vec::new() }, "reload_npc"),
        ] {
            let Some(cue) = def.and_then(|d| d.sounds.get(key)) else {
                continue;
            };
            for at in times {
                let mut requests = vec![crate::sounds::SoundRequest {
                    origin: Some(origin),
                    ..cue.clone().into()
                }];
                // SINGLE_NPC plays on CHAN_WEAPON of the operator: a new shot
                // sound replaces the previous one (native recording: run levels
                // match a single attack, not stacked tails).
                if key == "single_shot_npc" {
                    let emitter = crate::sounds::entity_emitter(id);
                    requests[0].emitter = Some(emitter);
                    requests.insert(0, crate::sounds::SoundRequest::stop(cue, emitter));
                }
                for request in requests {
                    if at <= now + 1e-9 {
                        scene.sounds.push(request);
                    } else {
                        self.delayed_sounds.push((at, request));
                    }
                }
            }
        }
    }
}

impl AiRuntime {
    /// WeaponSoundRealtime's later sounds whose delay has run go to the scene, and what
    /// `ai_sound` entities make goes to the NPCs' ears.
    pub(super) fn exchange_sounds(&mut self, scene: &mut Scene) {
        for noise in std::mem::take(&mut scene.noises) {
            let (volume, duration) = (noise.volume, noise.duration);
            self.insert_sound(noise.kind, noise.at, volume, duration, scene.time);
        }
        let due = scene.time + 1e-9;
        let (now_due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.delayed_sounds)
            .into_iter()
            .partition(|(at, _)| *at <= due);
        self.delayed_sounds = later;
        scene
            .sounds
            .extend(now_due.into_iter().map(|(_, request)| request));
    }
}
