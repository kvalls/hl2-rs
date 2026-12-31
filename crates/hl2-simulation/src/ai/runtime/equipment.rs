//! Actors and their weapons: creating an actor for an entity, equipping it, shot regulators
//! and weapon definitions.

use super::super::bird::Kind;
use super::super::manhack::SF_PACKED_UP;
use super::{
    headcrab, humanoid, is_elite_model, zombie, AiActor, AiClass, AiNpc, AiRuntime, Headcrab,
    Humanoid, Metropolice, PlayerState, Zombie, COP_CHATTER_ASK_QUESTION, PLAYER, SF_NPC_GAG,
    THINK_INTERVAL,
};
use crate::entities::Scene;
use crate::npc_weapons;
use crate::npc_weapons::NpcWeapon;
use crate::npc_weapons::NpcWeaponDef;
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

/// The NPC waits for a script to take it.
pub(super) const SF_NPC_WAIT_FOR_SCRIPT: u32 = 128;

/// StartNPC: placed to wait for a script, an NPC does nothing of its own until one takes it or it
/// is hurt. A packed manhack knows its own way of waiting.
fn wait_for_script(npc: &mut AiNpc, spawnflags: u32, manhack: bool) {
    let packed = manhack && spawnflags & SF_PACKED_UP != 0;
    if spawnflags & SF_NPC_WAIT_FOR_SCRIPT != 0 && !packed {
        npc.force_schedule("SCHED_WAIT_FOR_SCRIPT");
    }
}

impl AiRuntime {
    /// A uniform value in [-1, 1) from the AI's stream (shot spread, blood noise).
    /// The world model of an NPC's active weapon (CBaseCombatWeapon::Equip follows the
    /// owner bone-merged), lowercase; None when unarmed.
    /// The NPC's active weapon class (an AI actor's or a held weapon).
    pub fn weapon_class(&self, id: usize) -> Option<String> {
        self.actors
            .get(&id)
            .and_then(|a| a.weapon.as_ref())
            .or_else(|| self.held_weapons.get(&id))
            .map(|w| w.class.clone())
    }
    /// Where an NPC's muzzle flash shows: on its weapon's attachment, else on its own body.
    pub fn muzzle_frame(
        &self,
        world: &World,
        scene: &Scene,
        id: usize,
        attachment: &str,
    ) -> Option<glam::Mat4> {
        if let Some(model) = self.weapon_world_model(id) {
            let key = format!("{model}#0");
            return scene.merged_attachment_frame(world, id, &key, Some(attachment), 1);
        }
        let frames = scene.attachment_frames(world, id, &[attachment]);
        frames.first().copied().flatten()
    }

    pub fn weapon_world_model(&self, id: usize) -> Option<String> {
        // CFuncTank::StartControl holsters the gunner's weapon.
        let gunner = self.actors.get(&id).and_then(|a| a.class.gunner());
        if gunner.is_some_and(|g| g.mounted) {
            return None;
        }
        let class = &self
            .actors
            .get(&id)
            .and_then(|a| a.weapon.as_ref())
            .or_else(|| self.held_weapons.get(&id))?
            .class;
        self.weapon_model(class)
    }

    /// A weapon class's world model, lowercase.
    pub fn weapon_model(&self, class: &str) -> Option<String> {
        self.weapon_defs
            .get(class)
            .map(|d| d.world_model.to_lowercase())
            .filter(|m| !m.is_empty())
    }

    /// A humanoid actor's class state from its entity (spawn keyvalues).
    fn humanoid_for(
        kind: humanoid::Kind,
        e: &modkit_core::Entity,
        flags: u32,
        armed: bool,
        id: usize,
    ) -> Humanoid {
        let mut h = Humanoid::new(kind, armed, 0x6a09_e667_f3bc_c909 ^ id as u64);
        h.grenades = e
            .get("NumGrenades")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        h.elite = kind == humanoid::Kind::Combine && is_elite_model(e.get("model"));
        h.train = humanoid::train::TrainRide::at_spawn(e);
        // Citizens carry follow state from spawn (autosquad timers);
        // SF_CITIZEN_FOLLOW (1<<16) makes it follow without membership
        // (CNPC_Citizen::Spawn).
        if kind == (humanoid::Kind::Companion { citizen: true }) {
            h.follow = Some(humanoid::follow::Follow {
                never_leave: e
                    .get("neverleaveplayersquad")
                    .is_some_and(|v| v.trim() == "1"),
                sf_follow: flags & super::squads::SF_CITIZEN_FOLLOW != 0,
                not_commandable: flags & super::squads::SF_CITIZEN_NOT_COMMANDABLE != 0,
                medic: flags & super::squads::SF_CITIZEN_MEDIC != 0,
                ..Default::default()
            });
        }
        h
    }

    /// The AI actor of an entity whose class has a behavior (npc_metropolice and the
    /// humanoids).
    pub(super) fn actor_for(
        id: usize,
        e: &modkit_core::Entity,
        defs: &BTreeMap<String, NpcWeaponDef>,
    ) -> Option<AiActor> {
        let kind = humanoid::Kind::for_class(e.class());
        let zombie = zombie::Kind::for_class(e.class());
        let crab = headcrab::is_headcrab_class(e.class());
        let bird = Kind::for_class(e.class());
        let scanner = e.class() == "npc_cscanner";
        let blade = e.class() == "npc_manhack";
        let other =
            kind.is_none() && zombie.is_none() && !crab && bird.is_none() && !scanner && !blade;
        if e.class() != "npc_metropolice" && other {
            return None;
        }
        let flags: u32 = e
            .get("spawnflags")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let weapon = Self::equip(e.class(), e.get("additionalequipment").unwrap_or(""), defs);
        let baton = weapon
            .as_ref()
            .is_some_and(|w| w.class == "weapon_stunstick");
        let mut npc = AiNpc::new(id);
        wait_for_script(&mut npc, flags, blade);
        npc.shot_regulator = Self::regulator(e.class(), weapon.as_ref(), defs, id);
        let class = match kind {
            _ if crab => AiClass::Headcrab(Box::new(Headcrab::for_class(e.class()))),
            _ if bird.is_some() => super::birds::class_for(e, bird.unwrap_or(Kind::Crow), id),
            _ if scanner => super::scanners::class_for(e, flags & SF_NPC_GAG != 0, id),
            _ if blade => super::manhacks::class_for(flags, id),
            _ if zombie.is_some() => {
                let mut z = Zombie::new(
                    zombie.unwrap_or(zombie::Kind::Classic),
                    flags & SF_NPC_GAG != 0,
                    0x3c6e_f372_fe94_f82b ^ id as u64,
                );
                z.torso = e.class().ends_with("_torso");
                AiClass::Zombie(Box::new(z))
            }
            Some(kind) => AiClass::Humanoid(Box::new(Self::humanoid_for(
                kind,
                e,
                flags,
                weapon.is_some(),
                id,
            ))),
            None => AiClass::Metropolice(Box::new(Metropolice::of(e, flags, baton))),
        };
        Some(AiActor {
            npc,
            class,
            next_think: 0.,
            last_think: 0.,
            decisions: super::decisions::DecisionClock::new(e, flags),
            sleep: super::sleep::Sleep::new(e, flags),
            weapon,
            player_disposition: None,
            origin: [0.; 3],
            yaw: 0.,
            damaged_by: None,
            damage_taken: 0.,
            largest_hit: 0.,
            damaged_by_player: false,
            goal: None,
            events_until: 0.,
            events_sequence: None,
            idle_angry: false,
            think_dt: THINK_INTERVAL as f32,
            aims_gun: aims_gun(kind, e.class(), flags),
            move_shoot: Default::default(),
            move_regulator: None,
            move_fire: 0,
            stop_move_shoot: None,
            pain_memory: 0,
            next_pain_sound: 0.,
            next_lost_sound: 0.,
            enemy_eluded: false,
            death_spoken: false,
            squad_name: e
                .get("squadname")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            squad: None,
            squad_new_enemy: false,
            choose: Default::default(),
            idle_chatter: COP_CHATTER_ASK_QUESTION,
            harassed: false,
            next_idle_decision: 0.,
            attention: super::awake::Attention::new(flags),
            fall: None,
            fall_owner: None,
            panic_locomotion: false,
        })
    }

    /// The NumGrenades keyvalue of a spawned CNPC_Combine (F4; DESIGN 14r would set it
    /// on the new entity before Spawn). Other classes ignore it.
    pub fn set_grenades(&mut self, id: usize, grenades: i32) {
        if let Some(AiClass::Humanoid(h)) = self.actors.get_mut(&id).map(|a| &mut a.class) {
            if h.kind == humanoid::Kind::Combine {
                h.grenades = grenades.max(0);
            }
        }
    }

    /// CAI_BaseNPC::Spawn: `additionalequipment` (not empty or "0") becomes the active
    /// weapon for classes with bits_CAP_USE_WEAPONS (Weapon_Equip; Spawn does not run
    /// Weapon_CanUse).
    pub(super) fn equip(
        class: &str,
        equipment: &str,
        defs: &BTreeMap<String, NpcWeaponDef>,
    ) -> Option<NpcWeapon> {
        let equipment = equipment.trim().to_ascii_lowercase();
        if equipment.is_empty() || equipment == "0" || !npc_weapons::uses_weapons(class) {
            return None;
        }
        let def = defs
            .get(&equipment)
            .cloned()
            .or_else(|| npc_weapons::builtin(&equipment))?;
        Some(NpcWeapon::equip(&def))
    }

    /// OnUpdateShotRegulator of `npc_class` for a gun (Reset(true) at equip).
    fn regulator(
        npc_class: &str,
        weapon: Option<&NpcWeapon>,
        defs: &BTreeMap<String, NpcWeaponDef>,
        id: usize,
    ) -> Option<npc_weapons::ShotRegulator> {
        let class = &weapon?.class;
        let spec = defs
            .get(class)
            .cloned()
            .or_else(|| npc_weapons::builtin(class))?
            .fire?;
        // CNPC_Combine never adds bits_CAP_USE_SHOT_REGULATOR: its TASK_RANGE_ATTACK1
        // fires GetRandomBurst() shots itself (Humanoid::start_task).
        if npc_class.eq_ignore_ascii_case("npc_combine_s") {
            return None;
        }
        let rule = match (npc_class, class.as_str()) {
            ("npc_metropolice", "weapon_pistol") => npc_weapons::RegulatorRule::MetropolicePistol,
            ("npc_citizen" | "npc_barney" | "npc_alyx", _) => {
                npc_weapons::RegulatorRule::PlayerCompanion
            }
            _ => npc_weapons::RegulatorRule::Weapon,
        };
        Some(npc_weapons::ShotRegulator::for_weapon(
            &spec,
            rule,
            0.,
            0x2545_f491_4f6c_dd1d ^ id as u64,
        ))
    }

    pub(super) fn weapon_def(&self, class: &str) -> Option<NpcWeaponDef> {
        self.weapon_defs
            .get(class)
            .cloned()
            .or_else(|| npc_weapons::builtin(class))
    }

    /// Weapon_ShootPosition (m_HackedGunPos (0, 0, 55) of npc_metropolice) and the
    /// GetActualShootPosition target: the enemy's last known position plus its noisy
    /// BodyTarget offset (player: view offset x U(0.7, 1); NPC: the bell curve from the
    /// low body point to the eyes), and the seconds since the enemy became valid.
    pub(super) fn weapon_aim(
        &mut self,
        id: usize,
        (world, scene): (&World, &Scene),
        player: PlayerState,
        now: f64,
    ) -> Option<(Vec3, Vec3, f32)> {
        let actor = &self.actors[&id];
        let enemy = actor.npc.enemy?;
        let memory = actor.npc.enemies.find(Some(enemy)).cloned();
        let shoot = scene.states[id].origin + Vec3::Z * 55.;
        let since_valid = memory.as_ref().map_or(0., |m| (now - m.time_valid) as f32);
        let target = if enemy == PLAYER {
            let feet = memory.map_or(player.feet, |m| m.last_known);
            let view = if player.crouched { 28. } else { 64. };
            feet + Vec3::Z * view * (0.7 + 0.3 * self.random())
        } else {
            let origin = super::context::living(scene, enemy)?.origin;
            let feet = memory.map_or(origin, |m| m.last_known);
            let share = 0.5 * self.random() + 0.5 * self.random();
            feet + Vec3::Z * crate::ai_hull::aim_height(world.entities[enemy].class(), share)
        };
        Some((shoot, target, since_valid))
    }

    /// A runtime-spawned entity (DESIGN 14r step 3): give it an AI actor when its
    /// class has a behavior. True when one was added.
    /// Every runtime spawn calls it (also non-AI classes): the sight candidate list is
    /// rebuilt to include the new entity.
    pub fn add_actor(&mut self, id: usize, e: &modkit_core::Entity) -> bool {
        self.npc_ids = None;
        self.busy_hints.extend(super::setup::busy_hint(id, e));
        if e.class() == "ai_goal_actbusy" {
            self.actbusy_ranges.add(id, e);
        }
        if let Some(barnacle) = super::barnacles::BarnacleActor::for_entity(id, e) {
            self.barnacles.insert(id, barnacle);
            return true;
        }
        if let Some(camera) = crate::ai::combine_camera::Camera::for_entity(e) {
            self.applied_relationships.stale = true;
            self.cameras.insert(id, camera);
            return true;
        }
        match Self::actor_for(id, e, &self.weapon_defs) {
            Some(actor) => {
                self.applied_relationships.stale = true;
                self.actors.insert(id, actor);
                true
            }
            None => false,
        }
    }

    /// A spawned NPC's additionalequipment (F4 / npc_create_equipment) through
    /// Weapon_Equip (classes without bits_CAP_USE_WEAPONS get nothing). The cop's baton
    /// exists only with weapon_stunstick; classes without AI here just hold it.
    pub fn set_equipment(&mut self, id: usize, class: &str, equipment: &str) {
        let weapon = Self::equip(class, equipment, &self.weapon_defs);
        let regulator = Self::regulator(class, weapon.as_ref(), &self.weapon_defs, id);
        if let Some(actor) = self.actors.get_mut(&id) {
            match &mut actor.class {
                AiClass::Metropolice(cop) => {
                    cop.has_baton = weapon
                        .as_ref()
                        .is_some_and(|w| w.class == "weapon_stunstick");
                }
                AiClass::Humanoid(h) => h.armed = weapon.is_some(),
                _ => {}
            }
            actor.weapon = weapon;
            actor.npc.shot_regulator = regulator;
        } else if let Some(weapon) = weapon {
            self.held_weapons.insert(id, weapon);
        } else {
            self.held_weapons.remove(&id);
        }
    }

    /// CNPC_PlayerCompanion::InputGiveWeapon: GiveWeapon (Weapon_Create, then Weapon_Equip
    /// replacing the active weapon) at once, except for CLASS_PLAYER_ALLY_VITAL (Barney,
    /// Alyx), whose weapon waits for SCHED_SWITCH_TO_PENDING_WEAPON (not modeled: counted
    /// as an unknown goal). The old weapon's drop and the `<name>_weapon` name are not in.
    pub(super) fn give_weapon(
        &mut self,
        controller: &mut crate::npc::Controller,
        id: usize,
        class: &str,
        weapon: &str,
    ) {
        let weapon = weapon.trim();
        if matches!(class, "npc_barney" | "npc_alyx") {
            *self
                .diagnostics
                .unknown_goals
                .entry(format!("GiveWeapon pending {weapon}"))
                .or_default() += 1;
            return;
        }
        if Self::equip(class, weapon, &self.weapon_defs).is_none() {
            *self
                .diagnostics
                .unknown_goals
                .entry(format!("GiveWeapon {weapon}"))
                .or_default() += 1;
            return;
        }
        self.set_equipment(id, class, weapon);
        self.follow_weapon_locomotion(controller, id);
    }

    /// A Kill of `<npc>_weapon` (entities::io): the NPC holds nothing.
    pub(super) fn kill_weapon(
        &mut self,
        controller: &mut crate::npc::Controller,
        id: usize,
        class: &str,
    ) {
        self.set_equipment(id, class, "");
        self.follow_weapon_locomotion(controller, id);
    }

    /// NPC_TranslateActivity runs Weapon_TranslateActivity on every movement activity, so
    /// the walk and run follow the weapon held now (weapon_citizensuitcase: ACT_WALK_SUITCASE,
    /// luggage_walk_all); the unarmed variant when the model has none for it.
    fn follow_weapon_locomotion(&self, controller: &mut crate::npc::Controller, id: usize) {
        let weapon = self
            .actors
            .get(&id)
            .and_then(|a| a.weapon.as_ref())
            .or_else(|| self.held_weapons.get(&id))
            .map_or("", |w| w.class.as_str());
        if !controller.set_locomotion(id, weapon) {
            controller.set_locomotion(id, "");
        }
    }

    /// The weapons `class` can be given on a model with `activities` (upper case):
    /// bits_CAP_USE_WEAPONS and Weapon_CanUse over the installed weapon definitions.
    pub fn usable_weapons(
        &self,
        class: &str,
        activities: &std::collections::BTreeSet<String>,
    ) -> Vec<String> {
        npc_weapons::usable_weapons(class, activities, &self.weapon_defs)
    }
}

/// bits_CAP_AIM_GUN: CNPC_Combine always; the companions and cops unless
/// SF_NPC_START_EFFICIENT.
fn aims_gun(kind: Option<humanoid::Kind>, class: &str, spawnflags: u32) -> bool {
    kind == Some(humanoid::Kind::Combine)
        || ((kind.is_some() || class == "npc_metropolice")
            && spawnflags & crate::citizens::SF_NPC_START_EFFICIENT == 0)
}
