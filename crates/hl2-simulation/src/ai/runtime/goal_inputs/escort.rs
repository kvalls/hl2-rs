//! Map goals own a destination, never a second movement controller. The regular
//! follower schedules keep navigation, combat interrupts and animation in sync.
use super::{AiClass, AiRuntime, Controller, Disposition, Scene, World, PLAYER};
use crate::ai::{
    humanoid::{follow::Directive, Kind},
    runtime::{AiActor, PlayerState},
    state::NpcState,
};
use crate::entities::number;
use glam::Vec3;
use modkit_core::Entity;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Serialize)]
pub(in crate::ai::runtime) struct Goals {
    active: BTreeMap<usize, Binding>,
    #[serde(skip)]
    count: usize,
    #[serde(skip)]
    previous: Vec<usize>,
    #[serde(skip)]
    current: Vec<(usize, Directive)>,
}

#[derive(Serialize)]
struct Binding {
    actors: Vec<usize>,
    target: usize,
    lead: Option<Lead>,
    formation: i32,
}

#[derive(Serialize)]
struct Lead {
    wait_point: Option<Vec3>,
    wait: f32,
    distance: f32,
    retrieve: Option<f32>,
    success: f32,
    manual: bool,
    run: bool,
    started: bool,
    retrieving: bool,
    arrived: bool,
    complete: bool,
}

fn target(world: &World, scene: &Scene, name: &str) -> Option<usize> {
    if name.eq_ignore_ascii_case("!player") {
        return Some(PLAYER);
    }
    scene.named_alive_entity(world, name)
}

impl Lead {
    fn new(e: &Entity, world: &World, scene: &Scene) -> Self {
        let distance = number(e, "LeadDistance", 0.);
        let distance = if distance > 0. { distance } else { 64. };
        Self {
            wait_point: e
                .get("WaitPointName")
                .and_then(|n| target(world, scene, n))
                .and_then(|id| scene.states.get(id))
                .map(|s| s.origin),
            wait: number(e, "WaitDistance", 0.),
            distance,
            retrieve: (number(e, "Retrieve", 0.) != 0.)
                .then(|| number(e, "RetrieveDistance", 0.).max(distance + 24.)),
            success: number(e, "SuccessDistance", 0.).max(distance),
            manual: number(e, "spawnflags", 0.) as u32 & 1 != 0,
            run: number(e, "Run", 0.) != 0.,
            started: number(e, "DontSpeakStart", 0.) != 0.,
            retrieving: false,
            arrived: false,
            complete: false,
        }
    }

    fn step(
        &mut self,
        goal: usize,
        scene: &mut Scene,
        origin: Vec3,
        player: Vec3,
        end: Vec3,
    ) -> Option<Directive> {
        let separation = origin.distance(player);
        let route = |phase, target, tolerance| Directive {
            goal,
            phase,
            target,
            tolerance,
            walk: if self.run { 0. } else { f32::MAX },
        };
        let at_end =
            (origin.z - end.z).abs() < 64. && origin.truncate().distance(end.truncate()) <= 64.;
        if at_end && !self.arrived {
            self.arrived = true;
            scene.fire(goal, "OnArrival", goal);
            // No speech is queued by this behavior yet, so completion is immediate.
            scene.fire(goal, "OnArrivalDone", goal);
        }
        if self.complete || (!self.manual && at_end && separation <= self.success) {
            scene.fire(goal, "OnSuccess", goal);
            scene.fire(goal, "OnDone", goal);
            return None;
        }
        if let Some(point) = self.wait_point {
            let range = if self.wait > 0. {
                self.wait
            } else {
                self.distance
            };
            if separation > range {
                return Some(route("wait_point", point, 24.));
            }
            self.wait_point = None;
            self.started = true;
        }
        if !self.started {
            if separation > self.distance {
                return Some(route("collect", player, (self.distance - 24.).max(16.)));
            }
            self.started = true;
        }
        if separation > self.distance * 4. {
            if self.retrieve.is_none() {
                return Some(route("wait", player, f32::MAX));
            }
            self.retrieving = true;
        }
        if self.retrieving {
            let range = self.retrieve.unwrap_or(self.distance);
            if separation > range {
                return Some(route("retrieve", player, range));
            }
            self.retrieving = false;
        }
        if at_end {
            return Some(route("arrived", player, f32::MAX));
        }
        Some(route("lead", end, 48.))
    }
}

impl AiRuntime {
    fn companions(&self, world: &World, id: usize, implicit: bool) -> Vec<usize> {
        let mut actors = self.goal_actors(world, id);
        actors.retain(|&actor| {
            matches!(
                self.actors[&actor].class.humanoid().map(|h| h.kind),
                Some(Kind::Companion { .. })
            ) && (!implicit || self.npc_disposition(world, actor, PLAYER, false) == Disposition::LI)
        });
        actors
    }

    pub(super) fn escort_input(&mut self, world: &World, scene: &Scene, id: usize, input: &str) {
        match input {
            "deactivate" => {
                self.escorts.active.remove(&id);
                return;
            }
            "setsuccess" => {
                if let Some(lead) = self
                    .escorts
                    .active
                    .get_mut(&id)
                    .and_then(|g| g.lead.as_mut())
                {
                    lead.complete = true;
                }
                return;
            }
            // The installed server's SetFailure handler only logs.
            "setfailure" => return,
            "updateactors" if self.escorts.active.contains_key(&id) => {}
            "activate" if !self.escorts.active.contains_key(&id) => {}
            _ => return,
        }
        let e = &world.entities[id];
        let lead = e.class() == "ai_goal_lead";
        let name = e.get("goal").unwrap_or("");
        let implicit = !lead && name.is_empty();
        let destination = if implicit {
            PLAYER
        } else if let Some(dest) = target(world, scene, name) {
            dest
        } else {
            return;
        };
        let mut actors = self.companions(world, id, implicit);
        actors.retain(|&actor| actor != destination);
        if lead {
            actors.truncate(1);
        }
        if let Some(binding) = self.escorts.active.get_mut(&id) {
            binding.actors = actors;
            binding.target = destination;
            return;
        }
        self.escorts.active.insert(
            id,
            Binding {
                actors,
                target: destination,
                lead: lead.then(|| Lead::new(e, world, scene)),
                formation: number(e, "formation", 0.) as i32,
            },
        );
    }

    /// Template actors can become visible long after activation. Keep their binding
    /// but leave scripted actors, dead NPCs and disabled AI alone. The current lead
    /// temporarily takes priority over a follow directive for the same actor.
    pub(in crate::ai::runtime) fn map_inputs(
        &mut self,
        world: &World,
        scene: &mut Scene,
        controller: &mut Controller,
        player: PlayerState,
    ) {
        if self.escorts.count != self.actors.len() {
            self.escorts.count = self.actors.len();
            for goal in self.escorts.active.keys().copied().collect::<Vec<_>>() {
                self.escort_input(world, scene, goal, "updateactors");
            }
        }
        self.inputs(world, scene, controller, player.feet);
        if !self.enabled || (self.escorts.active.is_empty() && self.escorts.previous.is_empty()) {
            return;
        }
        let Goals {
            active,
            previous,
            current,
            ..
        } = &mut self.escorts;
        active.retain(|&goal, binding| {
            if scene.states[goal].dead() {
                return false;
            }
            let destination = if binding.target == PLAYER {
                player.feet
            } else {
                let target = &scene.states[binding.target];
                if target.dead() {
                    return false;
                }
                target.origin
            };
            for &id in &binding.actors {
                let state = &scene.states[id];
                if !state.is_visible()
                    || state.dead()
                    || scene.ai_scripted(id)
                    || self.held_npcs.contains(&id)
                {
                    continue;
                }
                let directive = if let Some(lead) = &mut binding.lead {
                    if self.actors[&id].npc.state == NpcState::Combat {
                        continue;
                    }
                    let Some(next) = lead.step(goal, scene, state.origin, player.feet, destination)
                    else {
                        return false;
                    };
                    next
                } else {
                    let (tolerance, walk) = match binding.formation {
                        3 => (168., 12.),
                        4 => (48., 12.),
                        7 => (48., 0.),
                        _ => (168., 190.),
                    };
                    Directive {
                        goal,
                        phase: "follow",
                        target: destination,
                        tolerance,
                        walk,
                    }
                };
                if let Some((_, existing)) = current.iter_mut().find(|(actor, _)| *actor == id) {
                    if existing.phase == "follow" {
                        *existing = directive;
                    }
                } else {
                    current.push((id, directive));
                }
            }
            true
        });
        for id in previous.drain(..) {
            if !current.iter().any(|(actor, _)| *actor == id) {
                if let Some(actor) = self.actors.get_mut(&id) {
                    actor.guide(None, scene, controller);
                }
            }
        }
        for (id, route) in current.drain(..) {
            self.actors.get_mut(&id).expect("bound companion").guide(
                Some(route),
                scene,
                controller,
            );
            previous.push(id);
        }
    }
}

impl AiActor {
    fn guide(&mut self, route: Option<Directive>, scene: &mut Scene, controller: &mut Controller) {
        let AiClass::Humanoid(h) = &mut self.class else {
            return;
        };
        let follow = h.follow.get_or_insert_default();
        let prior = std::mem::replace(&mut follow.authored, route);
        if prior.map(|r| (r.goal, r.phase)) == route.map(|r| (r.goal, r.phase))
            || follow.command_goal.is_some()
        {
            return;
        }
        follow.route_target = None;
        if h.running_follow
            || matches!(
                self.npc.schedule.as_deref(),
                Some("SCHED_IDLE_STAND" | "SCHED_ALERT_STAND")
            )
        {
            if h.running_follow {
                self.stop_navigation(scene, controller);
            }
            self.npc.schedule = None;
            self.next_think = scene.time;
        }
    }
}
