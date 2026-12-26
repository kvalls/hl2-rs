//! ai_goal_assault (SDK 2013 ai_behavior_assault.cpp): the rally point and the assault points an
//! NPC gets when its goal takes it on.
use super::{assault, yaw_keyvalue, AiRuntime};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::{Entity, World};

fn priority(rally: &Entity) -> i32 {
    let value = rally.get("priority").and_then(|v| v.trim().parse().ok());
    value.unwrap_or(0)
}

/// The assault points by name, one group after the other along `nextassaultpoint`.
type Chain = Vec<(String, Vec<assault::AssaultPoint>)>;

impl AiRuntime {
    /// Activate (EnableGoal: SetParameters for each actor), Deactivate (DisableGoal),
    /// UpdateActors and BeginAssault (ReceiveAssaultCue(CUE_ENTITY_INPUT)).
    pub(super) fn assault_goal_input(
        &mut self,
        world: &World,
        scene: &mut Scene,
        goal: usize,
        input: &str,
    ) {
        if input == "beginassault" {
            for id in self.goal_members(world, scene, goal) {
                let actor = self.actors.get_mut(&id).expect("actor");
                if let Some(a) = actor.class.assault_mut().as_mut() {
                    a.receive_cue(assault::Cue::EntityInput);
                    a.provoke = true;
                }
            }
            return;
        }
        let change = self.goal_change(world, scene, goal, input);
        for id in change.on {
            self.begin_assault_goal(world, scene, goal, id);
        }
        for id in change.off {
            let actor = self.actors.get_mut(&id).expect("actor");
            let own = actor.class.assault_mut().as_mut();
            if let Some(a) = own.filter(|a| a.goal == goal) {
                a.disable();
                actor.npc.schedule = None;
            }
            self.release_rally(id);
        }
    }

    /// EnableGoal for one NPC.
    fn begin_assault_goal(&mut self, world: &World, scene: &Scene, goal: usize, id: usize) {
        self.release_rally(id);
        let e = &world.entities[goal];
        let cue = e.get("AssaultCue").and_then(|v| v.trim().parse().ok());
        let name = e.get("rallypoint").unwrap_or("");
        let random = e.get("RallySelectMethod").is_some_and(|v| v.trim() == "1");
        let Some(rally) = self.pick_rally(world, name, random, scene.states[id].origin) else {
            return self.unknown_goal(format!("rally {name}"));
        };
        let r = &world.entities[rally];
        let assault_point = r.get("assaultpoint").unwrap_or("").to_owned();
        let chain = Self::assault_chain(world, &assault_point);
        let Some(point) = self.pick_assault_point(chain.first().map_or(&[], |c| &c.1)) else {
            return self.unknown_goal(format!("assault point {assault_point}"));
        };
        let rally_point = assault::RallyPoint {
            entity: rally,
            origin: r.origin(),
            yaw: yaw_keyvalue(r),
            assault_point,
            delay: (r.get("assaultdelay").and_then(|v| v.trim().parse().ok())).unwrap_or(0.),
            priority: priority(r),
        };
        self.assault_used.insert(point.entity, scene.time);
        self.rally_locks.insert(rally, id);
        let cue = assault::Cue::from_keyvalue(cue.unwrap_or(1));
        let seed = 0x9e37_79b9_7f4a_7c15 ^ (id as u64) << 8;
        let actor = self.actors.get_mut(&id).expect("actor");
        let begun = assault::Assault::new(goal, cue, rally_point, point, chain, seed);
        *actor.class.assault_mut() = Some(begun);
        // InitializeBehavior: ClearSchedule.
        actor.npc.schedule = None;
    }

    /// The unlocked rally points of a name: one at random, or the highest priority, then nearest.
    fn pick_rally(
        &mut self,
        world: &World,
        name: &str,
        random: bool,
        origin: Vec3,
    ) -> Option<usize> {
        let rallies: Vec<usize> = Self::named(world, "assault_rallypoint", name)
            .into_iter()
            .filter(|r| !self.rally_locks.contains_key(r))
            .collect();
        if random && !rallies.is_empty() {
            let i = (self.random() * rallies.len() as f32) as usize;
            return rallies.get(i).or(rallies.last()).copied();
        }
        let distance = |r: usize| world.entities[r].origin().distance_squared(origin);
        rallies.into_iter().min_by(|&a, &b| {
            priority(&world.entities[b])
                .cmp(&priority(&world.entities[a]))
                .then(distance(a).total_cmp(&distance(b)))
        })
    }

    fn assault_chain(world: &World, first: &str) -> Chain {
        let mut chain = Chain::new();
        let mut name = first.to_owned();
        while !name.is_empty()
            && chain.len() < 64
            && !chain.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name))
        {
            let points: Vec<_> = Self::named(world, "assault_assaultpoint", &name)
                .into_iter()
                .map(|p| Self::assault_point(world, p))
                .collect();
            let next = points.first().map(|p| p.next.clone()).unwrap_or_default();
            chain.push((name, points));
            name = next;
        }
        chain
    }

    /// FindAssaultPoint: one candidate, else a random one that is not the most recently used (the
    /// hull fit test is not modeled).
    fn pick_assault_point(
        &mut self,
        candidates: &[assault::AssaultPoint],
    ) -> Option<assault::AssaultPoint> {
        if candidates.len() < 2 {
            return candidates.first().cloned();
        }
        let used = |p: &assault::AssaultPoint| self.assault_used.get(&p.entity).copied();
        let used = |i: usize| used(&candidates[i]).unwrap_or(-1.);
        let recent = (0..candidates.len()).max_by(|&a, &b| used(a).total_cmp(&used(b)));
        let others: Vec<usize> = (0..candidates.len())
            .filter(|&i| Some(i) != recent)
            .collect();
        let i = (self.random() * others.len() as f32) as usize;
        Some(candidates[others[i.min(others.len() - 1)]].clone())
    }

    fn assault_point(world: &World, id: usize) -> assault::AssaultPoint {
        let e = &world.entities[id];
        let num = |k: &str, d: f32| e.get(k).and_then(|v| v.trim().parse().ok()).unwrap_or(d);
        let flag = |k: &str| {
            e.get(k)
                .is_some_and(|v| v.trim() != "0" && !v.trim().is_empty())
        };
        assault::AssaultPoint {
            entity: id,
            name: e.get("targetname").unwrap_or("").to_owned(),
            origin: e.origin(),
            yaw: yaw_keyvalue(e),
            next: e.get("nextassaultpoint").unwrap_or("").to_owned(),
            timeout: num("assaulttimeout", 3.),
            clear_on_contact: flag("clearoncontact"),
            allow_diversion: flag("allowdiversion"),
            diversion_radius: num("allowdiversionradius", 0.),
            never_timeout: flag("nevertimeout"),
            strict: flag("strict"),
            tolerance: num("assaulttolerance", assault::CUE_POINT_TOLERANCE),
            clear_on_arrival: num("spawnflags", 0.) as u32 & 1 != 0,
        }
    }

    /// UnlockRallyPoint for an NPC.
    fn release_rally(&mut self, id: usize) {
        self.rally_locks.retain(|_, holder| *holder != id);
    }
}
