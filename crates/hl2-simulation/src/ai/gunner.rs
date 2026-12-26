//! An NPC at a mounted gun: CAI_FuncTankBehavior (Source SDK `server/hl2/ai_behavior_functank.cpp`),
//! which soldiers, metrocops, citizens and Barney host as the last of their behaviors. The gun
//! calls him; he runs to its place and takes it, fires at the enemies it reaches, turns it about
//! while he has none, and leaves it when he is called off, when it is empty or when the player
//! hurts him from where it cannot aim. `runtime::gunners` tells him about his gun and carries out
//! what he orders. Not modeled: putting the weapon away with a gesture (no HL2 model of these
//! has ACT_DISARM, so the SDK skips it too).

use super::conditions::{
    Cond, Conditions, COND_NEW_ENEMY, COND_RECEIVED_ORDERS, LAST_SHARED_CONDITION,
};
use super::schedule::TaskStatus::{self, Complete, Failed, Running};
use super::schedule::{AiNpc, Context, Goal, Motor, Schedule, Schedules, TaskArg};
use glam::{Vec2, Vec3};
use serde::Serialize;

/// Told to leave the gun (COND_FUNCTANK_DISMOUNT).
pub const COND_FUNCTANK_DISMOUNT: Cond = Cond(LAST_SHARED_CONDITION + 8);
/// AI_FUNCTANK_BEHAVIOR_BUSYTIME: so long he takes no other gun.
const BUSY_TIME: f64 = 10.;
/// FUNCTANK_FIRE_TIME: how long he fires before he thinks again.
const FIRE_TIME: f64 = 5.;
/// How far he looks for the points he turns an idle gun to.
const LOOK_DISTANCE: f32 = 256.;
const EYE_HEIGHT: f32 = 64.;

/// CNPC_MetroPolice::SpeakFuncTankSentence; soldiers and citizens say nothing at a gun.
const APPROACHING: &str = "METROPOLICE_FT_APPROACH";
const MOUNTED: &str = "METROPOLICE_FT_MOUNT";
const SCANNING: &str = "METROPOLICE_FT_SCAN";
const DISMOUNTING: &str = "METROPOLICE_FT_DISMOUNT";

const FAILED_TO_REACH: &str = "SCHED_FAIL_MOVE_TO_FUNCTANK";
/// COND_FUNCTANK_DISMOUNT interrupts all but the last (`custom_interrupts`).
const SCHEDULES: &[(&str, &str)] = &[
    (
        "SCHED_MOVE_TO_FUNCTANK",
        "Tasks TASK_SET_FAIL_SCHEDULE SCHEDULE:SCHED_FAIL_MOVE_TO_FUNCTANK \
         TASK_GET_PATH_TO_FUNCTANK 0 TASK_SPEAK_SENTENCE 1000 TASK_RUN_PATH 0 \
         TASK_WAIT_FOR_MOVEMENT 0 TASK_STOP_MOVING 0 TASK_FACE_FUNCTANK 0 \
         TASK_HOLSTER_WEAPON 0 Interrupts",
    ),
    (
        "SCHED_FIRE_FUNCTANK",
        "Tasks TASK_ANNOUNCE_ATTACK 1 TASK_FIRE_FUNCTANK 0 \
         Interrupts COND_NEW_ENEMY COND_ENEMY_DEAD COND_LOST_ENEMY COND_ENEMY_OCCLUDED \
         COND_WEAPON_BLOCKED_BY_FRIEND COND_WEAPON_SIGHT_OCCLUDED",
    ),
    (
        "SCHED_SCAN_WITH_FUNCTANK",
        "Tasks TASK_FUNCTANK_ANNOUNCE_SCAN 0 TASK_STOP_MOVING 0 TASK_WAIT 4 \
         TASK_SCAN_LEFT_FUNCTANK 0 TASK_WAIT 4 TASK_SCAN_RIGHT_FUNCTANK 0 \
         Interrupts COND_NEW_ENEMY COND_PROVOKED",
    ),
    (
        FAILED_TO_REACH,
        "Tasks TASK_FORGET_ABOUT_FUNCTANK 0 Interrupts",
    ),
];
pub fn add_schedules(schedules: &mut Schedules) {
    for (name, text) in SCHEDULES {
        let schedule = Schedule::parse(name, text).expect("gunner schedule");
        schedules.0.insert((*name).into(), schedule);
    }
}

/// What he wants done with his gun after a think.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Order {
    /// StartControl.
    Take,
    /// StopControl on this gun, which is no longer his.
    Leave(usize),
    /// NPC_InterruptRoute: he does not reach this gun.
    Forget(usize),
    /// NPC_Fire.
    Fire,
    /// NPC_SetIdleAngle: turn the gun to this point.
    Aim(Vec3),
    /// NPC_JustSawPlayer.
    SawPlayer,
}

/// What he knows of his gun this think.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Post {
    /// NPC_FindManPoint.
    pub place: Vec3,
    pub gun: Vec3,
    /// The gun's yaw now, its center's in the world, and how far it turns to either side.
    pub yaw: f32,
    pub center: f32,
    pub range: f32,
    pub empty: bool,
}

/// CAI_FuncTankBehavior's state.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Gunner {
    /// m_hFuncTank: the gun that called him.
    pub tank: Option<usize>,
    /// m_bMounted: he is at it.
    pub mounted: bool,
    /// The behavior selected the current schedule.
    pub running: bool,
    /// His body holds the gun; it still does for a moment after he left it.
    posed: bool,
    pub busy_until: f64,
    /// COND_FUNCTANK_DISMOUNT for the next think.
    pub dismount: bool,
    /// m_bSpottedPlayerOutOfCover.
    pub spotted_player: bool,
    pub post: Post,
    /// At the gun: the enemies it can hit now, the only ones he has (BestEnemy).
    pub reach: Option<Vec<usize>>,
    fire_until: f64,
    #[serde(skip)]
    pub orders: Vec<Order>,
    /// The sentences a metrocop says.
    #[serde(skip)]
    pub lines: Vec<&'static str>,
    #[serde(skip)]
    pub seed: u64,
}

impl Gunner {
    /// Whether a gun that looks for someone may take him.
    pub fn free(&self, now: f64) -> bool {
        self.tank.is_none() && now >= self.busy_until
    }

    /// SetFuncTank: the gun is his; the caller clears his schedule.
    pub fn call(&mut self, tank: usize) {
        self.tank = Some(tank);
        self.mounted = false;
        self.dismount = false;
    }

    /// SetFuncTank(NULL): it is not his any more.
    pub fn call_off(&mut self, now: f64) {
        if self.tank.take().is_some() {
            self.busy_until = now + BUSY_TIME;
            self.dismount = true;
        }
        self.mounted = false;
        self.reach = None;
    }

    /// Dismount.
    pub fn leave(&mut self, now: f64) {
        if let Some(tank) = self.tank {
            self.lines.push(DISMOUNTING);
            self.orders.push(Order::Leave(tank));
        }
        self.call_off(now);
    }

    /// EndScheduleSelection: another behavior, or the class itself, took over.
    pub fn stop(&mut self, now: f64) {
        if std::mem::take(&mut self.running) && self.mounted {
            self.leave(now);
        }
    }

    /// Its turn in BehaviorSelectSchedule: None without a gun, else its schedule or None for
    /// CAI_BaseNPC's choice.
    pub fn turn(&mut self, npc: &AiNpc, ctx: &Context) -> Option<Option<&'static str>> {
        if self.tank.is_none() || npc.conditions.has(COND_RECEIVED_ORDERS) {
            self.stop(ctx.now);
            return None;
        }
        self.running = true;
        if npc.conditions.has(COND_FUNCTANK_DISMOUNT) || self.post.empty {
            if self.mounted {
                self.leave(ctx.now);
            }
            return Some(None);
        }
        if !self.mounted {
            return Some(Some("SCHED_MOVE_TO_FUNCTANK"));
        }
        let Some(enemy) = npc.enemy else {
            return Some(Some("SCHED_SCAN_WITH_FUNCTANK"));
        };
        // The player comes out of cover: the gun gives him a moment.
        if npc.conditions.has(COND_NEW_ENEMY) && enemy == usize::MAX && !self.spotted_player {
            self.spotted_player = true;
            self.orders.push(Order::SawPlayer);
        }
        Some(Some("SCHED_FIRE_FUNCTANK"))
    }

    /// Its part of BuildScheduleTestBits.
    pub fn custom_interrupts(&self, npc: &AiNpc) -> Conditions {
        let schedule = npc.schedule.as_deref().unwrap_or_default();
        let own = schedule.ends_with("_FUNCTANK") && schedule != FAILED_TO_REACH;
        if own {
            Conditions::of(&[COND_FUNCTANK_DISMOUNT])
        } else {
            Conditions::default()
        }
    }

    /// He stands up from a gun that is not his any more.
    fn let_go(&mut self, npc: &mut AiNpc, motor: &mut dyn Motor) {
        if self.posed && !self.mounted {
            self.posed = false;
            npc.activity = "ACT_IDLE".into();
            motor.set_activity("ACT_IDLE");
        }
    }

    fn roll(&mut self) -> f32 {
        self.seed |= 1;
        super::roll(&mut self.seed)
    }

    /// StartTask; None for a task that is not its own.
    pub fn start_task(
        &mut self,
        npc: &mut AiNpc,
        (task, arg): (&str, &TaskArg),
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        self.let_go(npc, motor);
        if !self.running {
            return None;
        }
        Some(match task {
            "TASK_FUNCTANK_ANNOUNCE_SCAN" => {
                if self.roll() < 0.25 {
                    self.lines.push(SCANNING);
                }
                Complete
            }
            "TASK_SPEAK_SENTENCE" if arg.number() == 1000. => {
                self.lines.push(APPROACHING);
                Complete
            }
            "TASK_GET_PATH_TO_FUNCTANK" => {
                if motor.path_to(self.post.place, true) {
                    motor.arrive_facing(self.post.yaw);
                    Complete
                } else {
                    self.busy_until = ctx.now + BUSY_TIME;
                    Failed
                }
            }
            "TASK_FACE_FUNCTANK" => {
                // "More leniency in Z."
                let off = (self.post.place - ctx.origin).abs();
                if off.x > 16. || off.y > 16. || off.z > 48. {
                    self.forget(ctx.now);
                    return Some(Failed);
                }
                npc.set_turn_activity(motor);
                return self.run_task(npc, task, ctx, motor);
            }
            "TASK_HOLSTER_WEAPON" => {
                self.lines.push(MOUNTED);
                self.orders.push(Order::Take);
                self.mounted = true;
                // ClearEnemyMemory: he chooses among those the gun reaches.
                npc.enemies.forget(npc.enemy);
                self.posed = true;
                npc.activity = "ACT_IDLE_MANNEDGUN".into();
                motor.set_activity("ACT_IDLE_MANNEDGUN");
                // Until the next think, from which on all he does is this pose.
                Running
            }
            "TASK_FIRE_FUNCTANK" => {
                self.fire_until = ctx.now + FIRE_TIME;
                Running
            }
            "TASK_SCAN_LEFT_FUNCTANK" | "TASK_SCAN_RIGHT_FUNCTANK" => {
                let side = if task.contains("LEFT") { 1. } else { -1. };
                let yaw = self.post.center + side * self.roll() * self.post.range;
                let along = Vec2::from_angle(yaw.to_radians()).extend(0.);
                let eye = ctx.origin + Vec3::Z * EYE_HEIGHT;
                self.orders.push(Order::Aim(eye + along * LOOK_DISTANCE));
                Running
            }
            "TASK_FORGET_ABOUT_FUNCTANK" => {
                self.forget(ctx.now);
                Complete
            }
            _ => return None,
        })
    }

    /// RunTask.
    pub fn run_task(
        &mut self,
        npc: &mut AiNpc,
        task: &str,
        ctx: &Context,
        motor: &mut dyn Motor,
    ) -> Option<TaskStatus> {
        self.let_go(npc, motor);
        if !self.running {
            return None;
        }
        let done = |done: bool| if done { Complete } else { Running };
        Some(match task {
            "TASK_HOLSTER_WEAPON" => Complete,
            "TASK_FACE_FUNCTANK" | "TASK_SCAN_LEFT_FUNCTANK" | "TASK_SCAN_RIGHT_FUNCTANK" => {
                done(motor.face(Goal::Position(self.post.gun)))
            }
            "TASK_FIRE_FUNCTANK" => {
                let fires = npc.enemy.is_some() && !self.post.empty;
                if fires {
                    self.orders.push(Order::Fire);
                }
                done(!fires || self.fire_until < ctx.now)
            }
            _ => return None,
        })
    }

    fn forget(&mut self, now: f64) {
        if let Some(tank) = self.tank {
            self.orders.push(Order::Forget(tank));
        }
        self.call_off(now);
    }
}

#[cfg(test)]
mod tests {
    use super::super::conditions::COND_SEE_PLAYER;
    use super::super::schedule::tests::FakeMotor;
    use super::*;

    fn at_post(mounted: bool) -> Gunner {
        Gunner {
            tank: Some(7),
            mounted,
            post: Post {
                place: Vec3::new(100., 0., 16.),
                gun: Vec3::new(140., 0., 50.),
                yaw: 0.,
                center: 0.,
                range: 60.,
                empty: false,
            },
            ..Default::default()
        }
    }
    fn ctx(now: f64, origin: Vec3) -> Context {
        Context {
            now,
            origin,
            ..Default::default()
        }
    }

    #[test]
    fn he_runs_to_the_gun_and_takes_it_at_its_place() {
        let mut g = at_post(false);
        let mut npc = AiNpc::new(1);
        npc.enemy = Some(3);
        npc.enemies.update(Some(3), Vec3::X, 0., true, 0.);
        let away = ctx(1., Vec3::ZERO);
        assert_eq!(g.turn(&npc, &away), Some(Some("SCHED_MOVE_TO_FUNCTANK")));
        let mut motor = FakeMotor::default();
        let none = TaskArg::Number(0.);
        let path = "TASK_GET_PATH_TO_FUNCTANK";
        assert_eq!(
            g.start_task(&mut npc, (path, &none), &away, &mut motor),
            Some(Complete)
        );
        assert_eq!(motor.path, Some(g.post.place));
        // Beside the place he may not take it: the gun looks for another.
        let mut lost = g.clone();
        let short = ctx(2., Vec3::new(80., 0., 0.));
        let face = "TASK_FACE_FUNCTANK";
        assert_eq!(
            lost.start_task(&mut npc, (face, &none), &short, &mut motor),
            Some(Failed)
        );
        assert_eq!(lost.orders, [Order::Forget(7)]);
        assert!(lost.tank.is_none() && !lost.free(11.9) && lost.free(12.));
        // On it, he does, and forgets the enemy he came with.
        let there = ctx(3., Vec3::new(90., 10., 0.));
        g.start_task(&mut npc, ("TASK_HOLSTER_WEAPON", &none), &there, &mut motor);
        assert_eq!(g.orders, [Order::Take]);
        assert!(g.mounted && npc.enemies.find(Some(3)).is_none());
        assert_eq!(npc.activity, "ACT_IDLE_MANNEDGUN");
        // Called off, he stands up at the next task, whatever it is.
        g.call_off(4.);
        assert_eq!(
            g.start_task(&mut npc, ("TASK_WAIT", &none), &there, &mut motor),
            None
        );
        assert_eq!(motor.activity, "ACT_IDLE");
    }

    #[test]
    fn he_fires_at_an_enemy_for_five_seconds_and_scans_without_one() {
        let mut g = at_post(true);
        let mut npc = AiNpc::new(1);
        let now = ctx(10., Vec3::new(100., 0., 0.));
        assert_eq!(g.turn(&npc, &now), Some(Some("SCHED_SCAN_WITH_FUNCTANK")));
        let (mut motor, none) = (FakeMotor::default(), TaskArg::Number(0.));
        g.start_task(
            &mut npc,
            ("TASK_SCAN_LEFT_FUNCTANK", &none),
            &now,
            &mut motor,
        );
        let Some(Order::Aim(left)) = g.orders.pop() else {
            panic!("no point to look at");
        };
        assert!(left.y >= 0. && left.x >= 100. + 127., "{left}");
        // The player comes into sight: the gun waits before it fires, once.
        npc.enemy = Some(usize::MAX);
        npc.conditions.set(COND_NEW_ENEMY);
        npc.conditions.set(COND_SEE_PLAYER);
        assert_eq!(g.turn(&npc, &now), Some(Some("SCHED_FIRE_FUNCTANK")));
        assert_eq!(g.turn(&npc, &now), Some(Some("SCHED_FIRE_FUNCTANK")));
        assert_eq!(g.orders, [Order::SawPlayer]);
        g.orders.clear();
        let fire = "TASK_FIRE_FUNCTANK";
        g.start_task(&mut npc, (fire, &none), &now, &mut motor);
        let mut run = |g: &mut Gunner, npc: &mut AiNpc, at: f64| {
            g.run_task(npc, fire, &ctx(at, Vec3::ZERO), &mut motor)
        };
        assert_eq!(run(&mut g, &mut npc, 14.9), Some(Running));
        assert_eq!(run(&mut g, &mut npc, 15.1), Some(Complete));
        assert_eq!(g.orders, [Order::Fire, Order::Fire]);
        npc.enemy = None;
        assert_eq!(run(&mut g, &mut npc, 12.), Some(Complete));
    }

    #[test]
    fn he_leaves_the_gun_when_told_when_it_is_empty_and_for_another_behavior() {
        let now = ctx(10., Vec3::ZERO);
        let mut npc = AiNpc::new(1);
        npc.conditions.set(COND_FUNCTANK_DISMOUNT);
        let mut told = at_post(true);
        assert_eq!(told.turn(&npc, &now), Some(None));
        assert_eq!(told.orders, [Order::Leave(7)]);
        assert_eq!(told.lines, [DISMOUNTING]);
        npc.conditions = Conditions::default();
        assert_eq!(told.turn(&npc, &now), None);
        let mut spent = at_post(true);
        spent.post.empty = true;
        assert_eq!(spent.turn(&npc, &now), Some(None));
        assert_eq!(spent.orders, [Order::Leave(7)]);
        let mut called_away = at_post(true);
        called_away.running = true;
        called_away.stop(10.);
        assert_eq!(called_away.orders, [Order::Leave(7)]);
        // Only on his way: he goes on later.
        let mut walking = at_post(false);
        walking.running = true;
        walking.stop(10.);
        assert!(walking.orders.is_empty() && walking.tank == Some(7));
    }

    #[test]
    fn being_called_off_interrupts_all_but_giving_up() {
        let mut schedules = Schedules::default();
        add_schedules(&mut schedules);
        let mut npc = AiNpc::new(1);
        let g = at_post(true);
        for (name, _) in SCHEDULES {
            npc.schedule = Some((*name).into());
            let told = g.custom_interrupts(&npc).has(COND_FUNCTANK_DISMOUNT);
            assert_eq!(told, *name != FAILED_TO_REACH, "{name}");
        }
        npc.schedule = Some("SCHED_IDLE_STAND".into());
        assert_eq!(g.custom_interrupts(&npc), Conditions::default());
    }
}
