use super::*;
use crate::ai::schedule::{Goal, MoveStatus};

fn goal(pairs: &[(&str, &str)]) -> Entity {
    Entity {
        properties: (pairs.iter())
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    }
}
/// A motor whose cover places are given; it takes the first that the tactics allow.
#[derive(Default)]
struct Ground {
    places: Vec<Vec3>,
    tactics: Tactics,
    searches: Vec<Option<Vec3>>,
    path: Option<Vec3>,
}
impl Ground {
    fn search(&mut self, near: Option<Vec3>, max: f32) -> Option<Vec3> {
        self.searches.push(near);
        let from = near.unwrap_or(Vec3::ZERO);
        let places = self.places.iter().copied();
        let mut allowed = places.filter(|p| p.distance(from) < max);
        allowed.find(|&p| behind(&self.tactics.fronts, p))
    }
}
impl Motor for Ground {
    fn set_activity(&mut self, _activity: &str) {}
    fn activity_finished(&self) -> bool {
        true
    }
    fn stop_moving(&mut self) -> bool {
        true
    }
    fn face(&mut self, _goal: Goal) -> bool {
        true
    }
    fn path_to(&mut self, goal: Vec3, _run: bool) -> bool {
        self.path = Some(goal);
        true
    }
    fn movement(&self) -> MoveStatus {
        MoveStatus::Idle
    }
    fn set_tactics(&mut self, tactics: &Tactics) {
        self.tactics = tactics.clone();
    }
    fn find_cover(&mut self, _threat: Vec3, _eye: Vec3, _min: f32, max: f32) -> Option<Vec3> {
        self.search(None, max)
    }
    fn find_cover_near(
        &mut self,
        near: Vec3,
        _threat: (Vec3, Vec3),
        _min: f32,
        max: f32,
    ) -> Option<Vec3> {
        self.search(Some(near), max)
    }
}
fn fighter() -> AiNpc {
    let mut npc = AiNpc::new(1);
    npc.state = NpcState::Combat;
    npc.enemy = Some(9);
    npc
}
fn standoff(aggressiveness: i32, pairs: &[(&str, &str)]) -> Standoff {
    let mut standoff = Standoff::new(5, Params::of(&goal(pairs), aggressiveness), 0., 7);
    standoff.facts.weapon = Some("weapon_smg1".into());
    standoff.facts.low_cover = Some(true);
    standoff
}
fn facing_enemy(now: f64) -> Context {
    Context {
        now,
        enemy: Some((9, Vec3::X * 1000.)),
        ..Default::default()
    }
}

#[test]
fn aggressiveness_sets_bursts_rests_and_the_time_to_give_up() {
    let timid = Params::of(&goal(&[("AbandonIfEnemyHides", "1")]), 0);
    assert_eq!((timid.rest, timid.shots), ((4., 8.), (2, 4)));
    assert_eq!((timid.odds_cover, timid.abandon_after), (50, 30.));
    // Without AbandonIfEnemyHides nobody gives up; values outside the table take its ends.
    let bold = Params::of(&goal(&[("PlayerBattleline", "0")]), 9);
    assert_eq!((bold.shots, bold.abandon_after), ((100, 100), 0.));
    assert!(!bold.cover_on_reload && !bold.player_is_battle_line);
    let custom = goal(&[("CustomMinShots", "7"), ("CustomMaxTimeShots", "4")]);
    let custom = Params::of(&custom, CUSTOM);
    assert_eq!((custom.shots, custom.rest), ((7, 25), (2.5, 4.)));
}

#[test]
fn only_armed_fighters_that_can_crouch_take_part() {
    let mut npc = fighter();
    let mut s = standoff(2, &[]);
    assert!(s.can_select(&npc));
    npc.state = NpcState::Alert;
    assert!(!s.can_select(&npc) && s.active);
    npc.state = NpcState::Combat;
    s.facts.low_cover = None;
    assert!(
        !s.can_select(&npc) && s.active,
        "its model is not there yet"
    );
    s.facts.low_cover = Some(false);
    assert!(!s.can_select(&npc) && !s.active, "it leaves the standoff");
}

#[test]
fn cover_comes_first_then_the_fight() {
    let mut npc = fighter();
    let mut s = standoff(2, &[]);
    assert_eq!(s.select(&mut npc, 1.), Some("SCHED_TAKE_COVER_FROM_ENEMY"));
    assert_eq!(s.sentences, ["METROPOLICE_SO_FORCE_COVER"]);
    assert_eq!(s.select(&mut npc, 2.), None);
    npc.conditions.set(COND_LOW_PRIMARY_AMMO);
    assert_eq!(s.select(&mut npc, 3.), Some("SCHED_HIDE_AND_RELOAD"));
    assert_eq!(s.sentences.pop(), Some("METROPOLICE_COVER_LOW_AMMO"));
    s.stop();
    assert_eq!(s.sentences.pop(), Some("METROPOLICE_SO_END"));
    let mut bold = standoff(4, &[]);
    assert_eq!(bold.select(&mut npc, 3.), Some("SCHED_RELOAD"));
}

#[test]
fn a_crouching_fighter_stands_up_to_find_an_enemy_and_then_forgets_it() {
    let mut npc = fighter();
    let mut s = standoff(2, &[]);
    s.select(&mut npc, 0.);
    s.posture = Posture::Crouching;
    npc.conditions.set(COND_ENEMY_OCCLUDED);
    assert_eq!(s.select(&mut npc, 1.), Some("SCHED_STANDOFF"));
    assert_eq!(s.posture, Posture::Peeking);
    assert!(!s.forgets_enemy(1.));
    assert_eq!(s.select(&mut npc, 2.), None);
    assert!(s.forgets_enemy(2.) && !s.forgets_enemy(2.1));
    // Not again within three seconds.
    s.select(&mut npc, 4.);
    assert!(!s.forgets_enemy(4.));
    s.select(&mut npc, 5.);
    assert!(s.forgets_enemy(5.));
}

#[test]
fn cover_is_searched_near_the_battle_line_and_behind_it() {
    let line = Front {
        point: Vec3::X * 300.,
        ahead: Vec3::X,
    };
    let mut s = standoff(2, &[("HintGroupChangeReaction", "2")]);
    s.running = true;
    s.facts.line = Some(line.point);
    s.facts.tactics.fronts = vec![line];
    let mut ground = Ground {
        places: vec![Vec3::X * 350., Vec3::X * 250., Vec3::X * 20.],
        ..Default::default()
    };
    let task = "TASK_FIND_COVER_FROM_ENEMY";
    let done = s.start_task(&fighter(), task, &facing_enemy(1.), &mut ground);
    assert_eq!(done, Some(TaskStatus::Complete));
    assert_eq!(ground.path, Some(Vec3::X * 250.));
    // Later the NPC keeps to the cover nearest to it.
    ground.searches.clear();
    s.start_task(&fighter(), task, &facing_enemy(2.), &mut ground);
    assert_eq!(ground.searches, [None]);
    // Only places in front of the line are left: better those than none, once it looks anew.
    ground.places = vec![Vec3::X * 350.];
    let kept = s.start_task(&fighter(), task, &facing_enemy(3.), &mut ground);
    assert_eq!(kept, Some(TaskStatus::Failed));
    s.constraints_changed(3.);
    let moved = s.start_task(&fighter(), task, &facing_enemy(3.1), &mut ground);
    assert_eq!(moved, Some(TaskStatus::Complete));
    assert_eq!(ground.tactics.fronts.len(), 1, "the lines hold again");
}

#[test]
fn low_cover_makes_the_fighter_crouch() {
    let mut s = standoff(2, &[]);
    s.running = true;
    s.facts.tactics.low_cover = Arc::from([Vec3::new(100., 0., 4.)]);
    let mut ground = Ground {
        places: vec![Vec3::X * 100.],
        ..Default::default()
    };
    s.start_task(
        &fighter(),
        "TASK_FIND_COVER_FROM_ENEMY",
        &facing_enemy(1.),
        &mut ground,
    );
    assert_eq!(s.tactics().posture, Posture::Crouching);
    assert_eq!(
        Posture::Crouching.translate("ACT_IDLE"),
        Some("ACT_COVER_LOW")
    );
    assert_eq!(
        Posture::Peeking.translate("ACT_IDLE"),
        Some("ACT_RANGE_AIM_LOW")
    );
    assert_eq!(Posture::Standing.translate("ACT_IDLE"), None);
}

#[test]
fn an_enemy_out_of_sight_too_long_is_lost() {
    let mut npc = fighter();
    npc.enemies.update(Some(9), Vec3::ZERO, 0., true, 0.);
    let mut s = standoff(2, &[("AbandonIfEnemyHides", "1")]);
    s.running = true;
    s.note_enemy(&npc, 9.);
    assert!(!s.enemy_lost);
    s.note_enemy(&npc, 10.5);
    assert!(s.enemy_lost);
    // An enemy others told of: twice the time.
    let mut told = fighter();
    told.enemies.update(Some(9), Vec3::ZERO, 0., false, 0.);
    s.note_enemy(&told, 10.5);
    assert!(!s.enemy_lost);
}
