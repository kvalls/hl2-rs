//! Companions the player walks into (SDK ai_basenpc.cpp TestPlayerPushing and CascadePlayerPush,
//! npc_playercompanion.cpp Touch and PredictPlayerPush): COND_PLAYER_PUSHING, on which they step
//! out of the way.
use super::{humanoid, AiClass, AiRuntime, Disposition, PlayerState};
use crate::ai::{conditions::COND_PLAYER_PUSHING, schedule::AiNpc};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeSet;

/// SF_NPC_NO_PLAYER_PUSHAWAY.
const NO_PUSHAWAY: u32 = 1 << 14;
/// How fast a player with no move key down has to go to push.
const PUSH_SPEED: f32 = 50.;
/// From this speed on a companion looks where the player will be in so many seconds.
const PREDICT_SPEED: f32 = 140.;
const PREDICT_SECONDS: f32 = 0.4;
/// The human hull and half the player's width.
const WIDTH: f32 = 26.;
const HEIGHT: f32 = 72.;
const PLAYER_HALF: f32 = 16.;
/// How near two bodies touch: movement stops one just short of the other.
const TOUCH: f32 = 1.;

/// The companions pushed since their last think, and where they may step to.
#[derive(serde::Serialize)]
pub struct Pushes {
    pushed: BTreeSet<usize>,
    #[serde(skip)]
    pub(super) spots: Spots,
}

impl Pushes {
    pub(super) fn new(world: &World) -> Self {
        let spots = world.entities.iter().filter(|e| {
            e.class() == "info_node_hint" && e.get("hinttype").map(str::trim) == Some("950")
        });
        Self {
            pushed: BTreeSet::new(),
            spots: Spots(spots.map(|e| (e.origin(), 0.)).collect()),
        }
    }
    /// One in a scene thinks on without use for a push, and each think lets go of it
    /// (ClearTransientConditions): the scene over, it does not step aside for an old one.
    pub(super) fn forget(&mut self, id: usize) {
        self.pushed.remove(&id);
    }
}

/// A map's places to step aside to (HINT_PLAYER_ALLY_MOVE_AWAY_DEST) and when each is free.
pub struct Spots(Vec<(Vec3, f64)>);

impl Spots {
    /// The nearest free one 28 to 240 units from `feet`, unless the player is nearer to it. The
    /// next NPC has to find its own for 0.1 s.
    pub fn take(&mut self, feet: Vec3, player: Vec3, now: f64) -> Option<Vec3> {
        let (spot, free) = self
            .0
            .iter_mut()
            .filter(|(spot, free)| (28. ..=240.).contains(&spot.distance(feet)) && *free <= now)
            .min_by(|a, b| a.0.distance(feet).total_cmp(&b.0.distance(feet)))?;
        if spot.distance(feet) >= spot.distance(player) {
            return None;
        }
        *free = now + 0.1;
        Some(*spot)
    }
}

/// CNPC_PlayerCompanion.
pub(super) fn companion(class: &AiClass) -> bool {
    matches!(class, AiClass::Humanoid(h) if matches!(h.kind, humanoid::Kind::Companion { .. }))
}

/// What a companion says as it starts a schedule: CAI_PlayerAlly::OnStartSchedule, and
/// TASK_MOVE_AWAY_PATH out of the player's way.
pub(super) fn concept(schedule: Option<&str>, pushed: bool) -> Option<&'static str> {
    match schedule? {
        "SCHED_HIDE_AND_RELOAD" => Some("TLK_HIDEANDRELOAD"),
        "SCHED_MOVE_AWAY" if pushed => Some("TLK_PLPUSH"),
        _ => None,
    }
}

fn pushes(player: &PlayerState) -> bool {
    !player.noclip
        && !player.dead
        && (player.walks || player.velocity.truncate().length() > PUSH_SPEED)
}

fn touches(player: &PlayerState, feet: Vec3) -> bool {
    let apart = (player.feet - feet).truncate().abs().max_element();
    let above = player.feet.z - feet.z;
    apart <= WIDTH / 2. + PLAYER_HALF + TOUCH
        && above <= HEIGHT + TOUCH
        && above >= 2. * (player.feet - player.center()).z - TOUCH
}

/// PredictPlayerPush: a fast player about to reach a companion.
fn predicts(player: &PlayerState, feet: Vec3) -> bool {
    let there = player.center() + player.velocity * PREDICT_SECONDS;
    let apart = feet + Vec3::Z * HEIGHT / 2. - there;
    player.velocity.length() >= PREDICT_SPEED
        && apart.z < HEIGHT / 2.
        && apart.truncate().length() < WIDTH * 1.414
}

/// CascadePlayerPush: whether a friend at `other` stands behind one pushed at `feet`.
fn behind(player: &PlayerState, feet: Vec3, other: Vec3) -> bool {
    let away = (feet - player.feet).truncate().normalize_or_zero();
    let to = (other - feet).truncate();
    (other.z - feet.z).abs() < HEIGHT / 2. + 0.1
        && to.length() < WIDTH * 5. + 0.1
        && to.dot(away) > 0.
        && to.perp_dot(away).abs() < WIDTH + 0.1
}

/// A think takes a push. One that already steps aside and brakes for its spot starts over from
/// where it is (CNPC_PlayerCompanion::GatherConditions).
pub(super) fn hear(npc: &mut AiNpc, slowing: bool) {
    npc.conditions.set(COND_PLAYER_PUSHING);
    if slowing && npc.schedule.as_deref() == Some("SCHED_MOVE_AWAY") {
        npc.schedule = None;
    }
}

impl AiRuntime {
    /// Every tick: the companions the player touches. They hear of it at their next think.
    pub(super) fn note_pushes(
        &mut self,
        world: &World,
        scene: &Scene,
        player: PlayerState,
        precriminal: bool,
    ) {
        if !pushes(&player) {
            return;
        }
        let touched: Vec<usize> = self
            .actors
            .iter()
            .filter(|(&id, actor)| {
                companion(&actor.class)
                    && !self.pushes.pushed.contains(&id)
                    && touches(&player, scene.states[id].origin)
                    && scene.states[id].visible
                    && yields(world, id)
            })
            .map(|(&id, _)| id)
            .collect();
        for id in touched {
            self.pass_push(id, world, scene, (player, precriminal));
        }
    }
    /// At a companion's think: whether it was pushed since the last one, or is about to be.
    /// SelectSchedulePlayerPush minds neither before Gordon is wanted.
    pub(super) fn take_push(
        &mut self,
        id: usize,
        world: &World,
        scene: &Scene,
        player: PlayerState,
        precriminal: bool,
    ) -> bool {
        if pushes(&player)
            && companion(&self.actors[&id].class)
            && predicts(&player, scene.states[id].origin)
            && yields(world, id)
        {
            self.pass_push(id, world, scene, (player, precriminal));
        }
        self.pushes.pushed.remove(&id) && !precriminal
    }
    /// One pushed, and with it the friends that stand behind it in the player's way.
    fn pass_push(
        &mut self,
        id: usize,
        world: &World,
        scene: &Scene,
        (player, precriminal): (PlayerState, bool),
    ) {
        self.pushes.pushed.insert(id);
        let feet = scene.states[id].origin;
        let friends: Vec<usize> = self
            .actors
            .iter()
            .filter(|(&other, actor)| {
                other != id
                    && companion(&actor.class)
                    && behind(&player, feet, scene.states[other].origin)
                    && self.npc_disposition(world, other, id, precriminal) == Disposition::LI
            })
            .map(|(&other, _)| other)
            .collect();
        self.pushes.pushed.extend(friends);
    }
}

fn yields(world: &World, id: usize) -> bool {
    let flags = world.entities[id].get("spawnflags");
    flags
        .and_then(|f| f.trim().parse::<u32>().ok())
        .unwrap_or(0)
        & NO_PUSHAWAY
        == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walker(x: f32, speed: f32) -> PlayerState {
        PlayerState {
            feet: Vec3::X * x,
            velocity: Vec3::X * speed,
            walks: speed > 0.,
            ..Default::default()
        }
    }

    #[test]
    fn a_walking_player_pushes_whom_it_touches_and_whom_it_is_about_to_reach() {
        assert!(!pushes(&walker(0., 0.)));
        assert!(pushes(&walker(0., 10.)));
        assert!(!pushes(&PlayerState {
            noclip: true,
            ..walker(0., 190.)
        }));
        assert!(touches(&walker(-29.5, 0.), Vec3::ZERO));
        assert!(!touches(&walker(-31., 0.), Vec3::ZERO));
        // On its head, and on a ledge under its feet.
        assert!(touches(&walker(0., 0.), Vec3::Z * -72.));
        assert!(!touches(&walker(0., 0.), Vec3::Z * 80.));
        // 190 units a second go 76 in 0.4 s; the companion minds 36.8 around there.
        assert!(predicts(&walker(-110., 190.), Vec3::ZERO));
        assert!(!predicts(&walker(-115., 190.), Vec3::ZERO));
        assert!(!predicts(&walker(-60., 130.), Vec3::ZERO));
    }

    #[test]
    fn a_pushed_npc_takes_the_nearest_spot_that_the_player_is_not_nearer_to() {
        let spot = |x: f32| (Vec3::X * x, 0.);
        let mut spots = Spots(vec![spot(20.), spot(100.), spot(150.), spot(300.)]);
        let behind = Vec3::X * -30.;
        let taken = [0., 0., 0., 0.11].map(|now| spots.take(Vec3::ZERO, behind, now));
        let at = |x: f32| Some(Vec3::X * x);
        assert_eq!(taken, [at(100.), at(150.), None, at(100.)]);
        assert_eq!(spots.take(Vec3::ZERO, Vec3::X * 90., 1.), None);
    }

    #[test]
    fn a_push_passes_to_friends_close_behind_along_the_way() {
        let player = walker(-30., 100.);
        assert!(behind(&player, Vec3::ZERO, Vec3::new(100., 20., 0.)));
        assert!(!behind(&player, Vec3::ZERO, Vec3::new(140., 0., 0.)));
        assert!(!behind(&player, Vec3::ZERO, Vec3::new(60., 30., 0.)));
        assert!(!behind(&player, Vec3::ZERO, Vec3::new(-60., 0., 0.)));
        assert!(!behind(&player, Vec3::ZERO, Vec3::new(60., 0., 40.)));
    }

    #[test]
    fn a_push_while_it_brakes_makes_it_step_aside_anew() {
        for (schedule, slowing, kept) in [
            ("SCHED_MOVE_AWAY", false, true),
            ("SCHED_MOVE_AWAY", true, false),
            ("SCHED_IDLE_WALK", true, true),
        ] {
            let mut npc = AiNpc::new(0);
            npc.schedule = Some(schedule.into());
            hear(&mut npc, slowing);
            assert!(npc.conditions.has(COND_PLAYER_PUSHING));
            assert_eq!(npc.schedule.is_some(), kept, "{schedule} {slowing}");
        }
    }

    /// Two rebels in a row at 0 and 60, the first with these spawnflags: who minds the player.
    fn pushed(spawnflags: &str, player: PlayerState, precriminal: bool) -> [bool; 2] {
        let rebel = |x: &str, flags: &str| {
            let pairs = [
                ("classname", "npc_citizen"),
                ("citizentype", "3"),
                ("origin", x),
                ("spawnflags", flags),
            ];
            modkit_core::Entity {
                properties: pairs.map(|(k, v)| (k.into(), v.into())).to_vec(),
            }
        };
        let world = World {
            entities: vec![rebel("0 0 0", spawnflags), rebel("60 0 0", "0")],
            ..Default::default()
        };
        let scene = Scene::new(&world);
        let mut ai = AiRuntime::new(&world, None);
        ai.note_pushes(&world, &scene, player, precriminal);
        let heard = [0, 1].map(|id| ai.take_push(id, &world, &scene, player, precriminal));
        assert!(ai.pushes.pushed.is_empty(), "a think takes the push");
        heard
    }

    #[test]
    fn a_push_during_a_scene_is_forgotten() {
        let entity = |class: &str| modkit_core::Entity {
            properties: vec![("classname".into(), class.into())],
        };
        let world = World {
            entities: vec![entity("npc_alyx")],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        let mut ai = AiRuntime::new(&world, None);
        let mut controller = crate::npc::Controller::new(None, Default::default());
        let player = walker(-29., 100.);
        ai.note_pushes(&world, &scene, player, false);
        assert!(!ai.pushes.pushed.is_empty(), "the player touches her");
        ai.yield_to_script(0, &world, &mut scene, &mut controller);
        assert!(!ai.take_push(0, &world, &scene, walker(-90., 0.), false));
    }

    #[test]
    fn pushed_rebels_hear_of_it_unless_their_spawnflag_or_the_story_forbids_it() {
        assert_eq!(pushed("0", walker(-29., 100.), false), [true, true]);
        assert_eq!(pushed("0", walker(-29., 0.), false), [false, false]);
        assert_eq!(pushed("16384", walker(-29., 100.), false), [false, false]);
        assert_eq!(pushed("0", walker(-29., 100.), true), [false, false]);
        // Not there yet, but 0.4 s away.
        assert_eq!(pushed("0", walker(-100., 190.), false), [true, true]);
    }
}
