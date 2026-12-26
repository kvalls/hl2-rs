//! Entity I/O: firing outputs, resolving targets, queuing and delivering inputs, and +USE.

use super::{glob, inputs, number, Pending, PhysGunPickup, Scene};
use crate::brush_solidity::is_breakable_prop;
use glam::Vec3;
use modkit_core::{Entity, World};

impl super::State {
    /// The longest delay among an output's remaining connections (GetMaxDelay).
    pub(super) fn longest_delay(&self, output: &str) -> f64 {
        (self.outputs.iter())
            .filter(|o| o.remaining != 0 && o.name.eq_ignore_ascii_case(output))
            .fold(0., |longest, o| longest.max(o.delay))
    }
}
impl Scene {
    pub fn fire(&mut self, id: usize, name: &str, activator: usize) {
        let Some(state) = self.states.get_mut(id) else {
            return;
        };
        for output in state
            .outputs
            .iter_mut()
            .filter(|o| o.name.eq_ignore_ascii_case(name) && o.remaining != 0)
        {
            if output.remaining > 0 {
                output.remaining -= 1;
            }
            self.sequence += 1;
            self.diagnostics.outputs_fired += 1;
            if let Some(trace) = self.io_trace.as_mut() {
                trace.record(self.time, id, output);
            }
            self.queue.push(Pending {
                due: self.time + output.delay,
                sequence: self.sequence,
                target: output.target.clone(),
                input: output.input.clone(),
                parameter: output.parameter.clone(),
                caller: id,
                activator,
                opener: None,
            });
        }
    }

    pub(super) fn targets(&self, world: &World, p: &Pending) -> Vec<usize> {
        let target = p.target.to_lowercase();
        if target == "!self" || target == "!caller" {
            return vec![p.caller];
        }
        if target == "!player" {
            return vec![usize::MAX];
        }
        if target == "!activator" {
            return vec![p.activator];
        }
        let matching = |key: fn(&Entity) -> Option<&str>| -> Vec<usize> {
            let entities = world.entities.iter().enumerate();
            let matches = |e: &Entity| key(e).is_some_and(|n| glob(&target, &n.to_lowercase()));
            entities
                .filter(|(_, e)| matches(e))
                .map(|(id, _)| id)
                .collect()
        };
        let named = matching(|e| e.get("targetname"));
        if !named.is_empty() {
            return named;
        }
        // CEventQueue::ServiceEvents: a target that names no entity is taken as a classname.
        matching(|e| Some(e.class()))
    }

    pub fn send(&mut self, id: usize, input: &str, parameter: &str) {
        self.send_delayed(id, input, parameter, 0.);
    }

    /// An input to an entity by id after `delay` seconds.
    pub fn send_delayed(&mut self, id: usize, input: &str, parameter: &str, delay: f64) {
        self.sequence += 1;
        self.queue.push(Pending {
            due: self.time + delay,
            sequence: self.sequence,
            target: format!("#{id}"),
            input: input.into(),
            parameter: parameter.into(),
            caller: id,
            activator: usize::MAX,
            opener: None,
        });
    }

    /// AdvancePath: `who` passes a path corner, which hears of it by its own InPass input.
    pub fn pass_corner(&mut self, corner: usize, who: usize) {
        self.send(corner, "InPass", "");
        if let Some(pending) = self.queue.last_mut() {
            pending.activator = who;
        }
    }

    /// Console input uses the normal deferred I/O queue and target-name matching.
    pub fn send_named(&mut self, target: &str, input: &str, parameter: &str, delay: f64) -> bool {
        if target.is_empty()
            || input.is_empty()
            || !delay.is_finite()
            || delay < 0.
            || !(self.time + delay).is_finite()
        {
            return false;
        }
        self.sequence += 1;
        self.queue.push(Pending {
            due: self.time + delay,
            sequence: self.sequence,
            target: target.into(),
            input: input.into(),
            parameter: parameter.into(),
            caller: usize::MAX,
            activator: usize::MAX,
            opener: None,
        });
        true
    }

    /// An NPC blocked by a closed door opens it away from itself; locked doors stay shut.
    pub fn npc_open_door(&mut self, world: &World, id: usize, opener: Vec3) {
        let Some(state) = self.states.get(id) else {
            return;
        };
        if state.killed || state.locked || state.target >= 1. {
            return;
        }
        match self.ent(world, id).class() {
            "prop_door_rotating" => self.use_with_opener(world, id, Some(opener)),
            "func_door" | "func_door_rotating" => self.send(id, "Open", ""),
            _ => {}
        }
    }

    pub fn use_entity(&mut self, world: &World, id: usize) {
        self.use_with_opener(world, id, None);
    }

    pub fn use_entity_at(&mut self, world: &World, id: usize, player_origin: Vec3) {
        self.use_with_opener(world, id, Some(player_origin));
    }

    fn use_with_opener(&mut self, world: &World, id: usize, opener: Option<Vec3>) {
        let Some(entity) = world.entities.get(id) else {
            return;
        };
        if entity.class() == "prop_door_rotating" {
            self.use_prop_door(world, id, opener);
        } else if matches!(entity.class(), "func_door" | "func_door_rotating") {
            if self.states[id].locked {
                self.locked_use(world, id);
            } else {
                self.send(id, "Toggle", "");
            }
        } else if super::buttons::is_button(entity.class()) {
            self.use_button(world, id, usize::MAX);
        } else if crate::func_tank::CLASSES.contains(&entity.class()) {
            self.use_tank(world, id);
        } else if !self.vehicles.board(id) && !self.try_car(id) {
            self.prop_player_used(world, id);
        }
    }

    /// CPhysicsProp::Use and CPhysBox::Use by the player: OnPlayerUse with
    /// SF_PHYSPROP_ENABLE_PICKUP_OUTPUT (256) or the box's (0x80000), before the pickup attempt.
    pub fn prop_player_used(&mut self, world: &World, id: usize) {
        if world.entities.get(id).is_some_and(|e| {
            let flags = number(e, "spawnflags", 0.) as u32;
            is_breakable_prop(e.class()) && flags & 256 != 0
                || e.class() == "func_physbox" && flags & 0x8_0000 != 0
        }) {
            self.fire(id, "OnPlayerUse", usize::MAX);
        }
    }

    /// CPhysicsProp / CPhysBox::OnPhysGunPickup outputs for a player pickup (+USE),
    /// a gravity gun pickup or a punt (activator: the player).
    pub fn prop_physgun_pickup(&mut self, world: &World, id: usize, reason: PhysGunPickup) {
        let class = world.entities.get(id).map_or("", |e| e.class());
        if !is_breakable_prop(class) && class != "func_physbox" {
            return;
        }
        self.physics_attackers.insert(id, self.time);
        self.fire(id, "OnPhysGunPickup", usize::MAX);
        match reason {
            PhysGunPickup::Cannon => self.fire(id, "OnPhysGunOnlyPickup", usize::MAX),
            PhysGunPickup::Punt => self.fire(id, "OnPhysGunPunt", usize::MAX),
            PhysGunPickup::Player => {}
        }
        if class != "func_physbox" && reason != PhysGunPickup::Punt {
            self.fire(id, "OnPlayerPickup", usize::MAX);
        }
        if class == "item_item_crate" {
            self.crate_physgun_pickup(world, id, reason);
        }
    }

    /// OnPhysGunDrop (+USE drop or throw, gravity gun drop or launch).
    pub fn prop_physgun_drop(&mut self, world: &World, id: usize) {
        let class = world.entities.get(id).map_or("", |e| e.class());
        if is_breakable_prop(class) || class == "func_physbox" {
            self.physics_attackers.insert(id, self.time);
            self.fire(id, "OnPhysGunDrop", usize::MAX);
        }
    }

    /// CBreakableProp::HasPhysicsAttacker(dt): the player while the last physgun/+USE
    /// pickup or drop is at most `window` seconds old.
    pub fn physics_attacker(&self, id: usize, window: f64) -> crate::projectiles::Attacker {
        match self.physics_attackers.get(&id) {
            Some(at) if self.time - window <= *at => crate::projectiles::Attacker::Player,
            _ => crate::projectiles::Attacker::None,
        }
    }

    pub(super) fn deliver(&mut self, world: &World, id: usize, p: &Pending, player_feet: Vec3) {
        if id >= self.states.len() {
            inputs::deliver_player(self, world, id, p, player_feet);
            return;
        }
        if self.states[id].killed {
            return;
        }
        self.count_input(p);
        let e = self.ent(world, id);
        let class = e.class();
        let input = p.input.to_lowercase();
        let value = p.parameter.parse::<f32>().unwrap_or(0.);
        if self
            .monitors
            .input(world, &self.states, id, &input, &p.parameter, self.time)
        {
            return;
        }
        if class == "env_global" && self.globals.input(e, &input, &p.parameter).0 {
            return;
        }
        // AI inputs (step 14): npc_metropolice SetPoliceGoal / baton inputs and the
        // ai_goal_police knock-out switches go to the AI runtime.
        if matches!(class, "npc_maker" | "npc_template_maker") {
            self.maker_inputs.push((id, input, p.parameter.clone()));
            return;
        }
        if is_ai_input(class, &input) {
            self.ai_inputs
                .push((id, input, p.parameter.clone(), p.activator));
            return;
        }
        let (npc, physics_prop) = (class.starts_with("npc_"), is_breakable_prop(class));
        if (npc || physics_prop) && self.ignite_input(world, id, npc, &input, &p.parameter) {
            return;
        }
        let delivery = inputs::Delivery {
            world,
            id,
            pending: p,
            player_feet,
            entity: e,
            class,
            input: &input,
            value,
        };
        if inputs::handler(class).is_some_and(|handle| handle(self, &delivery)) {
            return;
        }
        // Inputs every entity takes.
        match input.as_str() {
            // CBaseEntity::InputAddOutput, keyvalue form ("key value"). The output-connection
            // form ("Output target:input:param:delay:times") is not supported.
            "addoutput" if !p.parameter.contains(':') => {
                match p.parameter.trim().split_once(char::is_whitespace) {
                    Some((key, value)) => self.set_keyvalue(id, key, value),
                    None => self.unsupported_input(class, "AddOutput:malformed"),
                }
            }
            "setdamagefilter" => self.set_keyvalue(id, "damagefilter", &p.parameter),
            "setlightingorigin" | "setlightingoriginhack" => {
                crate::lighting_origins::input(self, world, id, &input, &p.parameter);
            }
            "kill" => self.remove(id),
            "killhierarchy" => self.kill_hierarchy(id),
            "fireuser1" | "fireuser2" | "fireuser3" | "fireuser4" => {
                self.fire(id, &format!("OnUser{}", &input[8..]), p.activator);
            }
            "enable" => {
                self.states[id].enabled = true;
                if matches!(class, "func_brush" | "func_monitor") {
                    self.states[id].visible = true;
                }
                if class == "logic_timer" {
                    self.states[id].timer_at = self.time + self.timer_interval(e);
                } else {
                    self.states[id].timer_at =
                        self.time + number(e, "RefireTime", 1.).max(0.015) as f64;
                }
            }
            "disable" => {
                self.states[id].enabled = false;
                if matches!(class, "func_brush" | "func_monitor") {
                    self.states[id].visible = false;
                }
            }
            "toggleenabled" if class.starts_with("env_soundscape") => {
                self.states[id].enabled = !self.states[id].enabled;
            }
            "toggle" => {
                self.states[id].enabled = !self.states[id].enabled;
                if matches!(class, "func_brush" | "func_monitor") {
                    self.states[id].visible = self.states[id].enabled;
                }
            }
            "turnon" | "turnoff" => self.states[id].visible = input == "turnon",
            // CBaseAnimating writes m_nBody itself, not one group of it.
            "setbodygroup" => _ = self.bodies.insert(id, value as i32),
            "setparent" => {
                let mut lookup = p.clone();
                lookup.target = p.parameter.clone();
                match self.targets(world, &lookup).first() {
                    Some(&parent) if !p.parameter.is_empty() && parent != id => {
                        self.set_parent(world, id, parent, None, true)
                    }
                    _ => self.states[id].parent = None,
                }
            }
            "setparentattachment" | "setparentattachmentmaintainoffset" => {
                // CBaseEntity::InputSetParentAttachment needs an existing parent; without
                // MaintainOffset the child moves onto the attachment.
                if let Some(parent) = self.states[id].parent.as_ref().map(|p| p.entity) {
                    let keep = input == "setparentattachmentmaintainoffset";
                    self.set_parent(world, id, parent, Some(p.parameter.clone()), keep);
                }
            }
            "clearparent" => self.states[id].parent = None,
            "lock" | "unlock" => self.states[id].locked = input == "lock",
            "firetimer" => self.fire(id, "OnTimer", p.activator),
            // InputSetHealth lowers health through TakeDamage(DMG_GENERIC): to zero or
            // below, the NPC dies like any other damage (Event_Killed, ragdoll).
            "sethealth" if class.starts_with("npc_") && value <= 0. => {
                let origin = self.states[id].origin;
                self.entity_damage.push(crate::projectiles::Damage {
                    target: crate::projectiles::DamageTarget::Entity(id),
                    amount: 1e9,
                    kind: 0,
                    dissolve: false,
                    direction: Vec3::ZERO,
                    origin,
                    attacker: crate::projectiles::Attacker::None,
                });
            }
            "sethealth" if class.starts_with("npc_") => self.states[id].value = value,
            "setdefaultanimation" if class.starts_with("prop_dynamic") => {
                // CDynamicProp stores the name without restarting or validating the active clip.
                self.states[id].default_animation = p.parameter.clone();
            }
            "setanimation" if class.starts_with("prop_dynamic") || class.starts_with("npc_") => {
                self.set_animation(world, id, &p.parameter);
            }
            _ => self.unsupported_input(class, &p.input),
        }
    }

    /// CBaseAnimating::InputIgnite (Ignite(30)) / InputIgniteLifetime(seconds) on NPCs and
    /// physics props; a zombie's Ignite caps its health to about ten seconds of burning
    /// (CNPC_BaseZombie::Ignite). False for any other input.
    fn ignite_input(
        &mut self,
        world: &World,
        id: usize,
        npc: bool,
        input: &str,
        value: &str,
    ) -> bool {
        let lifetime = match input {
            "ignite" => 30.,
            "ignitelifetime" => value.trim().parse::<f32>().unwrap_or(30.),
            _ => return false,
        };
        if npc {
            self.ignite_npc(world, id, lifetime, true);
            return true;
        }
        let origin = self.states.get(id).map_or(Vec3::ZERO, |s| s.origin);
        let now = self.time;
        let interactions = crate::fire::Interactions {
            flammable: true,
            ..Default::default()
        };
        let at = origin + Vec3::Z * 36.;
        self.fires.ignite(id, interactions, lifetime, 16., at, now);
        true
    }

    pub(crate) fn fire_value(&mut self, id: usize, name: &str, value: f32, activator: usize) {
        self.fire_text(id, name, &value.to_string(), activator);
    }

    /// An output that carries a value: connections without a parameter of their own pass it on.
    pub(crate) fn fire_text(&mut self, id: usize, name: &str, value: &str, activator: usize) {
        let before = self.sequence;
        self.fire(id, name, activator);
        for p in self
            .queue
            .iter_mut()
            .filter(|p| p.sequence > before && p.parameter.is_empty())
        {
            p.parameter = value.into();
        }
    }

    /// One draw from the scene's own random numbers: low..high.
    pub(crate) fn random_range(&mut self, low: f32, high: f32) -> f32 {
        self.random = self
            .random
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1);
        let unit = (self.random >> 40) as f32 / (1u64 << 24) as f32;
        low + (high - low) * unit
    }

    /// CTimerEntity::ResetTimer: RandomFloat(LowerRandomBound, UpperRandomBound) with
    /// UseRandomTime, else RefireTime (at least LOGIC_TIMER_MIN_INTERVAL 0.01).
    pub(super) fn timer_interval(&mut self, e: &modkit_core::Entity) -> f64 {
        if number(e, "UseRandomTime", 0.) != 0. {
            let (low, high) = (
                number(e, "LowerRandomBound", 0.),
                number(e, "UpperRandomBound", 0.),
            );
            f64::from(self.random_range(low, high)).max(0.015)
        } else {
            number(e, "RefireTime", 1.).max(0.01).max(0.015) as f64
        }
    }

    pub fn unsupported_input(&mut self, class: &str, input: &str) {
        let key = format!("{class}.{input}");
        *self.diagnostics.unsupported.entry(key.clone()).or_default() += 1;
        if self.unsupported.insert(key.clone()) {
            eprintln!("Unimplemented entity input: {key}");
        }
    }
}

impl Scene {
    pub(super) fn remove(&mut self, id: usize) {
        let state = &mut self.states[id];
        (state.killed, state.visible, state.enabled) = (true, false, false);
    }

    /// CBaseEntity::InputKillHierarchy: the entity and everything parented to it.
    fn kill_hierarchy(&mut self, id: usize) {
        let mut parents = vec![id];
        while let Some(parent) = parents.pop() {
            self.remove(parent);
            parents.extend((0..self.states.len()).filter(|&child| {
                let state = &self.states[child];
                !state.killed && state.parent.as_ref().is_some_and(|p| p.entity == parent)
            }));
        }
    }

    /// Delivers an event to its targets; a Kill whose target names no entity may name an
    /// NPC's weapon.
    pub(super) fn deliver_all(
        &mut self,
        world: &World,
        targets: Vec<usize>,
        p: &Pending,
        player_feet: Vec3,
    ) {
        if targets.is_empty() {
            self.kill_npc_weapon(world, p);
        }
        for id in targets {
            // AcceptInput's developer-2 line: only an existing entity takes the input.
            let exists = (id >= self.states.len() || !self.states[id].killed)
                && p.input != super::sequences::SCRIPT_THINK;
            if let Some(trace) = self.io_trace.as_mut().filter(|_| exists) {
                trace.record_input(self.time, (p.caller, id), &p.input, &p.parameter);
            }
            self.deliver(world, id, p, player_feet);
        }
    }

    /// GiveWeapon and spawn equipment name an NPC's weapon `<npc name>_weapon`: a Kill sent to
    /// that name removes the NPC's weapon (the AI runtime's `killweapon`).
    fn kill_npc_weapon(&mut self, world: &World, p: &Pending) {
        if !p.input.eq_ignore_ascii_case("kill") {
            return;
        }
        let lower = p.target.to_ascii_lowercase();
        let Some(owner) = lower.strip_suffix("_weapon").filter(|o| !o.is_empty()) else {
            return;
        };
        let npc = world.entities.iter().position(|e| {
            e.class().starts_with("npc_")
                && e.get("targetname")
                    .is_some_and(|n| n.eq_ignore_ascii_case(owner))
        });
        if let Some(id) = npc.filter(|&id| !self.states[id].killed) {
            self.ai_inputs
                .push((id, "killweapon".into(), String::new(), p.activator));
        }
    }
}

impl Scene {
    /// KeyValue on an entity at runtime: an override that the readers of keys ask first (the
    /// physdamagescale of impacts and damage filters do so far).
    fn set_keyvalue(&mut self, id: usize, key: &str, value: &str) {
        let key = (id, key.to_lowercase());
        self.keyvalue_overrides
            .insert(key, value.trim().to_string());
    }

    /// One delivered entity input (a scripted_sequence's search think is not one).
    fn count_input(&mut self, p: &Pending) {
        if p.input != super::sequences::SCRIPT_THINK {
            self.diagnostics.inputs_delivered += 1;
        }
    }
}

/// Whether an input belongs to the AI runtime (`Scene::ai_inputs`).
fn is_ai_input(class: &str, input: &str) -> bool {
    let everybodys = ["forgetentity", "updateenemymemory", "setrelationship"];
    if class.starts_with("npc_") && everybodys.contains(&input) {
        return true;
    }
    match class {
        "npc_metropolice" => matches!(
            input,
            "setpolicegoal" | "activatebaton" | "enablemanhacktoss" | "disablemanhacktoss"
        ),
        "ai_goal_police" => matches!(input, "enableknockout" | "disableknockout"),
        "npc_combine_camera" => matches!(input, "setangry" | "setidle"),
        "npc_barnacle" => matches!(input, "droptongue" | "setdroptonguespeed" | "letgo"),
        "npc_citizen" | "npc_barney" | "npc_alyx" => input == "giveweapon",
        "npc_crow" | "npc_pigeon" | "npc_seagull" => input == "flyaway",
        "npc_manhack" => matches!(input, "unpack" | "disableswarm"),
        "npc_cscanner" => matches!(
            input,
            "inspecttargetphoto"
                | "inspecttargetspotlight"
                | "setfollowtarget"
                | "clearfollowtarget"
                | "setdistanceoverride"
                | "inputshouldinspect"
                | "disablespotlight"
        ),
        "ai_goal_assault" => matches!(
            input,
            "activate" | "deactivate" | "beginassault" | "updateactors"
        ),
        "ai_goal_standoff" => matches!(
            input,
            "activate" | "deactivate" | "setaggressiveness" | "updateactors"
        ),
        "ai_battle_line" => matches!(input, "activate" | "deactivate"),
        "ai_ally_manager" => matches!(input, "replenish" | "setmaxallies" | "setmaxmedics"),
        "aiscripted_schedule" => matches!(input, "startschedule" | "stopschedule"),
        "ai_goal_actbusy" => matches!(
            input,
            "activate"
                | "deactivate"
                | "forcenpctoactbusy"
                | "forcethisnpctoactbusy"
                | "forcethisnpctoleave"
                | "setbusysearchrange"
        ),
        "ai_goal_actbusy_queue" => matches!(
            input,
            "activate"
                | "deactivate"
                | "forcenpctoactbusy"
                | "forcethisnpctoactbusy"
                | "forcethisnpctoleave"
                | "setbusysearchrange"
                | "movequeueup"
                | "playerstartedblocking"
                | "playerstoppedblocking"
        ),
        "info_node_link" | "info_node_link_controller" => matches!(input, "turnon" | "turnoff"),
        "info_node_hint" => matches!(input, "enablehint" | "disablehint"),
        "ai_relationship" => matches!(input, "applyrelationship" | "revertrelationship"),
        "ai_changehintgroup" => input == "activate",
        "ai_script_conditions" => matches!(input, "enable" | "disable"),
        _ => false,
    }
}
