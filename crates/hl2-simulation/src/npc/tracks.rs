//! Locomotion root-motion tracks: the forward-track check and the custom moves' tracks (SDK
//! ai_basenpc_schedule.cpp: CINE_MOVETO_CUSTOM and a scene MOVETO move with
//! ACT_SCRIPT_CUSTOM_MOVE when m_iszCustomMove or the event's style names a sequence, and
//! GetScriptCustomMoveSequence plays that sequence).
use super::{Controller, GoalBlockReason, GoalKey, Locomotion, MoveStyle};
use glam::{Vec2, Vec3};
use modkit_core::animation::{BlendAxis, PoseParameter, Rig, RootMotion};
use source_assets::models::MotionSequence;
use std::{collections::BTreeMap, sync::Arc};

/// A named looping sequence's central forward track (with the activity it must have,
/// when one is expected: the translated ACT_WALK/ACT_RUN a walk/run style plays).
pub(super) fn checked_track(
    sequences: &BTreeMap<String, MotionSequence>,
    name: &str,
    activity: Option<&str>,
) -> Result<RootMotion, GoalBlockReason> {
    let sequence = sequences
        .get(&name.to_lowercase())
        .ok_or_else(|| GoalBlockReason::MissingLocomotion(name.to_owned()))?;
    if activity.is_some_and(|a| !sequence.activity_name.eq_ignore_ascii_case(a))
        || sequence.flags & 1 == 0
    {
        return Err(GoalBlockReason::UnsupportedLocomotion(name.to_owned()));
    }
    let track = sequence
        .blends
        .get(sequence.central_blend)
        .ok_or_else(|| GoalBlockReason::UnsupportedLocomotion("central blend index".to_owned()))?;
    validate_forward_track(track)?;
    Ok(track.clone())
}

#[derive(Clone, Debug)]
pub(super) struct Aim {
    pub name: String,
    pub stride: Option<Arc<DirectionalStride>>,
}

/// The aiming walk/run (move and shoot) and the plain moves' directional strides.
#[derive(Clone, Debug, Default)]
pub(super) struct Strides {
    aim: BTreeMap<MoveStyle, Aim>,
    plain: BTreeMap<MoveStyle, Arc<DirectionalStride>>,
    /// Travel by sequence, for `bind_strides`.
    travel: BTreeMap<String, Travel>,
}

/// A sequence's travel in each of its blends, read before its clip is loaded.
#[derive(Clone, Debug)]
pub(super) struct Travel {
    blends: Vec<BlendTravel>,
    groups: [usize; 2],
}

/// How far one blend goes in a cycle, and how many cycles it makes a second.
#[derive(Clone, Copy, Debug)]
struct BlendTravel {
    displacement: Vec2,
    cycles: f32,
}

impl Travel {
    fn of(motion: &MotionSequence) -> Option<Self> {
        let travel = |track: &RootMotion| {
            Some(BlendTravel {
                displacement: track.movement(0., 1.).ok()?.position.truncate(),
                cycles: track.duration().ok()?.recip(),
            })
        };
        Some(Self {
            blends: motion.blends.iter().map(travel).collect::<Option<_>>()?,
            groups: motion.blend_dimensions,
        })
    }
}

impl Strides {
    pub fn get(&self, style: &MoveStyle) -> Option<&Aim> {
        self.aim.get(style)
    }
    pub fn len(&self) -> usize {
        self.aim.len()
    }
}

/// The travel of the same one-dimensional blend that poses the legs.
#[derive(Debug)]
pub(crate) struct DirectionalStride {
    axis: BlendAxis,
    pose: PoseParameter,
    blends: Vec<BlendTravel>,
    clip_duration: f32,
}

impl DirectionalStride {
    fn from_clip(rig: &Rig, name: &str, travel: &Travel) -> Option<Self> {
        let clip = rig.clips.get(name)?;
        let grid = clip.layer.blend.as_ref()?;
        let [Some(axis), None] = &grid.axes else {
            return None;
        };
        let pose = rig.pose_parameters.get(axis.parameter)?;
        let clip_duration = clip.duration();
        if !clip.looping
            || pose.name != "move_yaw"
            || grid.groups != travel.groups
            || grid.groups[1] != 1
            || grid.groups[0] < 2
            || clip_duration <= 0.
            || travel.blends.len() != grid.groups[0]
        {
            return None;
        }
        Some(Self {
            axis: axis.clone(),
            pose: pose.clone(),
            blends: travel.blends.clone(),
            clip_duration,
        })
    }

    /// The move_yaw blend at `yaw`.
    fn blend(&self, yaw: f32) -> BlendTravel {
        let at = self.pose.normalize(yaw);
        let (weight, lower) = self.axis.sample(&self.pose, at, self.blends.len());
        let (a, b) = (self.blends[lower], self.blends[lower + 1]);
        BlendTravel {
            displacement: a.displacement.lerp(b.displacement, weight),
            cycles: a.cycles + (b.cycles - a.cycles) * weight,
        }
    }

    /// Unscaled travel per cycle along `yaw` of the move_yaw blend at `yaw`.
    fn stride(&self, yaw: f32) -> Option<f32> {
        let axis = Vec2::from_angle(yaw.to_radians());
        let stride = self.blend(yaw).displacement.dot(axis);
        (stride.is_finite() && stride > 0.1).then_some(stride)
    }

    /// Unscaled ground speed (GetSequenceGroundSpeed): the steps to a side are shorter, and
    /// some of them quicker (Studio_CPS).
    fn speed(&self, yaw: f32) -> Option<f32> {
        let blend = self.blend(yaw);
        let speed = blend.displacement.length() * blend.cycles;
        (speed.is_finite() && speed > 0.1).then_some(speed)
    }

    pub(crate) fn seconds_for_step(&self, distance: f32, yaw: f32, scale: f32) -> Option<f32> {
        let stride = self.stride(yaw)? * scale;
        (stride > 0.1).then_some(distance * self.clip_duration / stride)
    }
}

impl Controller {
    /// Binds an actor's strides once its rig holds the clips `Locomotion::required_clips` named.
    pub fn bind_strides(&mut self, entity: usize, rig: &Rig) {
        if let Some(actor) = self.actors.get_mut(&entity) {
            actor.locomotion.bind_strides(rig);
            let variants = actor.variants.values_mut();
            variants.for_each(|locomotion| locomotion.bind_strides(rig));
        }
    }

    /// The speed at `yaw` from the body over the forward speed, of the actor's walk.
    #[cfg(test)]
    pub(crate) fn walk_ratio(&self, entity: usize, yaw: f32) -> Option<f32> {
        let locomotion = &self.actors.get(&entity)?.locomotion;
        let stride = locomotion.played_stride(MoveStyle::Walk, false)?;
        Some(stride.speed(yaw)? / stride.speed(0.)?)
    }

    /// The played walk/run's directional stride (the aiming one while move and shoot).
    pub(crate) fn movement_stride(
        &self,
        key: GoalKey,
        sequence: &str,
    ) -> Option<(&DirectionalStride, f32)> {
        let actor = self.actors.get(&key.actor)?;
        let goal = self.goals.get(&key)?;
        let stride = actor
            .locomotion
            .played_stride(goal.request.style, actor.aiming)?;
        let name = actor
            .locomotion
            .played_name(goal.request.style, actor.aiming);
        name.eq_ignore_ascii_case(sequence)
            .then_some((stride, actor.scale))
    }
}

/// CAI_BlendedMotor ground speed (GetSequenceGroundSpeed at the current move_yaw) over the
/// central track's forward speed: sideways and backward blends travel shorter strides, also
/// where the last step went around someone instead of to the waypoint (CAI_Motor::MoveFacing).
/// 1 without directional data, so the travel follows the central track as before.
pub(super) fn ground_ratio(actor: &super::Actor, goal: &super::Goal, track: &RootMotion) -> f32 {
    let ratio = || {
        let stride = actor
            .locomotion
            .played_stride(goal.request.style, actor.aiming)?;
        let waypoint = *goal.route.feet.get(goal.next)?;
        let aside = goal.sidestep.direction();
        let path = aside.unwrap_or_else(|| (waypoint - goal.feet).truncate());
        if path.length_squared() < 1e-6 {
            return None;
        }
        let path_yaw = path.y.atan2(path.x).to_degrees();
        let move_yaw = (path_yaw - goal.yaw + 540.).rem_euclid(360.) - 180.;
        let speed = stride.speed(move_yaw)?;
        let forward = track.movement(0., 1.).ok()?.position.x / track.duration().ok()?;
        let ratio = speed / forward;
        (ratio.is_finite() && ratio > 0.).then_some(ratio)
    };
    ratio().unwrap_or(1.)
}

impl Locomotion {
    fn played_stride(&self, style: MoveStyle, aiming: bool) -> Option<&DirectionalStride> {
        let style = self.resolved(style);
        match self.aim.get(&style).filter(|_| aiming) {
            Some(aim) => aim.stride.as_deref(),
            None => self.aim.plain.get(&style).map(Arc::as_ref),
        }
    }

    /// Tracks from named looping sequences with their expected activities (the
    /// sequence SelectWeightedSequence picks for the translated ACT_WALK/ACT_RUN).
    pub fn from_named(
        sequences: &BTreeMap<String, MotionSequence>,
        styles: [(MoveStyle, &str, &str); 2],
    ) -> Self {
        let mut result = Self::default();
        for (style, name, activity) in styles {
            if name.to_lowercase() != style.sequence() {
                result.names.insert(style, name.to_owned());
            }
            result.note_travel(name, sequences);
            match checked_track(sequences, name, Some(activity)) {
                Ok(track) => {
                    result.tracks.insert(style, track);
                }
                Err(reason) => {
                    result.failures.insert(style, reason);
                }
            }
        }
        result
    }

    fn note_travel(&mut self, name: &str, sequences: &BTreeMap<String, MotionSequence>) {
        let name = name.to_lowercase();
        if let Some(travel) = sequences.get(&name).and_then(Travel::of) {
            self.aim.travel.insert(name, travel);
        }
    }

    /// The directional strides of every move, once `rig` holds the clips. A move without
    /// them travels at its forward speed whichever way the body faces.
    pub(super) fn bind_strides(&mut self, rig: &Rig) {
        let travel = &self.aim.travel;
        let stride = |name: &str| {
            let name = name.to_lowercase();
            DirectionalStride::from_clip(rig, &name, travel.get(&name)?).map(Arc::new)
        };
        let plain = (self.tracks.keys())
            .filter_map(|&style| Some((style, stride(&self.sequence_name(style))?)))
            .collect();
        let aim: Vec<_> = self.aim.aim.values().map(|a| stride(&a.name)).collect();
        for (aim, stride) in self.aim.aim.values_mut().zip(aim) {
            aim.stride = stride;
        }
        self.aim.plain = plain;
    }

    /// The aiming walk and run, with their travel read beside the ground tracks.
    pub(crate) fn set_aim(
        &mut self,
        (walk, run): (&str, &str),
        sequences: &BTreeMap<String, MotionSequence>,
    ) {
        for (style, name) in [(MoveStyle::Walk, walk), (MoveStyle::Run, run)] {
            self.note_travel(name, sequences);
            let aim = Aim {
                name: name.to_owned(),
                stride: None,
            };
            self.aim.aim.insert(style, aim);
        }
    }

    /// One custom move's sequence and its central forward track, read at actor setup
    /// (d1_trainstation_01's vort_sweepy: Walk_all_HoldBroom). A missing or unusable
    /// sequence is kept as the failure and the custom move walks.
    pub fn set_custom(&mut self, name: &str, sequences: &BTreeMap<String, MotionSequence>) {
        match checked_track(sequences, name, None) {
            Ok(track) => {
                let style = MoveStyle::custom(name);
                self.note_travel(name, sequences);
                self.names.insert(style, name.to_lowercase()); // rig clips use lower case
                self.tracks.insert(style, track);
            }
            Err(reason) => {
                self.custom_failure = Some(reason);
            }
        }
    }
    /// The style that moves: a custom move without its own track walks.
    pub(super) fn resolved(&self, style: MoveStyle) -> MoveStyle {
        if matches!(style, MoveStyle::Custom(_)) && !self.tracks.contains_key(&style) {
            MoveStyle::Walk
        } else {
            style
        }
    }
}

pub(super) fn validate_forward_track(track: &RootMotion) -> Result<(), GoalBlockReason> {
    let error = || {
        GoalBlockReason::UnsupportedLocomotion(
            "only complete forward central tracks are supported".to_owned(),
        )
    };
    track
        .validate()
        .map_err(|e| GoalBlockReason::RootMotion(e.to_string()))?;
    if track
        .duration()
        .map_err(|e| GoalBlockReason::RootMotion(e.to_string()))?
        <= 0.
        || track
            .records
            .last()
            .is_none_or(|r| r.end_frame != track.frame_count as i32 - 1)
    {
        return Err(error());
    }
    let mut previous = 0.;
    for record in &track.records {
        let amount = (record.v0 + record.v1) * 0.5;
        // The classic zombie's walks drift sideways by ~1e-4 of their direction (0.01
        // units a cycle), the torso's crawl by 0.2 degrees (0.13 of 37.4 units) and the
        // burning walk (firewalk) by 0.67 degrees (0.41 of 34.7 units, 0.0024 short of
        // its mean speed along X); the motor moves
        // along the path at the ground speed, so such drift is ignored and the track
        // moves along +X.
        let drift = record.cumulative_position - Vec3::X * (previous + amount);
        if record.direction.distance(Vec3::X) > 0.015
            || record.end_yaw_degrees.abs() > 0.0001
            || record.v0 <= 0.
            || record.v1 <= 0.
            || drift.x.abs() > 0.001f32.max(1e-4 * amount)
            || drift.truncate().length() > 0.05f32.max(0.015 * amount)
            || drift.z.abs() > 0.001
        {
            return Err(error());
        }
        previous = record.cumulative_position.x;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::animation::MovementRecord;

    /// The step to the side is half as long and half as quick again.
    #[test]
    fn a_step_to_the_side_is_as_fast_as_its_own_cycle_makes_it() {
        let blend = |displacement, cycles| BlendTravel {
            displacement,
            cycles,
        };
        let (parameter, start, end) = (0, 0., 90.);
        let stride = DirectionalStride {
            axis: BlendAxis {
                parameter,
                start,
                end,
            },
            pose: PoseParameter {
                name: "move_yaw".into(),
                start,
                end,
                looping: 0.,
            },
            blends: vec![blend(Vec2::X * 80., 1.), blend(Vec2::Y * 40., 1.5)],
            clip_duration: 1.,
        };
        let of = |yaw: f32| (stride.stride(yaw).unwrap(), stride.speed(yaw).unwrap());
        assert_eq!(of(0.), (80., 80.));
        let (length, speed) = of(90.);
        assert!((length - 40.).abs() < 0.01 && (speed - 60.).abs() < 0.01);
        // Halfway: 40 ahead and 20 aside, five cycles in four seconds.
        assert!((of(45.).1 - 44.721 * 1.25).abs() < 0.01, "{:?}", of(45.));
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_combine_aim_cycles_follow_the_selected_stride() {
        let install = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&install).unwrap();
        let names = ["runaimall1", "runaimall1_sg"];
        let wanted = names.into_iter().map(str::to_owned).collect();
        let model = "models/combine_soldier.mdl";
        let sequences = source_assets::models::read_root_motion(&vfs, model, &wanted).unwrap();
        let rig = source_assets::animation::load(&vfs, model, &wanted).unwrap();
        for name in names {
            let stride =
                DirectionalStride::from_clip(&rig, name, &Travel::of(&sequences[name]).unwrap())
                    .unwrap();
            let forward = stride.seconds_for_step(128.86829, 0., 1.).unwrap();
            let left = stride.seconds_for_step(96.366234, -90., 1.).unwrap();
            let right = stride.seconds_for_step(97.01705, 90., 1.).unwrap();
            for elapsed in [forward, left, right] {
                assert!((elapsed - rig.clips[name].duration()).abs() < 1e-5);
            }
            assert_eq!(stride.seconds_for_step(0., 90., 1.), Some(0.));
            let sideways = stride.seconds_for_step(128.86829, 90., 1.).unwrap();
            assert!(sideways > 1.3 * forward);
            let scaled = stride.seconds_for_step(2. * 97.01705, 90., 2.).unwrap();
            assert!((scaled - right).abs() < 1e-5);
            assert_scene_steps(name, &stride);
        }
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_combine_run_legs_and_speed_follow_move_yaw() {
        let install = source_assets::install::discover().unwrap();
        let vfs = source_assets::vpk::Vfs::mount(&install).unwrap();
        let name = "runall";
        let wanted = [name.to_owned()].into();
        let model = "models/combine_soldier.mdl";
        let sequences = source_assets::models::read_root_motion(&vfs, model, &wanted).unwrap();
        let rig = source_assets::animation::load(&vfs, model, &wanted).unwrap();
        let stride =
            DirectionalStride::from_clip(&rig, name, &Travel::of(&sequences[name]).unwrap())
                .unwrap();
        // CAI_BlendedMotor: sideways and backward blends travel shorter strides.
        let forward = stride.stride(0.).unwrap();
        for yaw in [-90., 90., 180.] {
            let ratio = stride.stride(yaw).unwrap() / forward;
            assert!((0.6..0.9).contains(&ratio), "{yaw}: {ratio}");
        }
        // The legs sample the move_yaw blend instead of the forward central blend.
        let index = rig.pose_parameter("move_yaw").unwrap();
        let mut params = rig.default_pose_values();
        let mut legs = |yaw: f32| {
            params[index] = rig.pose_parameters[index].normalize(yaw);
            rig.local_pose_of(name, 0.2, &params, None)
        };
        let ahead = legs(0.);
        let central = rig.local_pose_of(name, 0.2, &[], None);
        let side = legs(90.);
        let moved = |a: &[modkit_core::animation::Pose], b: &[modkit_core::animation::Pose]| {
            a.iter()
                .zip(b)
                .map(|(a, b)| a.rotation.angle_between(b.rotation))
                .fold(0f32, f32::max)
        };
        assert!(moved(&ahead, &central) < 0.01);
        assert!(moved(&side, &central) > 0.3, "{}", moved(&side, &central));
    }

    fn assert_scene_steps(name: &str, stride: &DirectionalStride) {
        use crate::npc::{GoalKey, AI_SCENE};
        use modkit_core::{Entity, World};

        let world = World {
            entities: vec![Entity {
                properties: vec![("classname".into(), "npc_combine_s".into())],
            }],
            ..Default::default()
        };
        let mut scene = crate::entities::Scene::new(&world);
        let key = GoalKey {
            scene: AI_SCENE,
            event: 0,
            actor: 0,
        };
        scene.ai_register_move(key);
        for (feet, yaw, expected) in [
            (Vec3::Y * (97.01705 / 2.), 90., 0.3),
            (Vec3::new(128.86829 / 2., 97.01705 / 2., 0.), 0., 0.6),
            (Vec3::new(128.86829 / 2., 97.01705 / 2., 0.), 90., 0.6),
        ] {
            let ahead = crate::attention::Target::Entity(1);
            let facing = &mut scene.states[0].facing;
            facing.add((0., 1.), ahead, feet + Vec3::X * 64., 1.);
            let step = crate::npc::MotorStep {
                feet,
                yaw_degrees: yaw,
                animation: Some((name, 0.01)),
                progress: false.into(),
                yaw_speed: 450.,
                facing: None,
                stride: Some((stride, 1.)),
            };
            scene.apply_motor_step(key, &step);
            assert_eq!(scene.states[0].origin, feet);
            assert!((scene.animation_time(0) - expected).abs() < 1e-5);
        }
    }

    fn sequence(flags: u32, speed: f32) -> MotionSequence {
        MotionSequence {
            source_model: String::new(),
            sequence_id: 0,
            activity_name: String::new(),
            activity: 0,
            activity_weight: 0,
            flags,
            blend_dimensions: [1, 1],
            animation_indices: vec![0],
            blends: vec![RootMotion {
                fps: 10.,
                frame_count: 11,
                records: vec![MovementRecord {
                    end_frame: 10,
                    motion_flags: 1,
                    v0: speed,
                    v1: speed,
                    end_yaw_degrees: 0.,
                    direction: Vec3::X,
                    cumulative_position: Vec3::X * speed,
                }],
            }],
            central_blend: 0,
        }
    }

    #[test]
    fn a_custom_move_uses_its_sequence_or_walks() {
        let mut l = Locomotion::default();
        l.tracks
            .insert(MoveStyle::Walk, sequence(1, 80.).blends[0].clone());
        let broom = MoveStyle::custom("walk_all_HoldBroom");
        assert_eq!(l.resolved(broom), MoveStyle::Walk);
        assert_eq!(l.played_name(broom, false), "walk_all");
        let sequences = BTreeMap::from([
            ("walk_all_holdbroom".to_owned(), sequence(1, 40.)),
            ("walk_all_moderate".to_owned(), sequence(1, 60.)),
            ("broom_once".to_owned(), sequence(0, 40.)),
        ]);
        // Not looping: kept as the failure; the custom move walks.
        l.set_custom("broom_once", &sequences);
        assert_eq!(l.resolved(broom), MoveStyle::Walk);
        assert!(l.custom_failure.is_some());
        l.set_custom("Walk_all_HoldBroom", &sequences);
        assert_eq!(l.resolved(broom), broom);
        assert_eq!(l.played_name(broom, false), "walk_all_holdbroom");
        assert!(l.required_clips().contains("walk_all_holdbroom"));
        assert_eq!(l.track(broom).unwrap().records[0].v0, 40.);
        // An actor may have several (d3_breen_01's Breen); a scene names one as its style.
        l.set_custom("Walk_all_moderate", &sequences);
        let moderate = MoveStyle::parse("Walk_All_Moderate Close_Distance_Once").unwrap();
        assert_eq!(l.played_name(moderate, false), "walk_all_moderate");
        assert_eq!(l.played_name(broom, false), "walk_all_holdbroom");
        assert_eq!(MoveStyle::parse("Run"), Ok(MoveStyle::Run));
        assert!(MoveStyle::parse("CrouchWalk").is_err());
        // The walk and run are untouched.
        assert_eq!(l.resolved(MoveStyle::Walk), MoveStyle::Walk);
    }
}
