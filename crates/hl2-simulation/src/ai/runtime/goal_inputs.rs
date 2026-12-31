//! Map inputs to AI goals: ai_goal_actbusy, ai_goal_assault, ai_relationship,
//! aiscripted_schedule and the other inputs the runtime takes.

use super::{assault, yaw_keyvalue, AiClass, AiRuntime, Disposition, Policing, PLAYER};
use crate::ai::actbusy::orders::Order;
use crate::entities::Scene;
use crate::npc::Controller;
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;
mod actbusy_queue;
mod ally_managers;
mod assaults;
mod danger;
mod enemy_memory;
pub(super) mod escort;
pub(super) mod hint_groups;
mod members;
pub(super) mod scripted;
mod set_relationship;
mod standoffs;
pub(super) use actbusy_queue::ActBusyGoals;

/// What the map's goal entities keep: standoffs with their battle lines, and ally managers.
#[derive(Clone, Debug, Default)]
pub(super) struct MapGoals {
    members: members::Members,
    standoffs: standoffs::Standoffs,
    ally_managers: ally_managers::AllyManagers,
}

/// The pairs each active ai_relationship applied.
#[derive(Clone, Debug, Default)]
pub(super) struct AppliedRelationships {
    pairs: BTreeMap<usize, Vec<(usize, usize)>>,
    /// `SetRelationship` class relationships: (subject, target classname) -> disposition.
    class_overrides: BTreeMap<(usize, String), Disposition>,
    /// An NPC spawned: CAI_Relationship::OnEntitySpawned reapplies them.
    pub stale: bool,
}

impl AiRuntime {
    /// CAI_GoalEntity::Activate at spawn for StartActive goals.
    fn start_goals(&mut self, world: &World, scene: &mut Scene) {
        if self.goals_started || self.actors.is_empty() {
            return;
        }
        self.goals_started = true;
        for (id, e) in world.entities.iter().enumerate() {
            if e.get("StartActive").is_none_or(|v| v.trim() != "1") {
                continue;
            }
            if e.class() == "ai_relationship" {
                self.apply_relationship(world, scene, id, true);
            }
            // Spawn activation precedes any first-tick Deactivate from map I/O.
            if matches!(e.class(), "ai_goal_follow" | "ai_goal_lead") {
                self.escort_input(world, scene, id, "activate");
            }
            if matches!(
                e.class(),
                "ai_goal_assault"
                    | "ai_goal_actbusy"
                    | "ai_goal_actbusy_queue"
                    | "ai_goal_standoff"
            ) {
                scene
                    .ai_inputs
                    .push((id, "activate".into(), String::new(), usize::MAX));
            }
        }
    }
    fn refresh_relationships(&mut self, world: &World, scene: &Scene) {
        if std::mem::take(&mut self.applied_relationships.stale) {
            let active: Vec<usize> = self.applied_relationships.pairs.keys().copied().collect();
            for rel in active {
                self.apply_relationship(world, scene, rel, true);
            }
        }
    }

    /// CAI_DynamicLink(Controller)::InputTurnOn/Off: the graph links' state.
    fn dynamic_link_input(&mut self, controller: &mut Controller, target: usize, input: &str) {
        if !controller.set_dynamic_link(target, input == "turnon") {
            *self
                .diagnostics
                .unknown_goals
                .entry(format!("dynamic link #{target}"))
                .or_default() += 1;
        }
    }

    fn cop_input(&mut self, target: usize, input: &str, parameter: &str) {
        let Some(actor) = self.actors.get_mut(&target) else {
            return;
        };
        if let AiClass::Metropolice(cop) = &mut actor.class {
            if input == "enablemanhacktoss" {
                cop.manhacks.enable();
            } else {
                let on = !matches!(parameter.trim(), "" | "0");
                cop.set_baton_state(&mut actor.npc, on);
            }
        }
    }
    /// SetPoliceGoal / ActivateBaton on cops and EnableKnockOut / DisableKnockOut on
    /// ai_goal_police (processed even while the AI is off, so map-spawn inputs stick).
    pub(super) fn inputs(
        &mut self,
        world: &World,
        scene: &mut Scene,
        controller: &mut Controller,
        player_feet: Vec3,
    ) {
        self.start_goals(world, scene);
        self.refresh_relationships(world, scene);
        for (target, input, parameter, activator) in std::mem::take(&mut scene.ai_inputs) {
            let class = world.entities.get(target).map_or("", |e| e.class());
            // CAI_BaseNPC's inputs: before the class branches that take all of their class's inputs.
            if self.memory_input(world, scene, target, (&input, &parameter, player_feet))
                || self.danger_input(target, (&input, &parameter), scene.time)
            {
                continue;
            }
            if input == "setrelationship" {
                self.set_relationship(world, target, &parameter);
                continue;
            }
            if input == "wake" && class.starts_with("npc_") {
                self.wake_actor(target, scene);
                continue;
            }
            if matches!(class, "ai_goal_follow" | "ai_goal_lead") {
                self.escort_input(world, scene, target, &input);
                continue;
            }
            if class == "ai_goal_assault" {
                self.assault_goal_input(world, scene, target, &input);
                continue;
            }
            if matches!(class, "ai_goal_standoff" | "ai_battle_line") {
                self.standoff_input(world, scene, target, (&input, &parameter));
                continue;
            }
            if class == "ai_ally_manager" {
                let message = (input.as_str(), parameter.as_str());
                self.ally_manager_input(world, scene, target, message, player_feet);
                continue;
            }
            if self.creature_input(world, scene, target, (&input, &parameter, activator)) {
                continue;
            }
            if class == "aiscripted_schedule" {
                self.scripted_schedule_input(world, scene, (target, &input), player_feet);
                continue;
            }
            if matches!(class, "ai_goal_actbusy" | "ai_goal_actbusy_queue") {
                self.busy_goal_input((world, scene), target, &input, (&parameter, activator));
                continue;
            }
            if class == "ai_relationship" {
                self.apply_relationship(world, scene, target, input == "applyrelationship");
                continue;
            }
            if matches!(class, "info_node_hint" | "info_node_air_hint") {
                self.switch_hint(target, input == "enablehint");
                continue;
            }
            if matches!(class, "info_node_link" | "info_node_link_controller") {
                self.dynamic_link_input(controller, target, &input);
                continue;
            }
            match input.as_str() {
                "activate" if class == "ai_changehintgroup" => self.change_hint_group(
                    (world, &mut *scene, &mut *controller),
                    target,
                    activator,
                ),
                "enable" | "disable" if class == "ai_script_conditions" => {
                    self.script_conditions_input(world, scene, target, &input)
                }
                "giveweapon" => self.give_weapon(controller, target, class, &parameter),
                "killweapon" => self.kill_weapon(controller, target, class),
                // A scene's order. Whoever holds nothing has nothing to put away.
                "ai_holster" | "ai_unholster" if self.weapon_class(target).is_some() => scene
                    .unsupported_detail("logic_choreographed_scene", "actor-event:Generic", &input),
                "setpolicegoal" => self.set_police_goal(world, target, &parameter),
                "activatebaton" | "enablemanhacktoss" => self.cop_input(target, &input, &parameter),
                "enableknockout" | "disableknockout" => {
                    let on = input == "enableknockout";
                    (self.goals.entry(target)).and_modify(|goal| goal.override_knockout = on);
                }
                _ => {}
            }
        }
        self.think_goals(world, scene, controller, player_feet);
    }

    /// An act-busy goal's inputs, a queue's own first.
    fn busy_goal_input(
        &mut self,
        (world, scene): (&World, &mut Scene),
        goal: usize,
        input: &str,
        (parameter, activator): (&str, usize),
    ) {
        let queue = world.entities[goal].class() == "ai_goal_actbusy_queue";
        if queue && self.queue_input(scene, goal, input, parameter) {
            return;
        }
        if matches!(input, "forcethisnpctoactbusy" | "forcethisnpctoleave") {
            self.force_this_npc(world, scene.time, goal, input, (parameter, activator));
        } else {
            self.actbusy_goal_input(world, scene, goal, input, parameter);
        }
    }

    /// What the goals do by themselves, after this tick's inputs.
    fn think_goals(
        &mut self,
        world: &World,
        scene: &mut Scene,
        controller: &mut Controller,
        player_feet: Vec3,
    ) {
        self.refresh_goals(world, scene);
        self.think_actbusy_queues(world, scene);
        self.think_standoffs(world, scene, player_feet);
        self.think_ally_managers(world, scene, player_feet);
        self.think_path_walks(world, scene, controller);
    }

    /// The inputs of the classes that take theirs whole; false: `target` is none of them.
    fn creature_input(
        &mut self,
        world: &World,
        scene: &mut Scene,
        target: usize,
        (input, parameter, activator): (&str, &str, usize),
    ) -> bool {
        let class = world.entities.get(target).map_or("", |e| e.class());
        match class {
            "npc_barnacle" => {
                self.barnacle_input(target, input, parameter.trim().parse().unwrap_or(0.));
            }
            "npc_combine_camera" => self.camera_input(world, scene, target, input),
            "npc_cscanner" => {
                self.scanner_input(world, scene.time, target, (input, parameter, activator));
            }
            "npc_manhack" => self.manhack_input(target, input),
            _ if crate::ai::bird::Kind::for_class(class).is_some() => {
                self.bird_input(target, parameter);
            }
            _ => return false,
        }
        true
    }

    /// SetPoliceGoal: the cop polices the named ai_goal_police (CAI_PolicingBehavior::Enable
    /// clears the schedule); an unknown goal is counted.
    fn set_police_goal(&mut self, world: &World, target: usize, parameter: &str) {
        let goal = world.entities.iter().enumerate().find_map(|(id, e)| {
            (e.class() == "ai_goal_police"
                && e.get("targetname")
                    .is_some_and(|n| n.eq_ignore_ascii_case(parameter)))
            .then_some(id)
        });
        match (
            goal.and_then(|g| self.goals.get(&g)),
            self.actors.get_mut(&target),
        ) {
            (Some(goal), Some(actor)) if actor.class.cop().is_some() => {
                let cop = actor.class.cop_mut().expect("cop");
                cop.policing = Some(Policing::new(goal.clone()));
                actor.npc.schedule = None;
            }
            _ => {
                *self
                    .diagnostics
                    .unknown_goals
                    .entry(parameter.to_owned())
                    .or_default() += 1;
            }
        }
    }

    /// ForceThisNPCToActBusy / ForceThisNPCToLeave: an EHANDLE input, the named entity or,
    /// without a parameter, the firing output's value (OnSpawnNPC: the child, its activator).
    fn force_this_npc(
        &mut self,
        world: &World,
        now: f64,
        goal: usize,
        input: &str,
        (parameter, activator): (&str, usize),
    ) {
        let name = parameter.trim().to_lowercase();
        let target = if name.is_empty() {
            Some(activator)
        } else {
            self.actors.keys().copied().find(|&id| {
                world.entities.get(id).is_some_and(|e| {
                    crate::entities::glob(&name, &e.get("targetname").unwrap_or("").to_lowercase())
                })
            })
        };
        let range = self.actbusy_ranges.get(&goal).copied().unwrap_or(2048.);
        let Some(actor) = target.and_then(|id| self.actors.get_mut(&id)) else {
            return;
        };
        let Some(busy) = actor.class.actbusy_mut() else {
            return;
        };
        if input == "forcethisnpctoleave" {
            busy.force_leave(range, &mut actor.npc, now);
        } else {
            busy.force(Some(goal), range, None, false, &mut actor.npc, now);
        }
    }

    /// ai_goal_actbusy inputs: Activate (EnableGoal on its actors), Deactivate,
    /// ForceNPCToActBusy (`actbusy::orders`; see entities are not reconstructed) and
    /// SetBusySearchRange.
    /// Metrocops, player companions and soldiers host the behavior so far.
    fn actbusy_goal_input(
        &mut self,
        world: &World,
        scene: &mut Scene,
        goal: usize,
        input: &str,
        parameter: &str,
    ) {
        let now = scene.time;
        let range = self.actbusy_ranges.get(&goal).copied().unwrap_or(2048.);
        match input {
            "activate" | "deactivate" | "updateactors" => {
                let mut change = self.goal_change(world, scene, goal, input);
                if input == "deactivate" {
                    // CAI_ActBusyGoal::InputDeactivate: everyone it names stops, also whom a
                    // goal that never was active forced to be busy.
                    change.off = self.goal_members(world, scene, goal);
                }
                for (ids, on) in [(change.on, true), (change.off, false)] {
                    for id in ids {
                        let actor = self.actors.get_mut(&id).expect("actor");
                        match actor.class.actbusy_mut() {
                            // One may be busy already (ForceNPCToActBusy).
                            Some(busy) if on && !busy.enabled => {
                                busy.enable(Some(goal), range, &mut actor.npc, now)
                            }
                            Some(busy) if !on => busy.disable(&mut actor.npc, now),
                            _ => {}
                        }
                    }
                }
            }
            "forcenpctoactbusy" => {
                let (name, order) = Order::parse(parameter);
                let name = name.to_lowercase();
                let mut unknown: Vec<String> = order
                    .see
                    .iter()
                    .map(|e| format!("actbusy see:{e}"))
                    .collect();
                let mut hint = None;
                for named in &order.hints {
                    // A hint node name (FindEntityByName; a non-hint is refused).
                    hint = world.entities.iter().position(|e| {
                        e.class() == "info_node_hint"
                            && e.get("targetname")
                                .is_some_and(|n| n.eq_ignore_ascii_case(named))
                    });
                    if hint.is_none() {
                        unknown.push(format!("actbusy hint {named}"));
                    }
                }
                for goal in unknown {
                    *self.diagnostics.unknown_goals.entry(goal).or_default() += 1;
                }
                let target = self.actors.keys().copied().find(|&id| {
                    world.entities.get(id).is_some_and(|e| {
                        crate::entities::glob(
                            &name,
                            &e.get("targetname").unwrap_or("").to_lowercase(),
                        )
                    })
                });
                let Some(actor) = target.and_then(|id| self.actors.get_mut(&id)) else {
                    *self
                        .diagnostics
                        .unknown_goals
                        .entry(format!("actbusy npc {name}"))
                        .or_default() += 1;
                    return;
                };
                if let Some(busy) = actor.class.actbusy_mut() {
                    let npc = &mut actor.npc;
                    busy.force(Some(goal), range, order.max_time, order.nearest, npc, now);
                    busy.forced_hint = hint;
                    busy.teleport = order.teleport;
                    busy.movement = order.movement.map(str::to_owned);
                }
            }
            "setbusysearchrange" => {
                if let Ok(v) = parameter.trim().parse() {
                    self.actbusy_ranges.insert(goal, v);
                }
            }
            _ => {}
        }
    }

    /// CAI_GoalEntity actors: the NPCs whose targetname (SearchType 0) or classname
    /// (SearchType 1) matches the goal's "actor" keyvalue.
    pub(super) fn goal_actors(&self, world: &World, goal: usize) -> Vec<usize> {
        let Some(e) = world.entities.get(goal) else {
            return Vec::new();
        };
        let name = e.get("actor").unwrap_or("").to_lowercase();
        let by_class = e.get("SearchType").is_some_and(|v| v.trim() == "1");
        if name.is_empty() {
            return Vec::new();
        }
        self.actors
            .keys()
            .copied()
            .filter(|&id| {
                world.entities.get(id).is_some_and(|a| {
                    let key = if by_class {
                        a.class().to_owned()
                    } else {
                        a.get("targetname").unwrap_or("").to_owned()
                    };
                    crate::entities::glob(&name, &key.to_lowercase())
                })
            })
            .collect()
    }

    /// Entities of a class matching a name (FindEntityByName: a trailing '*' matches
    /// any suffix).
    fn named(world: &World, class: &str, name: &str) -> Vec<usize> {
        let name = name.to_lowercase();
        world
            .entities
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                e.class() == class
                    && e.get("targetname")
                        .is_some_and(|n| crate::entities::glob(&name, &n.to_lowercase()))
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// CAI_Relationship ApplyRelationship / RevertRelationship: subjects and targets by
    /// targetname or classname ("!player" for the player), within `radius` of the entity
    /// when set; disposition 1 hate, 2 fear, 3 like, 4 neutral; Reciprocal applies it both
    /// ways. Revert removes the pairs this entity applied. Rank (priority) is not modeled.
    fn apply_relationship(&mut self, world: &World, scene: &Scene, rel: usize, apply: bool) {
        if let Some(pairs) = self.applied_relationships.pairs.remove(&rel) {
            for pair in pairs {
                self.relationship_overrides.remove(&pair);
            }
        }
        if !apply {
            return;
        }
        let e = &world.entities[rel];
        let disposition = match e.get("disposition").map(str::trim) {
            Some("1") => Disposition::HT,
            Some("2") => Disposition::FR,
            Some("3") => Disposition::LI,
            Some("4") => Disposition::NU,
            _ => return,
        };
        let radius = e
            .get("radius")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .unwrap_or(0.);
        let at = e.origin();
        let matching = |pattern: &str| -> Vec<usize> {
            let pattern = pattern.trim().to_lowercase();
            if pattern.is_empty() {
                return Vec::new();
            }
            if pattern == "!player" {
                return vec![PLAYER];
            }
            let mut matches: Vec<usize> = world
                .entities
                .iter()
                .enumerate()
                .filter(|(i, x)| {
                    (crate::entities::glob(
                        &pattern,
                        &x.get("targetname").unwrap_or("").to_lowercase(),
                    ) || crate::entities::glob(&pattern, x.class()))
                        && (radius <= 0.
                            || scene
                                .states
                                .get(*i)
                                .is_some_and(|s| s.origin.distance(at) <= radius))
                })
                .map(|(i, _)| i)
                .collect();
            // ChangeRelationships searches the players too: ClassMatches on "player".
            if crate::entities::glob(&pattern, "player") {
                matches.push(PLAYER);
            }
            matches
        };
        let subjects = matching(e.get("subject").unwrap_or(""));
        let targets = matching(e.get("target").unwrap_or(""));
        let reciprocal = e.get("Reciprocal").is_some_and(|v| v.trim() == "1");
        let mut pairs = Vec::new();
        for &a in &subjects {
            for &b in &targets {
                if a == b {
                    continue;
                }
                pairs.push((a, b));
                // Said anew, it stands over what the camera made of them (AddEntityRelationship).
                if let Some(camera) = self.cameras.get_mut(&a) {
                    camera.accepted.remove(&b);
                }
                if reciprocal {
                    pairs.push((b, a));
                }
            }
        }
        for &pair in &pairs {
            self.relationship_overrides.insert(pair, disposition);
        }
        self.applied_relationships.pairs.insert(rel, pairs);
    }

    /// The PoliceTarget: "!player" or a named entity (resolved each think).
    /// The cop's policing goal and its resolved target for this think (the goal entity can
    /// change through inputs). A fixture post moves only where the cop stands guard.
    pub(super) fn policing_goal(
        &self,
        world: &World,
        scene: &Scene,
        id: usize,
    ) -> Option<(super::PoliceGoal, Option<(usize, Vec3)>)> {
        let entity = self
            .actors
            .get(&id)?
            .class
            .cop()?
            .policing
            .as_ref()?
            .goal
            .entity;
        let mut goal = self.goals.get(&entity)?.clone();
        if let Some(&(origin, yaw)) = self.fixture_posts.get(&id) {
            goal.origin = origin;
            goal.yaw = yaw;
        }
        let target = Self::goal_target(world, scene, entity);
        goal.target = target.map(|t| t.0);
        Some((goal, target))
    }

    /// Developer fixture setup only: a policing cop posed by a test keeps the posed spot as
    /// its post, as if SetPoliceGoal named an ai_goal_police standing there, instead of
    /// walking back to its map post (CAI_PolicingBehavior MaintainGoalPosition).
    pub fn fixture_station(&mut self, actor: usize, origin: Vec3, yaw: f32) {
        let policing = self
            .actors
            .get(&actor)
            .and_then(|a| a.class.cop())
            .is_some_and(|cop| cop.policing.is_some());
        if policing {
            self.fixture_posts.insert(actor, (origin, yaw));
        }
    }

    pub(super) fn goal_target(world: &World, scene: &Scene, goal: usize) -> Option<(usize, Vec3)> {
        let name = world.entities.get(goal)?.get("PoliceTarget")?;
        if name.eq_ignore_ascii_case("!player") {
            return Some((PLAYER, Vec3::ZERO));
        }
        world.entities.iter().enumerate().find_map(|(id, e)| {
            (e.get("targetname")
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
                && !scene.states[id].killed)
                .then(|| (id, scene.states[id].origin + Vec3::Z * 36.))
        })
    }
}
