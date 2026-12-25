//! Who is at a mounted gun: the player with his Use key, or an NPC the gun calls
//! (CFuncTank's StartControl, StopControl, OnControls and the functions named NPC_).

use super::fire::{barrel_forward, in_line_of_fire};
use super::{
    wake, FuncTank, Orders, Stage, Target, AIM_ASSISTANCE, ALLOW_PLAYER_HITS,
    IGNORE_RANGE_IN_VIEWCONE, NPC_CONTROLLABLE, NPC_SET_CONTROLLER,
};
use crate::entities::{named, number, Scene};
use crate::gameplay::{Inventory, Weapon};
use crate::physics::ProjectileHull;
use crate::sounds::{entity_emitter, SoundRequest};
use glam::Vec3;
use modkit_core::{Entity, World};
use std::collections::BTreeMap;

/// MASK_BLOCKLOS_AND_NPCS.
const SIGHT_AND_NPCS: u32 = 0x1 | 0x40 | 0x4000 | 0x0200_0000;
/// How long a gun that lost its gunner waits before it looks for the next.
const SEARCH_AGAIN: f64 = 5.;

/// Where the player is and looks, and whether he holds the attack key.
#[derive(Clone, Copy, Debug, Default)]
pub struct Operator {
    pub feet: Vec3,
    pub eye: Vec3,
    pub direction: Vec3,
    pub dead: bool,
    pub attack: bool,
}

/// Who holds a gun, or is on his way to it (m_hController).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gunner {
    Player,
    Npc(usize),
}

/// A gun that wants a gunner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    /// FindNPCToManTank: this one, else the nearest.
    Named(String),
    /// NPC_FindController.
    Nearest,
}

/// A gun's place for a gunner, and who has it.
#[derive(Clone, Debug)]
pub struct Crew {
    pub gunner: Option<Gunner>,
    /// He is at the controls (SF_TANK_PLAYER or SF_TANK_NPC), not only on his way.
    pub manned: bool,
    /// m_bShouldFindNPCs.
    pub(super) wants_npcs: bool,
    pub(super) next_search: f64,
    /// `npc_man_point` and `control_volume`.
    man_point: String,
    volume: String,
    /// `playerlocktimebeforefire`, `playergraceperiod` and `ignoregraceupto`.
    lock_time: f32,
    grace: f32,
    grace_ignored: f32,
    saw_other: f64,
    /// The NPC gunner's enemy.
    pub enemy: Option<Target>,
    /// Where he looks without one (m_vecNPCIdleTarget).
    pub idle: Option<Vec3>,
}

impl Crew {
    pub(super) fn for_entity(e: &Entity) -> Self {
        let text = |name: &str| e.get(name).unwrap_or("").trim().to_owned();
        Self {
            gunner: None,
            manned: false,
            wants_npcs: true,
            next_search: 1.,
            man_point: text("npc_man_point"),
            volume: text("control_volume"),
            lock_time: number(e, "playerlocktimebeforefire", 0.),
            grace: number(e, "playergraceperiod", 0.),
            grace_ignored: number(e, "ignoregraceupto", 0.),
            saw_other: 0.,
            enemy: None,
            idle: None,
        }
    }

    /// The NPC who holds it or is on his way.
    pub fn npc(&self) -> Option<usize> {
        match self.gunner? {
            Gunner::Npc(npc) => Some(npc),
            Gunner::Player => None,
        }
    }
}

impl FuncTank {
    /// NPC_FindController's first rule: the gun calls whoever is near.
    pub fn calls_anyone(&self) -> bool {
        self.flags & (NPC_CONTROLLABLE | NPC_SET_CONTROLLER) == NPC_CONTROLLABLE
    }

    /// InputFindNPCToManTank's: NPCs may take it, at least the ones the map names.
    pub fn takes_npcs(&self) -> bool {
        self.flags & (NPC_CONTROLLABLE | NPC_SET_CONTROLLER) != 0
    }

    /// NPC_FindManPoint; a gun without one sends its gunner to the world's origin.
    pub fn man_point(&self, world: &World, scene: &Scene) -> Vec3 {
        named(world, &self.crew.man_point).map_or(Vec3::ZERO, |n| scene.states[n].origin)
    }

    /// Someone is on his way; the gun is his until he gives up.
    pub fn expect(&mut self, npc: usize) {
        self.crew.gunner = Some(Gunner::Npc(npc));
        self.crew.manned = false;
    }

    /// NPC_InterruptRoute: whoever was on his way does not come; the next in five seconds.
    pub fn give_up(&mut self, now: f64) {
        self.crew.gunner = None;
        self.crew.manned = false;
        self.crew.next_search = wake(now, SEARCH_AGAIN);
        self.next_think = self.crew.next_search;
    }

    /// StartControl: false when someone else has the gun.
    pub fn start_control(&mut self, id: usize, gunner: Gunner, scene: &mut Scene) -> bool {
        if self.crew.gunner.is_some_and(|held| held != gunner) {
            return false;
        }
        self.crew.gunner = Some(gunner);
        self.crew.manned = true;
        self.crew.enemy = None;
        scene.sounds.push(SoundRequest {
            emitter: Some(entity_emitter(id)),
            origin: Some(scene.states[id].origin),
            .."Func_Tank.BeginUse".into()
        });
        self.next_think = wake(scene.time, 0.1);
        let output = match gunner {
            Gunner::Player => "OnGotPlayerController",
            Gunner::Npc(_) => "OnGotController",
        };
        scene.fire(id, output, id);
        true
    }

    /// StopControl: the gun is free, stands still and thinks again in five seconds if it has
    /// anything to think about.
    pub fn stop_control(&mut self, id: usize, scene: &mut Scene) {
        let Some(gunner) = self.crew.gunner else {
            return;
        };
        let output = match gunner {
            Gunner::Player => "OnLostPlayerController",
            Gunner::Npc(_) => "OnLostController",
        };
        scene.fire(id, output, id);
        self.give_up(scene.time);
        if !self.active() && !self.controllable() {
            self.next_think = f64::MAX;
        }
        self.mount.stop();
    }

    /// Whether the player stands in the volume from which the gun is worked (OnControls). A gun
    /// without a volume is not for him.
    fn at_controls(&self, world: &World, scene: &Scene) -> bool {
        let volume = named(world, &self.crew.volume);
        self.controllable() && volume.is_some_and(|volume| scene.player_touches(volume))
    }

    /// Where the crew wants the barrel to point: the player's crosshair, the gunner's enemy or
    /// where he looks, else straight ahead (CalcPlayerCrosshairTarget, CalcNPCEnemyTarget).
    pub(super) fn crew_target(&mut self, id: usize, stage: &Stage, scene: &Scene) -> Vec3 {
        let parent = self.parent();
        let ahead = |from: Vec3, along: Vec3| {
            let end = from + along * 8192.;
            let keep = |other: usize| other != id && Some(other) != parent;
            let hit = (stage.physics).masked_ray(from, end, SIGHT_AND_NPCS, &keep);
            hit.map_or(end, |hit| hit.position)
        };
        if self.crew.gunner == Some(Gunner::Player) {
            let Operator { eye, direction, .. } = stage.player;
            return ahead(eye + direction * 24., direction);
        }
        let enemy = self.crew.enemy.and_then(|e| stage.place(e, scene));
        if let Some(enemy) = enemy {
            self.crew.idle = Some(enemy.body);
        }
        self.crew.idle.unwrap_or_else(|| {
            let center = super::aim::rotation(0., self.center_yaw);
            let from = scene.states[id].origin + self.mount.barrel;
            ahead(from, center * Vec3::X)
        })
    }

    /// IsEntityInViewCone: whether the gun can be turned to someone's feet, within its range. One
    /// that just had another in view spares the player for `playergraceperiod`, unless he is near.
    pub fn reaches(
        &mut self,
        (world, scene): (&World, &Scene),
        id: usize,
        (target, feet): (Target, Vec3),
    ) -> bool {
        let barrel = self.barrel(world, scene, id).w_axis.truncate();
        let distance = feet.distance(barrel);
        if self.flags & IGNORE_RANGE_IN_VIEWCONE == 0 && !self.in_range(distance) {
            return false;
        }
        let player = target == Target::Player;
        let since_other = (scene.time - self.crew.saw_other) as f32;
        if player && since_other < self.crew.grace && distance > self.crew.grace_ignored {
            return false;
        }
        if !self.mount.reaches(self.angles_to(feet)) {
            return false;
        }
        if !player {
            self.crew.saw_other = scene.time;
        }
        true
    }

    /// HasLOSTo: whether nothing stands between the barrel and someone's body.
    pub fn sees(&self, id: usize, target: Target, stage: &Stage, scene: &Scene) -> bool {
        let Some(place) = stage.place(target, scene) else {
            return false;
        };
        let from = self.barrel(stage.world, scene, id).w_axis.truncate();
        let ignored = [Some(id), self.parent(), target.entity()];
        let keep = |other: usize| !ignored.contains(&Some(other));
        let hit = (stage.physics).masked_ray(from, place.body, SIGHT_AND_NPCS, &keep);
        hit.is_none()
    }

    /// NPC_JustSawPlayer: he comes out of cover, and the gun waits before it fires at him.
    pub fn saw_player(&mut self, now: f64) {
        self.next_attack = now + f64::from(self.crew.lock_time);
    }

    /// NPC_Fire, at every think of a gunner with an enemy: one bullet of his burst, unless a
    /// friend (`friends`: his squad's places) stands in its way. He leaves an empty gun.
    pub fn npc_fire(
        &mut self,
        id: usize,
        stage: &Stage,
        scene: &mut Scene,
        friends: &[Vec3],
        out: &mut Orders,
    ) {
        let Some(npc) = self.crew.npc().filter(|_| self.crew.manned) else {
            return;
        };
        if !self.npc_shot_due(stage.now) {
            return;
        }
        let barrel = self.barrel(stage.world, scene, id);
        let forward = barrel_forward(scene, id);
        let from = barrel.w_axis.truncate();
        let blocked = |friend: &Vec3| in_line_of_fire(from, forward, *friend, self.spread);
        if friends.iter().any(blocked) {
            return;
        }
        self.fire((id, 1), (barrel, forward), scene, out);
        if self.npc_shot_done(stage.now) {
            self.stop_control(id, scene);
            out.dismissed.push(npc);
        }
    }

    /// Whether its gunner's bullets may fly past the player (SF_TANK_ALLOW_PLAYER_HITS).
    pub fn may_hit_player(&self) -> bool {
        self.flags & ALLOW_PLAYER_HITS != 0
    }

    /// The player at the gun (CBasePlayer::PostThink and ControllerPostFrame): he lets go of it
    /// when he dies or leaves its controls, and it fires at its rate while he holds the key.
    pub(super) fn player_tick(
        &mut self,
        id: usize,
        stage: &Stage,
        scene: &mut Scene,
        out: &mut Orders,
    ) {
        if stage.player.dead || !self.at_controls(stage.world, scene) {
            self.stop_control(id, scene);
            return;
        }
        if !stage.player.attack || stage.now < self.next_attack {
            return;
        }
        let barrel = self.barrel(stage.world, scene, id);
        let forward = self.assisted(id, stage, scene, barrel.w_axis.truncate());
        // "to make sure the gun doesn't fire too many bullets": one, below a hundred a second.
        let count = (1. + 0.01 * self.fire_rate) as u32;
        self.fire((id, count), (barrel, forward), scene, out);
        out.noises.push(scene.states[id].origin);
        if self.spend() {
            self.stop_control(id, scene);
            return;
        }
        self.next_attack = stage.now + 1. / f64::from(self.fire_rate.max(0.01));
    }

    /// SF_TANK_AIM_ASSISTANCE: a box along the barrel's line that meets an NPC turns the player's
    /// shot to the middle of him.
    fn assisted(&self, id: usize, stage: &Stage, scene: &Scene, from: Vec3) -> Vec3 {
        let forward = barrel_forward(scene, id);
        if self.flags & AIM_ASSISTANCE == 0 {
            return forward;
        }
        let ignored: Vec<usize> = [Some(id), self.parent()].into_iter().flatten().collect();
        let hull = ProjectileHull::Box(Vec3::splat(8.));
        let end = from + forward * 8192.;
        let hit = (stage.physics).projectile_sweep(from, end, hull, &ignored);
        let npc = hit.map(|hit| hit.entity).filter(|other| {
            let entity = stage.world.entities.get(*other);
            entity.is_some_and(|e| e.class().starts_with("npc_"))
        });
        let middle = npc.and_then(|npc| {
            let state = &scene.states[npc];
            let class = stage.world.entities[npc].class();
            let up = Vec3::Z * crate::ai_hull::center_height(class);
            (!state.dead()).then_some(state.origin + up)
        });
        middle.map_or(forward, |to| (to - from).normalize_or(forward))
    }
}

impl Inventory {
    /// StartControl holsters the player's weapon, and StopControl deploys it again. `held`: what
    /// this last did.
    pub fn hands_on_gun(
        &mut self,
        held: &mut bool,
        weapons: &BTreeMap<String, Weapon>,
        scene: &Scene,
    ) {
        let at_gun = scene.tanks.player_gun().is_some();
        if std::mem::replace(held, at_gun) == at_gun {
            return;
        }
        if at_gun {
            self.holster_hooks(weapons, scene.time);
        } else {
            self.redeploy(weapons, scene.time);
        }
    }
}

impl Scene {
    /// CFuncTank::Use by the player: he takes the gun from its controls, whoever is on his way to
    /// it turns back, and an ally at it makes room; with the gun in his hands he lets go of it.
    pub(crate) fn use_tank(&mut self, world: &World, id: usize) {
        let Some(mut tank) = self.tanks.all.remove(&id) else {
            return;
        };
        if tank.crew.gunner == Some(Gunner::Player) {
            tank.stop_control(id, self);
        } else if tank.at_controls(world, self) {
            self.clear_gun(world, id, &mut tank);
            tank.start_control(id, Gunner::Player, self);
        }
        self.tanks.all.insert(id, tank);
    }

    fn clear_gun(&mut self, world: &World, id: usize, tank: &mut FuncTank) {
        let Some(npc) = tank.crew.npc() else {
            return;
        };
        if !tank.crew.manned {
            tank.give_up(self.time);
            self.tanks.out.dismissed.push(npc);
            return;
        }
        use crate::ai::relationships::{classify, Class};
        let class = classify(world.entities[npc].class(), false);
        let ally = matches!(class, Class::PlayerAlly | Class::PlayerAllyVital);
        if ally && tank.flags & NPC_CONTROLLABLE != 0 {
            tank.stop_control(id, self);
            self.tanks.out.dismissed.push(npc);
        }
    }

    /// CBasePlayer::ClearUseEntity: true when the player let go of a gun.
    pub fn leave_tank(&mut self) -> bool {
        let Some(id) = self.tanks.player_gun() else {
            return false;
        };
        if let Some(mut tank) = self.tanks.all.remove(&id) {
            tank.stop_control(id, self);
            self.tanks.all.insert(id, tank);
        }
        true
    }
}
