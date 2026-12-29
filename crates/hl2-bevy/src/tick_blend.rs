//! Entities, the view and the scene clock drawn blended across one tick, like retail single
//! player draws every entity simulated and animated each tick: one tick back, between its last
//! two tick values (Source SDK `game/client/c_baseentity.cpp` `GetInterpolationAmount`). That
//! covers the predicted local player, physics props, pushers such as doors and trains, and
//! NPCs, which HL2-RS moves and animates every tick (retail moves its NPCs at think rate and
//! draws them `cl_interp` back instead). An entity's base sequence time is blended with its
//! root, so feet stay planted; the scene clock is blended for whatever presentation samples
//! time (the viewmodel, its bob, screen shake). A body's bones are blended with its root, as
//! retail's physics places every solid between two of its steps. View angles stay per frame.
use bevy::prelude::{
    App, DetectChanges, Fixed, FixedUpdate, IntoScheduleConfigs, Plugin, Query, Res, ResMut,
    Resource, RunFixedMainLoop, Time, Vec3,
};

use crate::{gameplay::Gameplay, rendering::SourceEntity, simulation::Simulation};
use hl2_simulation::entities::Scene;
use std::collections::BTreeMap;

/// One tick's move over this distance (units) is a teleport and is not blended: an
/// approximation of retail's no-interpolation flag.
const SNAP: f32 = 128.;
/// A clock or sequence time that moved back, or ahead by more than this (seconds), restarted
/// or jumped: drawn at its current value.
const TIME_SNAP: f64 = 0.1;

type Pose = (glam::Vec3, glam::Quat);

/// The blend as a presentation system takes it (absent in headless setups without the plugin).
pub(crate) type Blend<'w> = Option<Res<'w, TickBlend>>;

/// The values at the start of the current tick and how far the frame is into it.
#[derive(Resource, Default)]
pub struct TickBlend {
    /// Each drawn entity root's pose by entity id, reused across ticks.
    previous: Vec<Option<Pose>>,
    /// Each drawn entity's base sequence (a hash of its name) and its time, by entity id.
    previous_sequence: Vec<Option<(u64, f32)>>,
    previous_view: Option<Vec3>,
    previous_time: Option<f64>,
    punch: Option<glam::Vec3>,
    /// The bones of every body (`Scene::ragdoll_matrices`) and the ragdoll frame they are of.
    bodies: BTreeMap<usize, Vec<glam::Mat4>>,
    bodies_frame: Option<u64>,
    /// Ground NPCs' eased step heights by entity id (see [`track_npc_steps`]).
    steps: Vec<NpcStep>,
    /// `Time<Fixed>::overstep_fraction`: 0 at the previous tick, toward 1 at the current one.
    alpha: f32,
}

/// One ground NPC's step smoothing: its root at the last tick and how far its drawn height
/// sat from its real one after the previous tick and after the current one.
#[derive(Clone, Copy, Debug, Default)]
struct NpcStep {
    smoothing: modkit_core::step_smoothing::StepSmoothing,
    last: Option<glam::Vec3>,
    previous: f32,
    current: f32,
}

impl TickBlend {
    /// Entity `id` as drawn this frame, given its pose at the current tick.
    pub fn pose(&self, id: usize, current: Pose) -> Pose {
        let mut pose = match self.previous.get(id).copied().flatten() {
            Some(previous) => blend_pose(previous, current, self.alpha),
            None => current,
        };
        if let Some(step) = self.steps.get(id) {
            pose.0.z += step.previous + (step.current - step.previous) * self.alpha;
        }
        pose
    }
    /// `pose` of an entity that may have become a body in this tick: that moves its root from
    /// the feet to the hip, which is no way it went.
    fn root(&self, scene: &Scene, id: usize, current: Pose) -> Pose {
        if scene.ragdoll_matrices.contains_key(&id) && !self.bodies.contains_key(&id) {
            return current;
        }
        self.pose(id, current)
    }
    /// Keeps the bones of every body as they are now; copies nothing while all bodies rest.
    fn keep_bodies(&mut self, scene: &Scene) {
        if self.bodies_frame == Some(scene.ragdoll_frame) {
            return;
        }
        self.bodies_frame = Some(scene.ragdoll_frame);
        (self.bodies).retain(|id, _| scene.ragdoll_matrices.contains_key(id));
        for (&id, bones) in &scene.ragdoll_matrices {
            self.bodies.entry(id).or_default().clone_from(bones);
        }
    }
    /// Body `id`'s bones at the previous tick and at the current one, when it moved between them.
    fn moved_body<'a>(
        &'a self,
        scene: &'a Scene,
        id: usize,
    ) -> Option<(&'a [glam::Mat4], &'a [glam::Mat4])> {
        if self.bodies_frame == Some(scene.ragdoll_frame) {
            return None;
        }
        let (before, now) = (self.bodies.get(&id)?, scene.ragdoll_matrices.get(&id)?);
        (before.len() == now.len() && before != now).then_some((before, now))
    }
    /// What tells body `id` as drawn this frame from the same tick's other frames: 0 at rest.
    pub(crate) fn body_key(&self, scene: &Scene, id: usize) -> u32 {
        self.moved_body(scene, id)
            .map_or(0, |_| self.alpha.to_bits() | 1)
    }
    /// The bones of a body that moves as drawn this frame. They hang from its root, which is
    /// blended too: with those of the current tick alone, limbs that lie still would jump
    /// against the hip's way in every tick.
    pub(crate) fn body(&self, scene: &Scene, id: usize) -> Option<Vec<glam::Mat4>> {
        let (before, now) = self.moved_body(scene, id)?;
        let bones = before.iter().zip(now);
        Some(bones.map(|(b, n)| *b + (*n - *b) * self.alpha).collect())
    }
    /// The view origin as drawn this frame, given its value at the current tick.
    pub fn view(&self, current: Vec3) -> Vec3 {
        match self.previous_view {
            Some(previous) if previous != current && previous.distance(current) <= SNAP => {
                previous.lerp(current, self.alpha)
            }
            _ => current,
        }
    }
    /// The scene clock as drawn this frame, given its value at the current tick.
    pub fn time(&self, current: f64) -> f64 {
        blend_time(self.previous_time, current, self.alpha)
    }
    /// The view punch as drawn this frame, given its value at the current tick.
    pub fn punch(&self, current: glam::Vec3) -> glam::Vec3 {
        self.punch.map_or(current, |p| p.lerp(current, self.alpha))
    }
    /// Entity `id`'s base sequence time as drawn this frame, given its sequence and time at the
    /// current tick; a sequence that changed this tick is drawn from its current time.
    pub fn sequence_time(&self, id: usize, sequence: &str, current: f32) -> f32 {
        match self.previous_sequence.get(id).copied().flatten() {
            Some((hash, previous)) if hash == sequence_hash(sequence) => {
                blend_time(Some(f64::from(previous)), f64::from(current), self.alpha) as f32
            }
            _ => current,
        }
    }
}

/// `previous` toward `current` by `alpha`; exactly `current` when nothing moved or it jumped.
fn blend_pose(previous: Pose, current: Pose, alpha: f32) -> Pose {
    if previous == current || previous.0.distance(current.0) > SNAP {
        return current;
    }
    (
        previous.0.lerp(current.0, alpha),
        previous.1.slerp(current.1, alpha),
    )
}

/// `previous` toward `current` by `alpha`; `current` when the time went back or leapt ahead.
fn blend_time(previous: Option<f64>, current: f64, alpha: f32) -> f64 {
    match previous {
        Some(previous) if previous <= current && current - previous <= TIME_SNAP => {
            previous + (current - previous) * f64::from(alpha)
        }
        _ => current,
    }
}

/// FNV-1a of a sequence name: compares names without keeping a copy per entity.
fn sequence_hash(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// An entity's pose at the current tick: its physics body, else its scene state.
fn tick_pose(game: &Gameplay, sim: &Simulation, id: usize) -> Option<Pose> {
    let state = game.scene.states.get(id)?;
    Some(
        sim.physics
            .entity_pose(id)
            .unwrap_or((state.origin, state.rotation)),
    )
}

/// Entity `id`'s pose as drawn this frame (blended when `blend` is present).
pub(crate) fn drawn_pose(
    game: &Gameplay,
    sim: &Simulation,
    blend: Option<&TickBlend>,
    id: usize,
) -> Option<Pose> {
    let current = tick_pose(game, sim, id)?;
    Some(blend.map_or(current, |b| b.root(&game.scene, id, current)))
}

/// The scene clock as drawn this frame (blended when `blend` is present).
pub(crate) fn drawn_time(game: &Gameplay, blend: Option<&TickBlend>) -> f64 {
    blend.map_or(game.scene.time, |b| b.time(game.scene.time))
}

/// Entity `id`'s base sequence time as drawn this frame (blended when `blend` is present).
pub(crate) fn drawn_sequence_time(game: &Gameplay, blend: Option<&TickBlend>, id: usize) -> f32 {
    let current = game.scene.animation_time(id);
    match (blend, game.scene.states.get(id)) {
        (Some(blend), Some(state)) => blend.sequence_time(id, &state.animation, current),
        _ => current,
    }
}

/// Whether the tick now running is the frame's last: only its starting values are drawn, so
/// earlier ticks of a frame that runs several need not record theirs. Inside the fixed loop the
/// overstep is what remains after this tick.
fn last_tick_of_frame(fixed: &Time<Fixed>) -> bool {
    fixed.overstep() < fixed.timestep()
}

/// Records the view origin, the clock and every drawn entity root's pose and sequence before
/// the frame's last tick, stepping or not, so a paused scene presents exactly its current values.
fn record(
    mut blend: ResMut<TickBlend>,
    fixed: Res<Time<Fixed>>,
    sim: Res<Simulation>,
    game: Option<Res<Gameplay>>,
    roots: Query<&SourceEntity>,
    performance: Option<Res<crate::performance::Performance>>,
) {
    if !last_tick_of_frame(&fixed) {
        return;
    }
    let _timing = crate::performance::scope(performance.as_deref(), "tick_blend");
    let blend = &mut *blend;
    blend.previous_view = Some(sim.view_origin());
    blend.previous.clear();
    blend.previous_sequence.clear();
    let Some(game) = game else {
        blend.previous_time = None;
        blend.punch = None;
        return;
    };
    blend.previous_time = Some(game.scene.time);
    blend.punch = Some(game.inventory.punch.angle);
    blend.keep_bodies(&game.scene);
    let len = game.scene.states.len();
    blend.previous.resize(len, None);
    blend.previous_sequence.resize(len, None);
    for root in &roots {
        let id = root.0;
        if blend.previous.get(id).is_some_and(Option::is_none) {
            blend.previous[id] = tick_pose(&game, &sim, id);
            blend.previous_sequence[id] = game.scene.states.get(id).map(|state| {
                (
                    sequence_hash(&state.animation),
                    game.scene.animation_time(id),
                )
            });
        }
    }
}

/// After every tick: eases each ground NPC's drawn height over the steps it just took
/// (`modkit_core::step_smoothing`, one step per 0.1 s think), the stand-in for retail step
/// simulation spreading a think's move over the ticks to the next think. Flying NPCs, ragdolls,
/// killed NPCs and moves larger than a step (falls, teleports) are drawn at their real height.
fn track_npc_steps(
    mut blend: ResMut<TickBlend>,
    sim: Res<Simulation>,
    game: Option<Res<Gameplay>>,
    performance: Option<Res<crate::performance::Performance>>,
) {
    use modkit_core::step_smoothing::{NPC_SPEED, STEP_SIZE};
    let Some(game) = game else {
        blend.steps.clear();
        return;
    };
    let _timing = crate::performance::scope(performance.as_deref(), "npc_steps");
    let steps = &mut blend.steps;
    steps.resize(game.scene.states.len(), NpcStep::default());
    for (id, step) in steps.iter_mut().enumerate() {
        let tracked = game.ai.actors.contains_key(&id)
            && game.scene.states[id].visible
            && !game.scene.states[id].killed
            && !game.scene.ragdoll_matrices.contains_key(&id)
            && !game
                .world
                .entities
                .get(id)
                .is_some_and(|e| hl2_simulation::ai::spawn::flies(e.class()));
        let origin = tracked.then(|| tick_pose(&game, &sim, id)).flatten();
        let Some(origin) = origin.map(|(origin, _)| origin) else {
            *step = NpcStep::default();
            continue;
        };
        let walked = step.last.is_some_and(|last| {
            (origin.z - last.z).abs() <= STEP_SIZE + 0.5 && last.distance(origin) <= SNAP
        });
        let drawn =
            step.smoothing
                .update(origin.z, 0., walked, NPC_SPEED, modkit_core::movement::TICK);
        step.previous = step.current;
        step.current = drawn - origin.z;
        step.last = Some(origin);
    }
}

/// How far this frame is into the tick; a newly installed map drops the old map's values.
fn advance(mut blend: ResMut<TickBlend>, fixed: Res<Time<Fixed>>, game: Option<Res<Gameplay>>) {
    if game.is_some_and(|g| g.is_added()) {
        blend.previous.clear();
        blend.previous_sequence.clear();
        blend.previous_view = None;
        blend.previous_time = None;
        blend.punch = None;
        blend.steps.clear();
        blend.bodies.clear();
        blend.bodies_frame = None;
    }
    blend.alpha = fixed.overstep_fraction().clamp(0., 1.);
}

pub struct TickBlendPlugin;
impl Plugin for TickBlendPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TickBlend>()
            .add_systems(FixedUpdate, record.before(crate::io_trace::flush))
            .add_systems(
                FixedUpdate,
                track_npc_steps.after(crate::simulation::fixed_step),
            )
            .add_systems(
                RunFixedMainLoop,
                advance
                    .in_set(bevy::app::RunFixedMainLoopSystems::AfterFixedMainLoop)
                    .before(crate::camera::present_player_view),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, yaw: f32) -> Pose {
        (glam::Vec3::new(x, 0., 0.), glam::Quat::from_rotation_z(yaw))
    }

    #[test]
    fn a_pose_moves_from_the_previous_tick_to_the_current_one() {
        let (from, to) = (at(0., 0.), at(10., 1.));
        assert_eq!(blend_pose(from, to, 0.).0, from.0);
        assert!(blend_pose(from, to, 0.).1.angle_between(from.1) < 1e-5);
        assert_eq!(blend_pose(from, to, 1.).0, to.0);
        assert!(blend_pose(from, to, 1.).1.angle_between(to.1) < 1e-5);
        let half = blend_pose(from, to, 0.5);
        assert_eq!(half.0.x, 5.);
        assert!((half.1.angle_between(from.1) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn a_ground_npc_is_drawn_at_its_eased_step_height() {
        let mut blend = TickBlend {
            alpha: 0.5,
            ..Default::default()
        };
        blend.steps = vec![
            NpcStep::default(),
            NpcStep {
                previous: -10.,
                current: -5.,
                ..Default::default()
            },
        ];
        // An entity without step smoothing is drawn at its pose.
        assert_eq!(blend.pose(0, at(3., 0.)).0, at(3., 0.).0);
        // Halfway through the tick, halfway between the two eased offsets.
        let drawn = blend.pose(1, (glam::Vec3::new(0., 0., 18.), glam::Quat::IDENTITY));
        assert_eq!(drawn.0.z, 18. - 7.5);
    }

    /// Shots push a body's hip; the leg that lies on the ground stays there in every frame.
    #[test]
    fn a_limb_that_lies_still_stays_in_place_while_the_hip_moves() {
        let bone = |x: f32| glam::Mat4::from_translation(glam::Vec3::X * x);
        let mut scene = Scene::default();
        let mut blend = TickBlend {
            alpha: 0.25,
            previous: vec![Some(at(-30., 0.))],
            ..Default::default()
        };
        blend.keep_bodies(&scene);
        // The tick he falls in: drawn where the body is, not on the way from his feet.
        scene.ragdoll_matrices.insert(0, vec![bone(0.), bone(10.)]);
        scene.ragdoll_frame += 1;
        assert_eq!(blend.root(&scene, 0, at(0., 0.)).0.x, 0.);
        assert_eq!(
            (blend.body(&scene, 0), blend.body_key(&scene, 0)),
            (None, 0)
        );
        // The hip goes 4 units, the leg (bone 1) stays at 10.
        blend.keep_bodies(&scene);
        blend.previous = vec![Some(at(0., 0.))];
        scene.ragdoll_matrices.insert(0, vec![bone(0.), bone(6.)]);
        scene.ragdoll_frame += 1;
        let keys = [0., 0.25, 0.5, 1.].map(|alpha| {
            blend.alpha = alpha;
            let hip = blend.root(&scene, 0, at(4., 0.)).0.x;
            let bones = blend.body(&scene, 0).unwrap();
            assert_eq!(hip, 4. * alpha);
            assert_eq!(hip + bones[1].w_axis.x, 10., "{alpha}");
            blend.body_key(&scene, 0)
        });
        assert!(keys.windows(2).all(|k| k[0] != k[1]) && !keys.contains(&0));
        // At rest, or paused, it is drawn exactly as it lies.
        blend.keep_bodies(&scene);
        assert_eq!(
            (blend.body(&scene, 0), blend.body_key(&scene, 0)),
            (None, 0)
        );
    }

    #[test]
    fn unmoved_missing_and_teleported_values_are_exactly_current() {
        let still = at(3., 0.25);
        let drawn = blend_pose(still, still, 0.37);
        assert_eq!(drawn.0.to_array(), still.0.to_array());
        assert_eq!(drawn.1.to_array(), still.1.to_array());
        assert_eq!(blend_pose(at(0., 0.), at(500., 0.), 0.5).0.x, 500.);
        let mut blend = TickBlend {
            alpha: 0.5,
            ..Default::default()
        };
        assert_eq!(blend.pose(4, still).0, still.0);
        assert_eq!(blend.view(Vec3::X), Vec3::X);
        blend.previous = vec![None, Some(at(0., 0.))];
        blend.previous_view = Some(Vec3::ZERO);
        assert_eq!(blend.pose(1, at(2., 0.)).0.x, 1.);
        assert_eq!(blend.view(Vec3::new(4., 0., 0.)).x, 2.);
        assert_eq!(blend.view(Vec3::new(400., 0., 0.)).x, 400.);
    }

    #[test]
    fn the_clock_and_sequences_are_drawn_between_ticks() {
        let mut blend = TickBlend {
            alpha: 0.25,
            previous_time: Some(10.),
            ..Default::default()
        };
        assert!((blend.time(10.015) - 10.00375).abs() < 1e-9);
        // A paused scene (no tick advanced the clock) draws exactly its time.
        assert_eq!(blend.time(10.), 10.);
        // A clock that went back or leapt (a new map, a load) is drawn at its value.
        assert_eq!(blend.time(9.), 9.);
        assert_eq!(blend.time(12.), 12.);
        blend.previous_sequence = vec![None, Some((sequence_hash("run_all"), 1.))];
        assert!((blend.sequence_time(1, "run_all", 1.015) - 1.00375).abs() < 1e-6);
        // A sequence that changed or restarted this tick starts at its own time.
        assert_eq!(blend.sequence_time(1, "walk_all", 0.015), 0.015);
        assert_eq!(blend.sequence_time(1, "run_all", 0.015), 0.015);
        assert_eq!(blend.sequence_time(7, "run_all", 0.5), 0.5);
        blend.punch = Some(glam::Vec3::new(4., 0., 0.));
        assert_eq!(blend.punch(glam::Vec3::ZERO).x, 3.);
    }

    /// Only the last tick of a frame records (its values start the drawn blend), whether the
    /// frame runs one, two or three ticks.
    #[test]
    fn only_the_frames_last_tick_records() {
        use bevy::prelude::{ResMut, Resource};
        use bevy::time::{TimePlugin, TimeUpdateStrategy};
        #[derive(Resource, Default)]
        struct Ticks(Vec<bool>);
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(Time::<Fixed>::from_duration(
                std::time::Duration::from_millis(15),
            ))
            .init_resource::<Ticks>()
            .add_systems(
                FixedUpdate,
                |fixed: Res<Time<Fixed>>, mut ticks: ResMut<Ticks>| {
                    ticks.0.push(last_tick_of_frame(&fixed));
                },
            );
        // The first update starts the clock without a delta.
        app.update();
        for (ms, expected) in [
            (16, vec![true]),
            (30, vec![false, true]),
            (45, vec![false, false, true]),
            (5, vec![]),
        ] {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(ms),
            ));
            app.world_mut().resource_mut::<Ticks>().0.clear();
            app.update();
            assert_eq!(app.world().resource::<Ticks>().0, expected, "{ms} ms frame");
        }
    }
}
