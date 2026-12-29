use super::super::schedule::{tests::FakeMotor, Schedules};
use super::schedules::SCHEDULES;
use super::{
    add_schedules, swipe_condition, AiNpc, Antlion, Behavior, Cond, Conditions, Context,
    CopRequest, Heard, JumpView, MoveState, NpcState, Order, Struck, TaskArg, TaskStatus, Vec3,
    COND_CAN_JUMP, COND_CAN_MELEE_ATTACK1, COND_CAN_MELEE_ATTACK2, COND_FLIPPED,
    COND_NOT_FACING_ATTACK, COND_TOO_FAR_TO_ATTACK, SWIPE_RANGE, WINGS_GROUP,
};
use crate::sounds::PatchOp;

fn combat(ant: &mut Antlion, conditions: &[Cond]) -> String {
    let mut npc = AiNpc::new(1);
    npc.state = NpcState::Combat;
    npc.enemy = Some(2);
    npc.conditions = Conditions::of(conditions);
    ant.select_schedule(&mut npc, &Context::default())
}

fn at(now: f64) -> Context {
    Context {
        now,
        ..Default::default()
    }
}

#[test]
fn wing_and_running_loops_change_once_per_transition() {
    let mut ant = Antlion::new(false, false, 7);
    let mut npc = AiNpc::new(1);
    let play = PatchOp::Play {
        volume: 1.,
        pitch: 100.,
    };
    let wings = |op| CopRequest::Patch {
        cue: "NPC_Antlion.WingsOpen",
        op,
    };
    let running = |op| CopRequest::Patch {
        cue: "NPC_Antlion.LoopingAgitated",
        op,
    };
    let body = |value| CopRequest::SetBodygroup {
        group: WINGS_GROUP,
        value,
    };

    npc.activity = "ACT_GLIDE".into();
    for _ in 0..2 {
        ant.set_wings(true);
        ant.preschedule(&mut npc, false);
    }
    assert_eq!(ant.requests, [body(1), wings(play)]);
    ant.requests.clear();

    npc.activity = "ACT_ANTLION_RUN_AGITATED".into();
    ant.preschedule(&mut npc, false);
    ant.preschedule(&mut npc, false);
    assert_eq!(
        ant.requests,
        [running(play), body(0), wings(PatchOp::Destroy)]
    );
    ant.requests.clear();

    ant.set_wings(true);
    ant.silence();
    ant.silence();
    assert_eq!(
        ant.requests,
        [
            body(1),
            wings(play),
            body(0),
            wings(PatchOp::Destroy),
            running(PatchOp::Destroy)
        ]
    );
}

#[test]
fn every_schedule_parses_and_is_known() {
    let mut schedules = Schedules::default();
    add_schedules(&mut schedules);
    for (name, ..) in SCHEDULES {
        assert!(!schedules.0[*name].tasks.is_empty(), "{name}");
    }
    assert!(schedules.0["SCHED_ANTLION_RUN_TO_FIGHT_GOAL"]
        .interrupts
        .has(COND_CAN_JUMP));
}

#[test]
fn a_burrowed_one_waits_for_its_trigger_whatever_it_senses() {
    let mut ant = Antlion::new(true, true, 7);
    assert!(ant.hidden);
    let schedule = combat(&mut ant, &[COND_CAN_MELEE_ATTACK2, COND_CAN_JUMP]);
    assert_eq!(schedule, "SCHED_ANTLION_WAIT_FOR_UNBORROW_TRIGGER");
    // Named: only an input ends the wait. Unnamed: it asks again every second.
    let (mut npc, mut motor) = (AiNpc::new(1), FakeMotor::default());
    let task = "TASK_ANTLION_WAIT_FOR_TRIGGER";
    let arg = TaskArg::Number(0.);
    ant.start_task(&mut npc, task, &arg, &at(0.), &mut motor);
    let waits = ant.run_task(&mut npc, task, &arg, &at(50.), &mut motor);
    assert_eq!(waits, Some(TaskStatus::Running));
    ant.named = false;
    let done = ant.run_task(&mut npc, task, &arg, &at(50.), &mut motor);
    assert_eq!(done, Some(TaskStatus::Complete));
    assert!(ant.input(&mut npc, "unburrow"));
    assert_eq!(npc.schedule.as_deref(), Some("SCHED_ANTLION_WAIT_UNBORROW"));
}

#[test]
fn digging_out_shows_it_with_dust_and_tells_the_map() {
    let mut ant = Antlion::new(true, true, 7);
    let (mut npc, mut motor) = (AiNpc::new(1), FakeMotor::default());
    let ctx = Context {
        enemy: Some((2, Vec3::Y * 100.)),
        ..Default::default()
    };
    let arg = TaskArg::Number(0.);
    ant.start_task(&mut npc, "TASK_ANTLION_UNBURROW", &arg, &ctx, &mut motor);
    assert!(!ant.start_burrowed && ant.hidden, "still under the sand");
    assert_eq!(motor.teleported, Some((Vec3::ZERO, 90.)), "faces its enemy");
    let told = |r: &CopRequest| matches!(r, CopRequest::Output("OnUnBurrowed"));
    assert!(ant.requests.iter().any(told));
    ant.anim_event("AE_ANTLION_BURROW_OUT", &ctx);
    assert!(!ant.hidden);
    let dust = Order::Dust { hole: true };
    assert_eq!(ant.orders, [dust, Order::Hide(false)]);
}

#[test]
fn under_something_heavy_it_tries_ten_times_and_dies() {
    let mut ant = Antlion::new(true, true, 7);
    ant.clear_above = false;
    let (mut npc, mut motor) = (AiNpc::new(1), FakeMotor::default());
    let (task, arg) = ("TASK_ANTLION_CHECK_FOR_UNBORROW", TaskArg::Number(1.));
    ant.start_task(&mut npc, task, &arg, &at(0.), &mut motor);
    let mut now = 0.;
    for _ in 0..9 {
        now += 1.1;
        ant.run_task(&mut npc, task, &arg, &at(now), &mut motor);
    }
    let dies = |ant: &Antlion| {
        let deadly = |r: &CopRequest| matches!(r, CopRequest::DieInstantly(_));
        ant.requests.iter().any(deadly)
    };
    assert!(!dies(&ant));
    ant.run_task(&mut npc, task, &arg, &at(now + 1.1), &mut motor);
    assert!(dies(&ant));
    ant.clear_above = true;
    let up = ant.run_task(&mut npc, task, &arg, &at(now + 9.), &mut motor);
    assert_eq!(up, Some(TaskStatus::Complete));
}

#[test]
fn its_claws_reach_a_hundred_units_and_its_pounce_from_64_to_175() {
    let near = |x: f32| swipe_condition(Vec3::ZERO, Vec3::X, Vec3::X * x, true);
    assert_eq!(near(99.), Some(COND_CAN_MELEE_ATTACK1));
    assert_eq!(near(101.), Some(COND_TOO_FAR_TO_ATTACK));
    assert_eq!(near(-50.), Some(COND_NOT_FACING_ATTACK));
    assert_eq!(
        swipe_condition(Vec3::ZERO, Vec3::X, Vec3::X * 50., false),
        None
    );
    let mut ant = Antlion::new(false, false, 7);
    let far = ant.pounce_condition((176., false), true, 1.);
    assert_eq!(far, Some(COND_TOO_FAR_TO_ATTACK));
    // Looked at again only 0.2 s later.
    assert_eq!(ant.pounce_condition((100., false), true, 1.1), None);
    let can = ant.pounce_condition((100., true), true, 1.3);
    assert_eq!(can, Some(COND_CAN_MELEE_ATTACK2));
    let leap = combat(&mut ant, &[COND_CAN_MELEE_ATTACK2]);
    assert_eq!(leap, "SCHED_ANTLION_POUNCE_MOVING", "it was running");
    assert_eq!(ant.pounce_time, 1.5, "not again for a second and a half");
}

#[test]
fn claw_events_swing_with_the_sdks_punch_and_push() {
    let mut ant = Antlion::new(false, false, 7);
    for event in [
        "AE_ANTLION_MELEE_HIT1",
        "AE_ANTLION_MELEE_HIT2",
        "AE_ANTLION_MELEE_POUNCE",
    ] {
        ant.anim_event(event, &Context::default());
    }
    let slash = |reach, punch, push| Order::Slash { reach, punch, push };
    assert_eq!(
        ant.orders,
        [
            slash(100., Vec3::new(20., 0., -12.), 250.),
            slash(100., Vec3::new(20., 0., 0.), 350.),
            slash(64., Vec3::new(4., 0., 0.), 250.),
        ]
    );
}

#[test]
fn it_jumps_only_at_a_far_enemy_that_moved_since_the_last_try() {
    let mut ant = Antlion::new(false, false, 7);
    let view = |x: f32, now: f64| JumpView {
        now,
        on_ground: true,
        origin: Vec3::ZERO,
        facing: Vec3::X,
        enemy: Vec3::X * x,
        enemy_velocity: Vec3::ZERO,
        enemy_facing: -Vec3::X,
    };
    assert_eq!(ant.jump_target(&view(500., 1.)), None, "near enough to run");
    let target = ant.jump_target(&view(900., 1.));
    assert_eq!(
        target,
        Some(Vec3::X * 1028.),
        "four hull widths past its enemy"
    );
    ant.jump_found(Vec3::X * 1000., Vec3::new(600., 0., 400.));
    assert_eq!(ant.jump_target(&view(950., 1.)), None, "it hardly moved");
    assert!((2. ..=3.).contains(&ant.jump_time));
    assert_eq!(ant.jump_target(&view(1300., 1.5)), None, "too soon");
    assert!(ant.jump_target(&view(1300., 3.1)).is_some());
    ant.jump_disabled = true;
    assert_eq!(ant.jump_target(&view(1300., 3.1)), None);
}

#[test]
fn a_jump_takes_off_at_its_event_and_ends_with_a_landing() {
    let mut ant = Antlion::new(false, false, 7);
    ant.saved_jump = Vec3::new(600., 0., 400.);
    let air = Context {
        airborne: true,
        ..at(2.)
    };
    ant.anim_event("AE_ANTLION_OPEN_WINGS", &at(1.));
    ant.anim_event("AE_ANTLION_START_JUMP", &at(1.));
    assert!(ant.wings);
    assert_eq!(ant.orders, [Order::Jump(Vec3::new(600., 0., 400.))]);
    assert!((3. ..=7.).contains(&ant.jump_time));
    ant.orders.clear();
    let (mut npc, mut motor) = (AiNpc::new(1), FakeMotor::default());
    npc.enemy = Some(crate::ai::metropolice::PLAYER);
    let (task, arg) = ("TASK_ANTLION_JUMP", TaskArg::Number(0.));
    let mut run = |ant: &mut Antlion, ctx: &Context, finished: bool| {
        motor.finished = finished;
        ant.run_task(&mut npc, task, &arg, ctx, &mut motor)
    };
    assert_eq!(run(&mut ant, &air, true), Some(TaskStatus::Running));
    assert!(ant.orders.is_empty(), "still in the air");
    assert_eq!(run(&mut ant, &at(3.), true), Some(TaskStatus::Running));
    assert!(!ant.wings);
    assert!(ant.orders.contains(&Order::Dust { hole: false }));
    assert!(ant.orders.contains(&Order::Land));
    let swings = |o: &Order| matches!(o, Order::Slash { reach, .. } if *reach == SWIPE_RANGE);
    assert!(ant.orders.iter().any(swings), "it lands claws first");
    assert_eq!(run(&mut ant, &at(3.1), false), Some(TaskStatus::Running));
    assert_eq!(run(&mut ant, &at(3.8), true), Some(TaskStatus::Complete));
}

#[test]
fn blasts_impacts_and_the_gravity_gun_turn_it_over() {
    let hit = |damage, blast, physgun| Struck {
        direction: Vec3::X,
        damage,
        blast,
        physgun,
        on_ground: true,
        ..Default::default()
    };
    let mut ant = Antlion::new(false, false, 7);
    ant.struck(hit(24., true, false), "ACT_RUN");
    assert!(!ant.flipped && ant.orders.is_empty());
    ant.struck(hit(25., true, false), "ACT_RUN");
    assert!(ant.flipped);
    let Some(Order::Toss(push)) = ant.orders.pop() else {
        panic!("not thrown");
    };
    assert!((500. ..=1000.).contains(&push.x) && push.z == 64.);
    assert_eq!(combat(&mut ant, &[COND_FLIPPED]), "SCHED_ANTLION_FLIP");
    assert!(!ant.flipped, "taken");
    // The gun needs no damage; in the air nothing turns it.
    ant.struck(
        Struck {
            on_ground: false,
            ..hit(0., false, true)
        },
        "ACT_GLIDE",
    );
    assert!(!ant.flipped);
    ant.struck(hit(0., false, true), "ACT_IDLE");
    assert!(ant.flipped);
    // On its back it is only shoved on.
    (ant.flipped, ant.orders) = (false, Vec::new());
    ant.struck(hit(0., false, true), "ACT_ANTLION_FLIP");
    assert!(!ant.flipped && ant.orders.len() == 1);
}

#[test]
fn a_thumper_drives_it_out_of_its_reach() {
    let mut ant = Antlion::new(false, false, 7);
    ant.thumper = Some(Heard {
        at: Vec3::new(-300., 0., 50.),
        radius: 1000.,
    });
    assert_eq!(combat(&mut ant, &[]), "SCHED_ANTLION_FLEE_THUMPER");
    let (mut npc, mut motor) = (AiNpc::new(1), FakeMotor::default());
    let (task, arg) = ("TASK_ANTLION_GET_THUMPER_ESCAPE_PATH", TaskArg::Number(0.));
    let status = ant.start_task(&mut npc, task, &arg, &Context::default(), &mut motor);
    assert_eq!(status, Some(TaskStatus::Complete));
    let goal = motor.path.expect("a way out");
    let distance = goal.truncate().distance(glam::Vec2::new(-300., 0.));
    assert!((1032. ..=1064.).contains(&distance), "{distance}");
    assert!(goal.x > 0., "away from it");
    // A mapper's flee point goes first.
    ant.flee_points = [Vec3::Y * 700.].into();
    ant.start_task(&mut npc, task, &arg, &Context::default(), &mut motor);
    assert_eq!(motor.path, Some(Vec3::Y * 700.));
}

#[test]
fn orders_send_it_to_a_fight_or_after_its_leader() {
    let mut ant = Antlion::new(false, false, 7);
    let mut npc = AiNpc::new(1);
    let mut choose = |ant: &mut Antlion, now: f64| ant.select_schedule(&mut npc, &at(now));
    ant.set_fight_goal(Some(Vec3::X * 1000.));
    ant.set_move_state(MoveState::FightToGoal, 0.);
    assert!(ant.ordered);
    assert_eq!(choose(&mut ant, 0.), "SCHED_ANTLION_RUN_TO_FIGHT_GOAL");
    assert!(!ant.ordered, "taken");
    ant.set_follow_goal(Some(Vec3::Y * 600.), 0.);
    // An ally goes back to its leader after ten to fifteen seconds; another never does.
    assert_eq!(choose(&mut ant, 20.), "SCHED_ANTLION_RUN_TO_FIGHT_GOAL");
    ant.allied = true;
    assert_eq!(choose(&mut ant, 20.), "SCHED_ANTLION_RUN_TO_FOLLOW_GOAL");
    assert!(ant.resumed_follow && ant.move_state == MoveState::Follow);
    // A leader out of sight and 3000 units off is given up.
    (ant.follow_goal, ant.follow_visible) = (Some(Vec3::Y * 3100.), false);
    assert_eq!(choose(&mut ant, 21.), "SCHED_ANTLION_BURROW_AWAY");
    assert!(!ant.takes_enemy(300., 1.) && ant.takes_enemy(300., 6.));
    assert!(!ant.takes_enemy(2100., 6.));
}
