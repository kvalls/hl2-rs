//! Mounted guns and the NPCs who man them: the guns' calls find a gunner, a gunner learns before
//! his think what his gun reaches, and after it the gun does what he ordered. `ai::gunner` is the
//! behavior, `func_tank` the gun.

use super::super::conditions::{COND_SEE_ENEMY, COND_SEE_PLAYER};
use super::super::gunner::{Gunner, Order, Post, COND_FUNCTANK_DISMOUNT};
use super::super::host::yaw_of;
use super::super::senses::SightWorld;
use super::context::eye_z;
use super::{AiActor, AiRuntime, CopRequest, PhysicsSight, PlayerState, PLAYER};
use crate::entities::{named, Scene};
use crate::func_tank::{self, turn, Call, FuncTank, GunPose, Operator, Stage, Tanks, Target};
use crate::physics::Physics;
use glam::Vec3;
use modkit_core::World;

/// FUNCTANK_DISTANCE_MAX: a gun finds nobody farther away.
const SEARCH_DISTANCE: f32 = 1200.;
/// FUNCTANK_DISTANCE_MIN_TO_ENEMY: nobody mans a gun with his enemy this near him or it.
const ENEMY_TOO_NEAR: f32 = 180.;
/// CAI_FuncTankBehavior::GatherConditions: an enemy not seen for this long has eluded him.
const ELUDED_AFTER: f64 = 3.;

/// What is around the guns this tick.
#[derive(Clone, Copy)]
struct Field<'a> {
    world: &'a World,
    physics: &'a Physics,
    player: &'a PlayerState,
}

impl<'a> Field<'a> {
    /// Where someone stands; `PLAYER` is the player.
    fn feet(&self, who: usize, scene: &Scene) -> Vec3 {
        if who == PLAYER {
            self.player.feet
        } else {
            scene.states[who].origin
        }
    }

    /// The same for the guns' own code.
    fn stage(&self, now: f64) -> Stage<'a> {
        let player = self.player;
        Stage {
            world: self.world,
            physics: self.physics,
            player: Operator {
                feet: player.feet,
                eye: player.eye(),
                direction: player.facing,
                dead: player.dead,
                attack: false,
            },
            now,
        }
    }
}

/// At the start of his think: he is told to leave (the condition), and whom his gun reaches.
pub(super) fn begin_think(actor: &mut AiActor) -> Option<Vec<usize>> {
    let gunner = actor.class.gunner_mut()?;
    if std::mem::take(&mut gunner.dismount) {
        actor.npc.conditions.set(COND_FUNCTANK_DISMOUNT);
    }
    gunner.reach.clone()
}

impl AiRuntime {
    /// Before the NPCs think.
    pub(super) fn tick_gunners(
        &mut self,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        if scene.tanks.all.is_empty() {
            return;
        }
        let field = Field {
            world,
            physics,
            player: &player,
        };
        let mut tanks = std::mem::take(&mut scene.tanks);
        for npc in std::mem::take(&mut tanks.out.dismissed) {
            if let Some(gunner) = self.gunner_mut(npc) {
                gunner.leave(scene.time);
            }
        }
        for at in std::mem::take(&mut tanks.out.noises) {
            self.insert_combat_sound(at, 1000., scene.time);
        }
        for (id, call) in std::mem::take(&mut tanks.out.calls) {
            let tank = tanks.all.get_mut(&id);
            if let Some(tank) = tank.filter(|t| t.crew.gunner.is_none()) {
                self.find_gunner((id, tank), call, scene, field);
            }
        }
        let ids: Vec<usize> = self.actors.keys().copied().collect();
        for id in ids {
            self.brief_gunner(id, &mut tanks, scene, field);
        }
        scene.tanks = tanks;
    }

    fn gunner_mut(&mut self, npc: usize) -> Option<&mut Gunner> {
        self.actors.get_mut(&npc)?.class.gunner_mut()
    }

    /// InputFindNPCToManTank and NPC_FindController: the NPC the map named, else the nearest one
    /// who may man the gun.
    fn find_gunner(
        &mut self,
        (id, tank): (usize, &mut FuncTank),
        call: Call,
        scene: &Scene,
        field: Field,
    ) {
        let place = tank.man_point(field.world, scene);
        let mut found = None;
        if let Call::Named(name) = &call {
            found = named(field.world, name).filter(|n| self.gunner_mut(*n).is_some());
        }
        if found.is_none() && tank.calls_anyone() {
            let mut best = SEARCH_DISTANCE;
            for &npc in self.actors.keys() {
                let distance = scene.states[npc].origin.distance(place);
                if distance < best && self.may_man((id, &mut *tank), npc, place, scene, field) {
                    (found, best) = (Some(npc), distance);
                }
            }
        }
        let Some(npc) = found else { return };
        let Some(actor) = self.actors.get_mut(&npc) else {
            return;
        };
        if let Some(gunner) = actor.class.gunner_mut() {
            gunner.call(id);
            tank.expect(npc);
            actor.npc.schedule = None;
        }
    }

    /// NPC_FindController's rules for one NPC: he has no gun, is not busy or in a script, sees
    /// the gun's place, which is free, and his enemy is in the gun's reach but near neither.
    fn may_man(
        &self,
        (id, tank): (usize, &mut FuncTank),
        npc: usize,
        place: Vec3,
        scene: &Scene,
        field: Field,
    ) -> bool {
        let Field { world, physics, .. } = field;
        let actor = &self.actors[&npc];
        let state = &scene.states[npc];
        let free = actor.class.gunner().is_some_and(|g| g.free(scene.time));
        if !free || state.dead() || !state.visible || scene.ai_scripted(npc) {
            return false;
        }
        if let Some(enemy) = actor.npc.enemy {
            let feet = field.feet(enemy, scene);
            let sight = PhysicsSight { physics, world };
            let eye = Vec3::Z * eye_z(world, npc);
            if !tank.reaches((world, scene), id, (Target::from_ai(enemy), feet))
                || feet.distance(state.origin) < ENEMY_TOO_NEAR
                || feet.distance(place) < ENEMY_TOO_NEAR
                || !sight.visible(state.origin + eye, place + eye, &[npc])
            {
                return false;
            }
        }
        // "Don't mount the tank if someone/something is located on the control point."
        let taken = |feet: Vec3| {
            let off = (feet - place).abs();
            off.truncate().max_element() < 26. && off.z < 72.
        };
        let others = self.actors.keys().filter(|other| **other != npc);
        !(taken(field.player.feet) && !field.player.dead)
            && !others
                .map(|other| &scene.states[*other])
                .any(|other| !other.dead() && other.visible && taken(other.origin))
    }

    /// What a gunner learns of his gun: that it is gone, and before a think where it is, whom it
    /// reaches, and whom he has lost. A dead one leaves it at once.
    fn brief_gunner(&mut self, npc: usize, tanks: &mut Tanks, scene: &mut Scene, field: Field) {
        let now = scene.time;
        let Some(actor) = self.actors.get_mut(&npc) else {
            return;
        };
        let hurt = actor.damaged_by_player;
        let Some(gunner) = actor.class.gunner_mut() else {
            return;
        };
        let Some(id) = gunner.tank else {
            scene.parts.guns.remove(&npc);
            return;
        };
        let held = tanks.all.get_mut(&id).filter(|_| !scene.states[id].killed);
        let Some(tank) = held.filter(|t| t.crew.npc() == Some(npc)) else {
            gunner.call_off(now);
            return;
        };
        if scene.states[npc].dead() {
            gunner.call_off(now);
            tank.stop_control(id, scene);
            return;
        }
        // OnTakeDamage_Alive: the player hurts him from where the gun cannot aim.
        let at_player = (Target::Player, field.player.feet);
        if hurt && !tank.reaches((field.world, scene), id, at_player) {
            gunner.dismount = true;
        }
        if now + 1e-9 < actor.next_think {
            return;
        }
        gunner.post = Post {
            place: tank.man_point(field.world, scene),
            gun: scene.states[id].origin,
            yaw: yaw_of(scene, id),
            center: tank.center_yaw,
            range: tank.mount.yaw.range,
            empty: tank.ammo == 0,
        };
        // PrescheduleThink and GatherConditions, from what the last think saw.
        if !actor.npc.conditions.has(COND_SEE_PLAYER) {
            gunner.spotted_player = false;
        }
        let enemy = actor.npc.enemy;
        let unseen = now - actor.npc.enemies.last_time_seen(enemy);
        let sees = actor.npc.conditions.has(COND_SEE_ENEMY);
        if gunner.running && enemy.is_some() && !sees && unseen >= ELUDED_AFTER {
            actor.npc.enemies.mark_eluded(enemy);
        }
        if gunner.mounted {
            let stage = field.stage(now);
            let known = actor.npc.enemies.known().into_iter();
            let mut reach: Vec<usize> = known.map(|(enemy, _)| enemy).collect();
            reach.retain(|enemy| {
                let (target, feet) = (Target::from_ai(*enemy), field.feet(*enemy, scene));
                tank.reaches((field.world, scene), id, (target, feet))
                    && tank.sees(id, target, &stage, scene)
            });
            gunner.reach = Some(reach);
        }
    }

    /// After his think: the gun does what the gunner ordered, and he turns with it.
    pub(super) fn gunner_orders(
        &mut self,
        npc: usize,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
        player: PlayerState,
    ) {
        let Some(gunner) = self.gunner_mut(npc) else {
            return;
        };
        if gunner.tank.is_none() && gunner.orders.is_empty() && gunner.lines.is_empty() {
            return;
        }
        let orders = std::mem::take(&mut gunner.orders);
        let lines = std::mem::take(&mut gunner.lines);
        let (held, mounted) = (gunner.tank, gunner.mounted);
        let friends = self.friends_in_the_way(npc, held, scene, &player);
        let actor = self.actors.get_mut(&npc).expect("actor");
        if let Some(cop) = actor.class.cop_mut().filter(|c| c.player_is_criminal()) {
            let lines = lines.into_iter().map(CopRequest::Sentence);
            cop.requests.extend(lines);
        }
        let enemy = actor.npc.enemy;
        let field = Field {
            world,
            physics,
            player: &player,
        };
        let mut tanks = std::mem::take(&mut scene.tanks);
        for order in orders {
            let id = match order {
                Order::Leave(id) | Order::Forget(id) => Some(id),
                _ => held,
            };
            let his = |t: &&mut FuncTank| t.crew.npc() == Some(npc);
            let tank = id.and_then(|id| tanks.all.get_mut(&id)).filter(his);
            let Some((id, tank)) = id.zip(tank) else {
                continue;
            };
            let now = scene.time;
            match order {
                Order::Take => {
                    tank.start_control(id, func_tank::Gunner::Npc(npc), scene);
                }
                Order::Leave(_) => tank.stop_control(id, scene),
                Order::Forget(_) => tank.give_up(now),
                Order::Fire => {
                    let stage = field.stage(now);
                    tank.npc_fire(id, &stage, scene, &friends, &mut tanks.out);
                }
                Order::Aim(at) => tank.crew.idle = Some(at),
                Order::SawPlayer => tank.saw_player(now),
            }
        }
        let gun = held.filter(|_| mounted);
        if let Some(tank) = gun.and_then(|gun| tanks.all.get_mut(&gun)) {
            tank.crew.enemy = enemy.map(Target::from_ai);
        }
        scene.tanks = tanks;
        if let Some(gun) = gun {
            aim_with(scene, npc, gun, enemy.is_some());
        }
    }

    /// Whom his bullets must not pass near: his squad, and the player for his allies unless the
    /// gun does not mind (NPC_Fire; bits_CAP_NO_HIT_SQUADMATES and bits_CAP_NO_HIT_PLAYER).
    fn friends_in_the_way(
        &self,
        npc: usize,
        tank: Option<usize>,
        scene: &Scene,
        player: &PlayerState,
    ) -> Vec<Vec3> {
        let squad = self.actors[&npc].squad.as_ref();
        let squad = squad.and_then(|name| self.squads.get(name));
        let mates = squad.into_iter().flat_map(|squad| squad.members.iter());
        let mut friends: Vec<Vec3> = mates
            .filter(|mate| **mate != npc)
            .filter_map(|mate| scene.states.get(*mate))
            .filter(|mate| !mate.dead())
            .map(|mate| mate.origin + Vec3::Z * 36.)
            .collect();
        let tank = tank.and_then(|id| scene.tanks.all.get(&id));
        let ally = self.actors[&npc].class.humanoid().is_some_and(|h| h.ally());
        if ally && tank.is_some_and(|t| !t.may_hit_player()) {
            friends.push(player.center());
        }
        friends
    }
}

/// AimGun and SetAim: his arms follow the gun he holds, faster when he has an enemy.
fn aim_with(scene: &mut Scene, npc: usize, gun: usize, fights: bool) {
    let forward = scene.states[gun].rotation * Vec3::X;
    let goal = -forward.z.clamp(-1., 1.).asin().to_degrees();
    let yaw = forward.y.atan2(forward.x).to_degrees();
    let relative = turn(yaw, yaw_of(scene, npc));
    let pose = scene.parts.guns.entry(npc).or_insert_with(|| GunPose {
        yaw: ("aim_yaw".into(), 0.),
        pitch: ("aim_pitch".into(), 0.),
    });
    let (yaw_share, pitch_share) = if fights { (1., 0.8) } else { (0.6, 0.6) };
    let step = turn(goal, pose.pitch.1).clamp(-20., 20.);
    pose.pitch.1 += pitch_share * step;
    pose.yaw.1 += yaw_share * turn(relative, pose.yaw.1);
}

#[cfg(test)]
mod owned_tests;
#[cfg(test)]
mod tests;
