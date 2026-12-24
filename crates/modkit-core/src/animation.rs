//! Engine-neutral skeletons, sampled clips and linear-blend skinning.
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod mixing;
use mixing::{blend_bones, interpolate, slerp_bones_of, wanted};
pub use mixing::{
    quaternion_align, quaternion_ma, quaternion_mult, quaternion_scale, quaternion_sm,
    simple_spline, slerp_bones, Bones,
};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Weights {
    pub bones: [u8; 3],
    pub weights: [f32; 3],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub position: Vec3,
    pub rotation: Quat,
}
/// Studio attachment (mstudioattachment_t): a named bone-local frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub bone: usize,
    pub local: Mat4,
}
/// Studio hitbox (mstudiobbox_t of hitbox set 0): a bone-local box and its hitgroup.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hitbox {
    pub bone: usize,
    pub group: i32,
    pub mins: Vec3,
    pub maxs: Vec3,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub bind: Pose,
    pub inverse_bind: Mat4,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    #[serde(default)]
    pub events: Vec<ClipEvent>,
    pub fps: f32,
    pub looping: bool,
    /// Local poses as Source CalcPoseSingle returns them. Delta sequences keep raw
    /// offsets/rotations, not poses converted against the bind pose.
    pub frames: Vec<Vec<Pose>>,
    #[serde(default)]
    pub layer: ClipLayer,
}
/// Studio sequence flags used by pose composition (studio.h).
pub mod sequence_flags {
    pub const LOOPING: u32 = 0x0001;
    pub const DELTA: u32 = 0x0004;
    pub const AUTOPLAY: u32 = 0x0008;
    pub const POST: u32 = 0x0010;
    pub const ALLZEROS: u32 = 0x0020;
    pub const LOCAL: u32 = 0x0200;
    pub const WORLD: u32 = 0x4000;
}
/// Studio autolayer flags (studio.h STUDIO_AL_*).
pub mod autolayer_flags {
    pub const POST: u32 = 0x0010;
    pub const SPLINE: u32 = 0x0040;
    pub const XFADE: u32 = 0x0080;
    pub const NOBLEND: u32 = 0x0200;
    pub const LOCAL: u32 = 0x1000;
    pub const POSE: u32 = 0x4000;
}
/// Sequence-level composition data preserved from the MDL sequence descriptor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClipLayer {
    pub flags: u32,
    /// Per rig bone; empty means every bone has weight one. Unmapped bones are zero.
    pub bone_weights: Vec<f32>,
    pub autolayers: Vec<AutoLayer>,
    pub fade_in: f32,
    pub fade_out: f32,
    /// Sequence keyvalues `faceposer` block, used to retime scene gestures.
    #[serde(default)]
    pub faceposer: Option<Faceposer>,
    /// Pose-parameter blend grid; `Clip::frames` remains the central sample.
    #[serde(default)]
    pub blend: Option<BlendGrid>,
    /// The single sampled animation has no data (STUDIO_ALLZEROS animation).
    #[serde(default)]
    pub all_zeros: bool,
    /// Sequence root motion (`mstudiomovement_t`) of the central animation, when present.
    #[serde(default)]
    pub root_motion: Option<RootMotion>,
}
/// Model pose parameter (mstudioposeparamdesc_t); values are normalized 0..1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoseParameter {
    pub name: String,
    pub start: f32,
    pub end: f32,
    pub looping: f32,
}
impl PoseParameter {
    /// Normalized value for an authored setting (Studio_SetPoseParameter).
    pub fn normalize(&self, value: f32) -> f32 {
        if self.end == self.start {
            return 0.;
        }
        let mut value = value;
        if self.looping != 0. {
            let wrap = (self.start + self.end) / 2. + self.looping / 2.;
            let shift = self.looping - wrap;
            value -= self.looping * ((value + shift) / self.looping).floor();
        }
        ((value - self.start) / (self.end - self.start)).clamp(0., 1.)
    }
    pub fn value(&self, normalized: f32) -> f32 {
        normalized * (self.end - self.start) + self.start
    }
}
/// One sequence blend axis: rig pose parameter and the sequence's authored range.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlendAxis {
    pub parameter: usize,
    pub start: f32,
    pub end: f32,
}
impl BlendAxis {
    /// SDK Studio_LocalPoseParameter (posekeyindex == 0): local fraction and lower index.
    pub fn sample(&self, pose: &PoseParameter, mut value: f32, groups: usize) -> (f32, usize) {
        if pose.looping != 0. {
            let normalized_loop = pose.looping / (pose.end - pose.start);
            let wrap = 0.5 + normalized_loop / 2.;
            let shift = normalized_loop - wrap;
            value -= normalized_loop * ((value + shift) / normalized_loop).floor();
        }
        let local_start = (self.start - pose.start) / (pose.end - pose.start);
        let local_end = (self.end - pose.start) / (pose.end - pose.start);
        let mut setting = ((value - local_start) / (local_end - local_start)).clamp(0., 1.);
        if !setting.is_finite() {
            setting = 0.;
        }
        let mut index = 0;
        if groups > 2 {
            index = ((setting * (groups - 1) as f32) as usize).min(groups - 2);
            setting = setting * (groups - 1) as f32 - index as f32;
        }
        (setting, index)
    }
}
/// Every blend animation of a sequence: `anims[x + y * groups[0]]` as in seqdesc.anim(x, y).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BlendGrid {
    pub axes: [Option<BlendAxis>; 2],
    pub groups: [usize; 2],
    pub anims: Vec<Vec<Vec<Pose>>>,
    pub all_zeros: Vec<bool>,
}
impl BlendGrid {
    fn local(&self, axis: usize, params: &[f32], table: &[PoseParameter]) -> (f32, usize) {
        let Some(a) = &self.axes[axis] else {
            return (0., 0);
        };
        let Some(pose) = table.get(a.parameter) else {
            return (0., 0);
        };
        let value = params
            .get(a.parameter)
            .copied()
            .unwrap_or_else(|| pose.normalize(0.));
        a.sample(pose, value, self.groups[axis])
    }
    fn anim(&self, x: usize, y: usize) -> Option<usize> {
        let i = x + y * self.groups[0].max(1);
        (i < self.anims.len()).then_some(i)
    }
}
/// Faceposer metadata from MDL sequence keyvalues.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Faceposer {
    /// `type`: "gesture" or "posture"; postures fade while the actor moves.
    pub kind: String,
    /// Tag name and authored animation frame.
    pub tags: Vec<(String, i32)>,
    /// Tags made linear for retiming (`startloop`/`endloop`, default "loop"/"end").
    pub start_loop: String,
    pub end_loop: String,
}
impl Faceposer {
    pub fn is_gesture(&self) -> bool {
        self.kind.eq_ignore_ascii_case("gesture")
    }
}
/// Child sequence accumulated after its parent, ramped by the parent cycle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AutoLayer {
    pub sequence: String,
    pub pose: i16,
    pub flags: u32,
    pub start: f32,
    pub peak: f32,
    pub tail: f32,
    pub end: f32,
}
impl AutoLayer {
    /// SDK AddSequenceLayers child (cycle, weight) for a parent cycle; `None` skips it.
    pub fn sample(&self, cycle: f32, weight: f32) -> Result<Option<(f32, f32)>, PoseError> {
        if self.flags & autolayer_flags::POSE != 0 {
            return Err(PoseError::Unsupported("pose-parameter autolayer"));
        }
        if self.start == self.end {
            return Ok(Some((cycle, weight)));
        }
        if cycle < self.start || cycle >= self.end {
            return Ok(None);
        }
        let mut s = 1.;
        if cycle < self.peak && self.start != self.peak {
            s = (cycle - self.start) / (self.peak - self.start);
        } else if cycle > self.tail && self.end != self.tail {
            s = (self.end - cycle) / (self.end - self.tail);
        }
        if self.flags & autolayer_flags::SPLINE != 0 {
            s = simple_spline(s);
        }
        let weight = if self.flags & autolayer_flags::XFADE != 0 && cycle > self.tail {
            (s * weight) / (1. - weight + s * weight)
        } else if self.flags & autolayer_flags::NOBLEND != 0 {
            s
        } else {
            weight * s
        };
        // An all-NaN ramp (retail female_shared.mdl layer_walk_p_aiming) passes every
        // SDK comparison above at full weight, and the SDK hands the NaN child cycle to
        // AccumulatePose; what retail then does is not established, so the child is
        // skipped here (open question, STATUS).
        let child_cycle = (cycle - self.start) / (self.end - self.start);
        if !child_cycle.is_finite() || !weight.is_finite() {
            return Ok(None);
        }
        Ok(Some((child_cycle, weight)))
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum PoseError {
    MissingSequence(String),
    Depth,
    BoneCount,
    Unsupported(&'static str),
}
impl std::fmt::Display for PoseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingSequence(name) => write!(f, "pose layer sequence not loaded: {name}"),
            Self::Depth => f.write_str("pose layer recursion budget exceeded"),
            Self::BoneCount => f.write_str("pose layer bone count differs from rig"),
            Self::Unsupported(what) => write!(f, "unsupported pose composition: {what}"),
        }
    }
}
impl std::error::Error for PoseError {}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClipEvent {
    pub cycle: f32,
    pub id: i32,
    pub flags: u32,
    pub name: String,
    pub options: String,
}
/// Authored movement block. Speeds describe distance across the block's cycle fraction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MovementRecord {
    pub end_frame: i32,
    pub motion_flags: u32,
    pub v0: f32,
    pub v1: f32,
    pub end_yaw_degrees: f32,
    pub direction: Vec3,
    pub cumulative_position: Vec3,
}
/// Movement of one animation blend; independent of skeletal pose sampling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RootMotion {
    pub fps: f32,
    pub frame_count: u32,
    pub records: Vec<MovementRecord>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RootMotionSample {
    pub position: Vec3,
    pub yaw_degrees: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootMotionError {
    InvalidData(&'static str),
    NoMovement,
    InvalidCycle,
    UncoveredCycle,
    NonFiniteSample,
}
impl std::fmt::Display for RootMotionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidData(reason) => write!(f, "invalid root motion: {reason}"),
            Self::NoMovement => f.write_str("animation has no authored movement records"),
            Self::InvalidCycle => {
                f.write_str("root-motion cycle is nonfinite or outside loop range")
            }
            Self::UncoveredCycle => {
                f.write_str("root-motion records do not cover the sampled frame")
            }
            Self::NonFiniteSample => f.write_str("root-motion sample overflows finite coordinates"),
        }
    }
}
impl std::error::Error for RootMotionError {}
impl RootMotion {
    pub fn validate(&self) -> Result<(), RootMotionError> {
        if !self.fps.is_finite() || self.fps <= 0. {
            return Err(RootMotionError::InvalidData("frame rate"));
        }
        if self.frame_count == 0 || self.frame_count > 4096 || self.records.len() > 4096 {
            return Err(RootMotionError::InvalidData("frame/record budget"));
        }
        let mut previous = 0;
        for record in &self.records {
            if record.end_frame <= previous || record.end_frame >= self.frame_count as i32 {
                return Err(RootMotionError::InvalidData("movement frame interval"));
            }
            if !record.v0.is_finite()
                || !record.v1.is_finite()
                || !record.end_yaw_degrees.is_finite()
                || !record.direction.is_finite()
                || !record.cumulative_position.is_finite()
            {
                return Err(RootMotionError::InvalidData("nonfinite movement record"));
            }
            previous = record.end_frame;
        }
        Ok(())
    }
    pub fn duration(&self) -> Result<f32, RootMotionError> {
        self.validate()?;
        let duration = (self.frame_count - 1) as f32 / self.fps;
        if !duration.is_finite() {
            return Err(RootMotionError::NonFiniteSample);
        }
        Ok(duration)
    }
    /// Cumulative local position/yaw, including complete cycles in either direction.
    /// The caller applies sequence loop/clamping policy; this method samples animation cycles.
    pub fn position(&self, cycle: f32) -> Result<RootMotionSample, RootMotionError> {
        self.sample_position(cycle, false)
    }
    /// Cumulative local position/yaw, saturating past the final movement block like Studio_AnimPosition.
    pub fn position_clamped(&self, cycle: f32) -> Result<RootMotionSample, RootMotionError> {
        self.sample_position(cycle, true)
    }
    fn sample_position(
        &self,
        cycle: f32,
        clamp_tail: bool,
    ) -> Result<RootMotionSample, RootMotionError> {
        self.validate()?;
        let Some(last) = self.records.last() else {
            return Err(RootMotionError::NoMovement);
        };
        if !cycle.is_finite() || cycle as f64 <= i32::MIN as f64 || cycle as f64 >= i32::MAX as f64
        {
            return Err(RootMotionError::InvalidCycle);
        }
        // Keep the endpoint convention: cycle1 samples its final frame; negative exact
        // integers sample the prior loop's final frame, rather than changing block selection.
        let loops = if cycle > 1. {
            cycle as i32
        } else if cycle < 0. {
            cycle as i32 - 1
        } else {
            0
        };
        let frame = (cycle - loops as f32) * (self.frame_count - 1) as f32;
        let mut previous_frame = 0.;
        let mut previous_position = Vec3::ZERO;
        let mut previous_yaw = 0.;
        for record in &self.records {
            if frame <= record.end_frame as f32 {
                let fraction =
                    (frame - previous_frame) / (record.end_frame as f32 - previous_frame);
                let distance = (record.v0 + 0.5 * (record.v1 - record.v0) * fraction) * fraction;
                let sample = RootMotionSample {
                    position: previous_position
                        + distance * record.direction
                        + loops as f32 * last.cumulative_position,
                    yaw_degrees: previous_yaw * (1. - fraction)
                        + record.end_yaw_degrees * fraction
                        + loops as f32 * last.end_yaw_degrees,
                };
                return finite_motion(sample);
            }
            previous_frame = record.end_frame as f32;
            previous_position = record.cumulative_position;
            previous_yaw = record.end_yaw_degrees;
        }
        if clamp_tail {
            return finite_motion(RootMotionSample {
                position: previous_position + loops as f32 * last.cumulative_position,
                yaw_degrees: previous_yaw + loops as f32 * last.end_yaw_degrees,
            });
        }
        Err(RootMotionError::UncoveredCycle)
    }
    /// Interval displacement expressed relative to the starting heading, with unwrapped yaw.
    pub fn movement(&self, from: f32, to: f32) -> Result<RootMotionSample, RootMotionError> {
        self.sample_movement(from, to, false)
    }
    /// Interval displacement saturating past the final movement block like Studio_AnimMovement.
    pub fn movement_clamped(
        &self,
        from: f32,
        to: f32,
    ) -> Result<RootMotionSample, RootMotionError> {
        self.sample_movement(from, to, true)
    }
    fn sample_movement(
        &self,
        from: f32,
        to: f32,
        clamp_tail: bool,
    ) -> Result<RootMotionSample, RootMotionError> {
        let start = self.sample_position(from, clamp_tail)?;
        let end = self.sample_position(to, clamp_tail)?;
        let delta = end.position - start.position;
        let (sin, cos) = (-start.yaw_degrees).to_radians().sin_cos();
        finite_motion(RootMotionSample {
            position: Vec3::new(
                delta.x * cos - delta.y * sin,
                delta.x * sin + delta.y * cos,
                delta.z,
            ),
            yaw_degrees: end.yaw_degrees - start.yaw_degrees,
        })
    }
}
fn finite_motion(sample: RootMotionSample) -> Result<RootMotionSample, RootMotionError> {
    if sample.position.is_finite() && sample.yaw_degrees.is_finite() {
        Ok(sample)
    } else {
        Err(RootMotionError::NonFiniteSample)
    }
}
impl Clip {
    pub fn duration(&self) -> f32 {
        self.frames.len().saturating_sub(1) as f32 / self.fps.max(1.)
    }
    /// Interval root-motion displacement between normalized cycles, when authored.
    pub fn movement(&self, from: f32, to: f32) -> Option<RootMotionSample> {
        self.layer
            .root_motion
            .as_ref()?
            .movement_clamped(from, to)
            .ok()
    }
    /// CalcPoseSingle subset: blend-grid animations selected by pose parameters, each sampled
    /// at `cycle`. `None` when the selected animations have no data (PoseIsAllZeros).
    pub fn sample_posed(
        &self,
        cycle: f32,
        params: &[f32],
        table: &[PoseParameter],
    ) -> Option<Vec<Pose>> {
        self.sample_posed_of(cycle, params, table, None)
    }
    fn sample_posed_of(
        &self,
        cycle: f32,
        params: &[f32],
        table: &[PoseParameter],
        bones: Bones,
    ) -> Option<Vec<Pose>> {
        let Some(grid) = &self.layer.blend else {
            return if self.layer.all_zeros {
                None
            } else {
                self.sample_frames(&self.frames, cycle, bones)
            };
        };
        let (s0, i0) = grid.local(0, params, table);
        let (s1, i1) = grid.local(1, params, table);
        let pick = |s: f32, i: usize| {
            if s > 0.999 {
                (i + 1, None)
            } else if s < 0.001 {
                (i, None)
            } else {
                (i, Some(s))
            }
        };
        let (x, sx) = pick(s0, i0);
        let (y, sy) = pick(s1, i1);
        let row = |y: usize| -> Option<(Vec<Pose>, bool)> {
            let a = grid.anim(x, y)?;
            let mut pose = self.sample_frames(&grid.anims[a], cycle, bones)?;
            let mut zeros = grid.all_zeros.get(a).copied().unwrap_or(false);
            if let Some(s) = sx {
                let b = grid.anim(x + 1, y)?;
                blend_bones(
                    &mut pose,
                    &self.sample_frames(&grid.anims[b], cycle, bones)?,
                    &self.layer,
                    s,
                    bones,
                );
                zeros &= grid.all_zeros.get(b).copied().unwrap_or(false);
            }
            Some((pose, zeros))
        };
        let (mut pose, mut zeros) = row(y)?;
        if let Some(s) = sy {
            let (next, next_zeros) = row(y + 1)?;
            blend_bones(&mut pose, &next, &self.layer, s, bones);
            zeros &= next_zeros;
        }
        (!zeros).then_some(pose)
    }
    fn sample_frames(&self, frames: &[Vec<Pose>], cycle: f32, bones: Bones) -> Option<Vec<Pose>> {
        let last = frames.len().checked_sub(1)?;
        if !cycle.is_finite() {
            return None;
        }
        let cycle = if self.looping {
            cycle - cycle.floor()
        } else {
            cycle.clamp(0., 1.)
        };
        let frame = cycle * last as f32;
        let a = (frame.floor() as usize).min(last);
        let b = (a + 1).min(last);
        Some(interpolate(&frames[a], &frames[b], frame - a as f32, bones))
    }
    /// Interpolated local poses at a normalized cycle; looping clips wrap, others clamp.
    pub fn sample(&self, cycle: f32) -> Option<Vec<Pose>> {
        self.sample_frames(&self.frames, cycle, None)
    }
    /// Event intervals are open on the left, closed on the right, so frame updates never replay them.
    pub fn events_between(&self, previous: f32, current: f32) -> Vec<&ClipEvent> {
        if current < previous || !previous.is_finite() || !current.is_finite() {
            return Vec::new();
        }
        let duration = self.duration();
        let first = if self.looping && duration > 0. {
            (previous.max(0.) / duration).floor() as i32
        } else {
            0
        };
        let last = if self.looping && duration > 0. {
            (current.max(0.) / duration).floor() as i32
        } else {
            0
        };
        let mut result = Vec::new();
        for cycle in first..=last.min(first.saturating_add(64)) {
            for event in &self.events {
                let at = (cycle as f32 + event.cycle) * duration;
                if at > previous && at <= current {
                    result.push(event);
                }
            }
        }
        result
    }
}
/// Model-authored activity assignment. Ordering preserves the include traversal.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Sequence {
    pub name: String,
    pub activity: String,
    pub weight: i32,
    #[serde(default)]
    pub order: u32,
    /// The sequence's bounding box (`mstudioseqdesc_t` bbmin, bbmax), model space.
    #[serde(default)]
    pub bounds: (Vec3, Vec3),
}
impl Sequence {
    /// A sequence without bounds.
    pub fn new(name: &str, activity: &str, weight: i32, order: u32) -> Self {
        Self {
            name: name.into(),
            activity: activity.into(),
            weight,
            order,
            bounds: Default::default(),
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Rig {
    /// The model's view box (`view_bbmin`/`view_bbmax`), or its hull when that is empty: with
    /// the current sequence's box, `C_BaseAnimating::GetRenderBounds`.
    #[serde(default)]
    pub view_bounds: (Vec3, Vec3),
    pub bones: Vec<Bone>,
    pub clips: BTreeMap<String, Clip>,
    #[serde(default)]
    pub sequences: Vec<Sequence>,
    pub warnings: Vec<String>,
    /// Model pose parameters merged by name across included models.
    #[serde(default)]
    pub pose_parameters: Vec<PoseParameter>,
    /// STUDIO_AUTOPLAY sequences, accumulated after layers every frame.
    #[serde(default)]
    pub autoplay: Vec<String>,
    /// Attachments of the root model, in model order.
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// Every sequence activity of the model and its included models (upper case),
    /// loaded or not: SelectWeightedSequence availability (Weapon_CanUse).
    #[serde(default)]
    pub activities: std::collections::BTreeSet<String>,
    /// Hitbox set 0 of the root model (bullet traces and hitgroups).
    #[serde(default)]
    pub hitboxes: Vec<Hitbox>,
    /// Each bone's surfaceprop in bone order, as a trace against its hitbox reports it.
    #[serde(default)]
    pub bone_surfaces: Vec<String>,
}
/// Pick from model-authored activity weights without allocating a ticket table.
/// A zero-weight entry occupies a slot but does not extend the draw interval.
pub fn weighted_choice<T>(
    choices: impl Iterator<Item = T> + Clone,
    weight: impl Fn(&T) -> u32,
    draw: impl FnOnce(u32) -> u32,
) -> Option<T> {
    let total = choices
        .clone()
        .try_fold(0u32, |sum, c| sum.checked_add(weight(&c)))?;
    if total == 0 || total > i32::MAX as u32 {
        return None;
    }
    let mut ticket = draw(total);
    if ticket >= total {
        return None;
    }
    for choice in choices {
        let slots = weight(&choice).max(1);
        if ticket < slots {
            return Some(choice);
        }
        ticket -= slots;
    }
    None
}

impl Rig {
    pub fn attachment(&self, name: &str) -> Option<&Attachment> {
        self.attachments
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(name))
    }
    /// Model-space attachment frame from skinning matrices (bone pose * inverse bind).
    pub fn attachment_matrix(&self, matrices: &[Mat4], attachment: &Attachment) -> Option<Mat4> {
        let skin = matrices.get(attachment.bone)?;
        let bone = self.bones.get(attachment.bone)?;
        Some(*skin * bone.inverse_bind.inverse() * attachment.local)
    }
    /// Merge preloaded cohorts without changing model traversal order or label ownership.
    pub fn merge_sequence_metadata(&mut self, sequences: impl IntoIterator<Item = Sequence>) {
        for sequence in sequences {
            if let Some(existing) = self.sequences.iter_mut().find(|s| s.name == sequence.name) {
                if sequence.order < existing.order {
                    *existing = sequence;
                }
            } else {
                self.sequences.push(sequence);
            }
        }
        self.sequences.sort_by_key(|s| s.order);
    }
    fn clip(&self, name: &str) -> Option<(&String, &Clip)> {
        if let Some(entry) = self.clips.get_key_value(name) {
            return Some(entry);
        }
        if !name.chars().all(char::is_lowercase) {
            return self.clips.get_key_value(&name.to_lowercase());
        }
        None
    }

    /// Label first, then model-authored activity. The caller supplies a bounded
    /// integer in 0..total_weight; native RNG/prediction stream parity is separate.
    /// Pass no current sequence for native LookupSequence semantics; activity selection
    /// can retain an appropriate negative-weight current sequence without drawing RNG.
    pub fn lookup_sequence(
        &self,
        name: &str,
        current: Option<&str>,
        draw: impl FnMut(u32) -> u32,
    ) -> Option<&str> {
        // LookupSequence matches labels case-insensitively; clips are keyed in lowercase, so a
        // mixed-case label (LineIdle01) answers with its clip's key.
        if let Some(sequence) = self
            .sequences
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
        {
            let clip = self.clip(&sequence.name);
            return Some(clip.map_or(sequence.name.as_str(), |(key, _)| key.as_str()));
        }
        if let Some((label, _)) = self.clip(name) {
            return Some(label);
        }
        if let Some(sequence) = self.sequences.iter().find(|s| {
            s.weight < 0
                && s.activity.eq_ignore_ascii_case(name)
                && current.is_some_and(|c| c.eq_ignore_ascii_case(&s.name))
        }) {
            return Some(&sequence.name);
        }
        let choices = self
            .sequences
            .iter()
            .filter(|s| !s.activity.is_empty() && s.activity.eq_ignore_ascii_case(name));
        weighted_choice(choices, |s| s.weight.unsigned_abs(), draw).map(|s| s.name.as_str())
    }
    pub fn bind_pose(&self) -> Vec<Pose> {
        self.bones.iter().map(|b| b.bind.clone()).collect()
    }
    /// SDK AccumulatePose subset: sample the sequence, SlerpBones it onto `pose`, then
    /// add non-local autolayers. IK, local-context and world-space layers are not applied.
    pub fn accumulate_pose(
        &self,
        pose: &mut [Pose],
        sequence: &str,
        cycle: f32,
        weight: f32,
    ) -> Result<(), PoseError> {
        let params = self.default_pose_values();
        self.accumulate(
            pose,
            sequence,
            cycle,
            weight.clamp(0., 1.),
            &params,
            (0, None),
        )
    }
    /// AccumulatePose with explicit normalized pose-parameter values (rig order).
    pub fn accumulate_pose_with(
        &self,
        pose: &mut [Pose],
        sequence: &str,
        cycle: f32,
        weight: f32,
        params: &[f32],
    ) -> Result<(), PoseError> {
        self.accumulate_pose_of(pose, sequence, cycle, weight, params, None)
    }
    /// `accumulate_pose_with` on `bones` only.
    pub fn accumulate_pose_of(
        &self,
        pose: &mut [Pose],
        sequence: &str,
        cycle: f32,
        weight: f32,
        params: &[f32],
        bones: Bones,
    ) -> Result<(), PoseError> {
        self.accumulate(
            pose,
            sequence,
            cycle,
            weight.clamp(0., 1.),
            params,
            (0, bones),
        )
    }
    /// CBaseAnimating resets each pose parameter to the authored value 0.
    pub fn default_pose_values(&self) -> Vec<f32> {
        self.pose_parameters
            .iter()
            .map(|p| p.normalize(0.))
            .collect()
    }
    pub fn pose_parameter(&self, name: &str) -> Option<usize> {
        self.pose_parameters
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(name))
    }
    /// CalcAutoplaySequences: each autoplay sequence at real-time cycle, weight one.
    pub fn accumulate_autoplay(
        &self,
        pose: &mut [Pose],
        time: f32,
        params: &[f32],
    ) -> Result<(), PoseError> {
        self.accumulate_autoplay_of(pose, time, params, None)
    }
    /// `accumulate_autoplay` on `bones` only.
    pub fn accumulate_autoplay_of(
        &self,
        pose: &mut [Pose],
        time: f32,
        params: &[f32],
        bones: Bones,
    ) -> Result<(), PoseError> {
        for name in &self.autoplay {
            let Some(clip) = self.clips.get(name) else {
                continue;
            };
            let frames = clip.frames.len().saturating_sub(1);
            let cps = if frames > 0 {
                clip.fps / frames as f32
            } else {
                0.
            };
            let cycle = (time * cps).fract();
            self.accumulate(pose, name, cycle, 1., params, (0, bones))?;
        }
        Ok(())
    }
    fn accumulate(
        &self,
        pose: &mut [Pose],
        sequence: &str,
        cycle: f32,
        weight: f32,
        params: &[f32],
        (depth, bones): (usize, Bones),
    ) -> Result<(), PoseError> {
        if depth > 8 {
            return Err(PoseError::Depth);
        }
        let (_, clip) = self
            .clip(sequence)
            .ok_or_else(|| PoseError::MissingSequence(sequence.into()))?;
        if clip.layer.flags & sequence_flags::LOCAL != 0 {
            return Err(PoseError::Unsupported("local-context sequence"));
        }
        // CalcPoseSingle fails for all-zero animations; SlerpBones is then skipped.
        if let Some(layer) = clip.sample_posed_of(cycle, params, &self.pose_parameters, bones) {
            slerp_bones_of(pose, &layer, &clip.layer, weight, bones)?;
        }
        self.add_sequence_layers(pose, &clip.layer, cycle, weight, params, (depth, bones))
    }
    /// AddSequenceLayers of a sequence already sampled onto `pose` (a base clip from
    /// `local_pose_of`): its non-local autolayers at the parent's `cycle` and `weight`.
    pub fn accumulate_autolayers_of(
        &self,
        pose: &mut [Pose],
        sequence: &str,
        cycle: f32,
        params: &[f32],
        bones: Bones,
    ) -> Result<(), PoseError> {
        let Some((_, clip)) = self.clip(sequence) else {
            return Ok(());
        };
        self.add_sequence_layers(pose, &clip.layer, cycle, 1., params, (0, bones))
    }
    fn add_sequence_layers(
        &self,
        pose: &mut [Pose],
        layer: &ClipLayer,
        cycle: f32,
        weight: f32,
        params: &[f32],
        (depth, bones): (usize, Bones),
    ) -> Result<(), PoseError> {
        for auto in &layer.autolayers {
            // AddSequenceLayers skips local layers; those belong to AddLocalLayers.
            if auto.flags & autolayer_flags::LOCAL != 0 {
                continue;
            }
            if let Some((child_cycle, child_weight)) = auto.sample(cycle, weight)? {
                self.accumulate(
                    pose,
                    &auto.sequence,
                    child_cycle,
                    child_weight.clamp(0., 1.),
                    params,
                    (depth + 1, bones),
                )?;
            }
        }
        Ok(())
    }
    /// Base-clip local pose at seconds. Delta sequences are composed onto the bind pose.
    pub fn local_pose(&self, name: &str, time: f32) -> Vec<Pose> {
        self.local_pose_of(name, time, &[], None)
    }
    /// `local_pose` on `bones` only. With pose parameters a blend grid is sampled as
    /// CalcPoseSingle does (move_yaw picks the walk direction); without them, or when the
    /// selection is all zeros, the central blend plays.
    pub fn local_pose_of(&self, name: &str, time: f32, params: &[f32], bones: Bones) -> Vec<Pose> {
        let Some((_, clip)) = self.clip(name) else {
            return self.bind_pose();
        };
        let Some(last) = clip.frames.len().checked_sub(1) else {
            return self.bind_pose();
        };
        let frames = last.max(1) as f32;
        let posed = (clip.layer.blend.is_some() && !params.is_empty())
            .then(|| {
                let cycle = time.max(0.) * clip.fps / frames;
                clip.sample_posed_of(cycle, params, &self.pose_parameters, bones)
            })
            .flatten();
        let sampled = posed.unwrap_or_else(|| {
            let frame = if clip.looping {
                (time.max(0.) * clip.fps) % frames
            } else {
                (time.max(0.) * clip.fps).min(frames)
            };
            let a = (frame.floor() as usize).min(last);
            let b = (a + 1).min(last);
            interpolate(&clip.frames[a], &clip.frames[b], frame.fract(), bones)
        });
        if clip.layer.flags & sequence_flags::DELTA == 0 {
            return sampled;
        }
        let mut pose = self.bind_pose();
        if slerp_bones_of(&mut pose, &sampled, &clip.layer, 1., bones).is_err() {
            pose = self.bind_pose();
        }
        pose
    }
    /// Base-clip playback at seconds.
    pub fn matrices(&self, name: &str, time: f32) -> Vec<Mat4> {
        self.local_matrices(&self.local_pose(name, time))
    }
    /// Skinning matrices for already composed local poses; missing bones use bind.
    pub fn local_matrices(&self, poses: &[Pose]) -> Vec<Mat4> {
        self.local_matrices_of(poses, None)
    }
    /// `local_matrices` for `bones` only (identity for the others).
    pub fn local_matrices_of(&self, poses: &[Pose], bones: Bones) -> Vec<Mat4> {
        let mut world = Vec::<Mat4>::with_capacity(self.bones.len());
        for (id, bone) in self.bones.iter().enumerate() {
            if !wanted(bones, id) {
                world.push(Mat4::IDENTITY);
                continue;
            }
            let pose = poses.get(id).unwrap_or(&bone.bind);
            let local = Mat4::from_rotation_translation(pose.rotation, pose.position);
            world.push(
                bone.parent
                    .and_then(|p| world.get(p))
                    .map_or(local, |parent| *parent * local),
            );
        }
        world
            .iter()
            .zip(&self.bones)
            .enumerate()
            .map(|(id, (m, b))| {
                if wanted(bones, id) {
                    *m * b.inverse_bind
                } else {
                    *m
                }
            })
            .collect()
    }
    /// The hitbox bones (hitbox set 0) and their ancestors: what posing the hitboxes needs.
    pub fn hitbox_bones(&self) -> Vec<bool> {
        self.bone_chains(self.hitboxes.iter().map(|h| h.bone))
    }
    /// `bones` and their ancestors: what posing those bones needs (a `Bones` set).
    pub fn bone_chains(&self, chains: impl IntoIterator<Item = usize>) -> Vec<bool> {
        let mut bones = vec![false; self.bones.len()];
        for first in chains {
            let mut bone = Some(first);
            while let Some(b) = bone.filter(|&b| b < bones.len() && !bones[b]) {
                bones[b] = true;
                bone = self.bones[b].parent;
            }
        }
        bones
    }
}
pub fn skin(position: Vec3, weights: &Weights, matrices: &[Mat4]) -> Vec3 {
    let mut output = Vec3::ZERO;
    let mut total = 0.;
    for (&id, &weight) in weights.bones.iter().zip(&weights.weights) {
        if weight > 0. {
            if let Some(m) = matrices.get(id as usize) {
                output += m.transform_point3(position) * weight;
                total += weight;
            }
        }
    }
    if total > 0. {
        output / total
    } else {
        position
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_mixed_case_label_answers_with_its_clip_key() {
        let clip = Clip {
            events: Vec::new(),
            fps: 30.,
            looping: true,
            frames: vec![Vec::new()],
            layer: ClipLayer::default(),
        };
        let rig = Rig {
            sequences: vec![Sequence::new("LineIdle01", "", 1, 0)],
            clips: [("lineidle01".to_string(), clip)].into(),
            ..Default::default()
        };
        let label = rig.lookup_sequence("LineIdle01", None, |_| panic!());
        assert_eq!(label, Some("lineidle01"));
        assert!(rig.clips.contains_key(label.unwrap()));
    }
    #[test]
    fn sequence_lookup_preserves_labels_weight_intervals_and_negative_current() {
        let mut rig = Rig {
            sequences: vec![
                Sequence::new("idle_a", "ACT_IDLE", 2, 0),
                Sequence::new("idle_b", "ACT_IDLE", -1, 1),
                Sequence::new("act_idle", "ACT_OTHER", 1, 2),
            ],
            ..Default::default()
        };
        assert_eq!(
            rig.lookup_sequence("ACT_IDLE", None, |_| panic!("labels use no random draw")),
            Some("act_idle")
        );
        rig.sequences.pop();
        for (ticket, expected) in [(0, "idle_a"), (1, "idle_a"), (2, "idle_b")] {
            assert_eq!(
                rig.lookup_sequence("aCt_IdLe", None, |total| {
                    assert_eq!(total, 3);
                    ticket
                }),
                Some(expected)
            );
        }
        assert_eq!(
            rig.lookup_sequence("ACT_IDLE", Some("IDLE_B"), |_| panic!(
                "negative current is retained"
            )),
            Some("idle_b")
        );
        assert_eq!(
            rig.lookup_sequence("ACT_IDLE", Some("idle_a"), |_| 2),
            Some("idle_b")
        );
        assert!(rig
            .lookup_sequence("ACT_MISSING", None, |_| panic!())
            .is_none());
        assert!(rig.lookup_sequence("ACT_IDLE", None, |_| 3).is_none());
        rig.sequences[0].weight = 0;
        rig.sequences[1].weight = 0;
        assert!(rig
            .lookup_sequence("ACT_IDLE", None, |_| panic!("zero total is rejected"))
            .is_none());
        rig.sequences[1].weight = 2;
        assert_eq!(rig.lookup_sequence("ACT_IDLE", None, |_| 0), Some("idle_a"));
        assert_eq!(rig.lookup_sequence("ACT_IDLE", None, |_| 1), Some("idle_b"));
        rig.sequences[0].weight = i32::MIN;
        assert!(rig
            .lookup_sequence("ACT_IDLE", None, |_| panic!("overflow rejected"))
            .is_none());
        let first = Sequence::new("first", "ACT_NEW", 1, 3);
        let last = Sequence::new("last", "ACT_NEW", 1, 8);
        rig.merge_sequence_metadata([last.clone()]);
        rig.merge_sequence_metadata([last, first]);
        assert_eq!(
            rig.sequences
                .iter()
                .filter(|s| s.activity == "ACT_NEW")
                .count(),
            2
        );
        assert_eq!(rig.lookup_sequence("ACT_NEW", None, |_| 0), Some("first"));
        assert_eq!(rig.lookup_sequence("ACT_NEW", None, |_| 1), Some("last"));
    }
    fn turning_motion() -> RootMotion {
        RootMotion {
            fps: 20.,
            frame_count: 21,
            records: vec![
                MovementRecord {
                    end_frame: 10,
                    motion_flags: 0xc0,
                    v0: 4.,
                    v1: 8.,
                    end_yaw_degrees: 90.,
                    direction: Vec3::X,
                    cumulative_position: Vec3::X * 6.,
                },
                MovementRecord {
                    end_frame: 20,
                    motion_flags: 0xc0,
                    v0: 8.,
                    v1: 12.,
                    end_yaw_degrees: 180.,
                    direction: Vec3::Y,
                    cumulative_position: Vec3::new(6., 10., 0.),
                },
            ],
        }
    }
    #[test]
    fn root_motion_piecewise_acceleration_and_cumulative_blocks() {
        let motion = turning_motion();
        assert_eq!(motion.duration(), Ok(1.));
        assert_eq!(
            motion.position(0.25).unwrap(),
            RootMotionSample {
                position: Vec3::X * 2.5,
                yaw_degrees: 45.
            }
        );
        assert_eq!(
            motion.position(0.5).unwrap(),
            RootMotionSample {
                position: Vec3::X * 6.,
                yaw_degrees: 90.
            }
        );
        assert_eq!(
            motion.position(0.75).unwrap(),
            RootMotionSample {
                position: Vec3::new(6., 4.5, 0.),
                yaw_degrees: 135.
            }
        );
        assert_eq!(
            motion.position(1.).unwrap(),
            RootMotionSample {
                position: Vec3::new(6., 10., 0.),
                yaw_degrees: 180.
            }
        );
    }
    #[test]
    fn root_motion_turning_intervals_rotate_by_negative_initial_yaw() {
        let motion = turning_motion();
        let interval = motion.movement(0.5, 0.75).unwrap();
        assert!((interval.position - Vec3::X * 4.5).length() < 1e-5);
        assert_eq!(interval.yaw_degrees, 45.);
        let crossing = motion.movement(0.75, 1.25).unwrap();
        let expected = Vec3::new(3. / 2f32.sqrt(), -8. / 2f32.sqrt(), 0.);
        assert!((crossing.position - expected).length() < 1e-5);
        assert_eq!(crossing.yaw_degrees, 90.);
    }
    #[test]
    fn root_motion_accumulates_complete_positive_and_negative_loops() {
        let motion = turning_motion();
        assert_eq!(
            motion.position(2.).unwrap(),
            RootMotionSample {
                position: Vec3::new(12., 20., 0.),
                yaw_degrees: 360.
            }
        );
        assert_eq!(
            motion.position(-1.).unwrap(),
            RootMotionSample {
                position: Vec3::new(-6., -10., 0.),
                yaw_degrees: -180.
            }
        );
        assert_eq!(
            motion.position(-0.25).unwrap(),
            RootMotionSample {
                position: Vec3::new(0., -5.5, 0.),
                yaw_degrees: -45.
            }
        );
        assert_eq!(
            motion.position(1.25).unwrap(),
            RootMotionSample {
                position: Vec3::new(8.5, 10., 0.),
                yaw_degrees: 225.
            }
        );
    }
    #[test]
    fn root_motion_rejects_invalid_records_and_reports_missing_coverage() {
        let mut motion = turning_motion();
        for cycle in [f32::NAN, f32::INFINITY, i32::MAX as f32, i32::MIN as f32] {
            assert_eq!(motion.position(cycle), Err(RootMotionError::InvalidCycle));
        }
        assert_eq!(
            motion.movement(0., f32::NAN),
            Err(RootMotionError::InvalidCycle)
        );
        motion.records[1].end_frame = 10;
        assert!(motion.validate().is_err());
        motion.records[1].end_frame = 21;
        assert!(motion.validate().is_err());
        motion.records[1].end_frame = 20;
        motion.records[0].v0 = f32::NAN;
        assert!(motion.validate().is_err());
        motion.records[0].v0 = 4.;
        motion.records.truncate(1);
        assert_eq!(motion.position(0.75), Err(RootMotionError::UncoveredCycle));
        assert_eq!(
            motion.position_clamped(0.75).unwrap(),
            RootMotionSample {
                position: Vec3::X * 6.,
                yaw_degrees: 90.
            }
        );
        let clip = Clip {
            events: Vec::new(),
            fps: 20.,
            looping: false,
            frames: vec![Vec::new(); 21],
            layer: ClipLayer {
                root_motion: Some(motion.clone()),
                ..Default::default()
            },
        };
        let moved = clip.movement(0.25, 1.).unwrap();
        let expected = Vec3::new(3.5 / 2f32.sqrt(), -3.5 / 2f32.sqrt(), 0.);
        assert!((moved.position - expected).length() < 1e-5);
        assert!((moved.yaw_degrees - 45.).abs() < 1e-5);
        motion.records.clear();
        assert_eq!(motion.movement(0., 1.), Err(RootMotionError::NoMovement));
        motion.fps = 0.;
        assert!(motion.duration().is_err());
    }
    fn event_clip(looping: bool) -> Clip {
        Clip {
            layer: Default::default(),
            fps: 1.,
            looping,
            frames: vec![vec![], vec![]],
            events: vec![
                ClipEvent {
                    cycle: 0.,
                    id: 5004,
                    flags: 0,
                    name: String::new(),
                    options: "start".into(),
                },
                ClipEvent {
                    cycle: 0.5,
                    id: 5004,
                    flags: 0,
                    name: String::new(),
                    options: "middle".into(),
                },
            ],
        }
    }
    #[test]
    fn events_play_once_at_start_and_frame_boundaries() {
        let clip = event_clip(false);
        assert_eq!(clip.events_between(-f32::EPSILON, 0.)[0].options, "start");
        assert!(clip.events_between(0., 0.49).is_empty());
        assert_eq!(clip.events_between(0.49, 0.5)[0].options, "middle");
        assert!(clip.events_between(0.5, 2.).is_empty());
        assert!(clip.events_between(1., 0.5).is_empty());
        assert!(clip.events_between(0., f32::NAN).is_empty());
    }
    #[test]
    fn looping_events_cross_wrap_without_repeating_previous_boundary() {
        let clip = event_clip(true);
        let names = clip
            .events_between(0.75, 1.5)
            .into_iter()
            .map(|e| e.options.as_str())
            .collect::<Vec<_>>();
        assert_eq!(names, ["start", "middle"]);
        assert!(clip.events_between(1.5, 1.75).is_empty());
    }
    #[test]
    fn hierarchy_bind_and_interpolated_skin() {
        let bone = Bone {
            name: "root".into(),
            parent: None,
            bind: Pose {
                position: Vec3::X,
                rotation: Quat::IDENTITY,
            },
            inverse_bind: Mat4::from_translation(-Vec3::X),
        };
        let mut rig = Rig {
            bones: vec![bone],
            ..Default::default()
        };
        assert_eq!(rig.matrices("", 0.)[0], Mat4::IDENTITY);
        rig.clips.insert(
            "move".into(),
            Clip {
                layer: Default::default(),
                events: Vec::new(),
                fps: 1.,
                looping: false,
                frames: vec![
                    vec![Pose {
                        position: Vec3::X,
                        rotation: Quat::IDENTITY,
                    }],
                    vec![Pose {
                        position: Vec3::X * 3.,
                        rotation: Quat::IDENTITY,
                    }],
                ],
            },
        );
        let p = skin(
            Vec3::Y,
            &Weights {
                bones: [0; 3],
                weights: [1., 0., 0.],
            },
            &rig.matrices("move", 0.5),
        );
        assert!((p - Vec3::new(1., 1., 0.)).length() < 0.0001);
    }
    fn close(a: Quat, b: Quat) -> bool {
        a.dot(b).abs() > 0.99999
    }
    fn pose(position: Vec3, rotation: Quat) -> Pose {
        Pose { position, rotation }
    }
    #[test]
    fn quaternion_scale_follows_angle_and_keeps_w_sign() {
        let q = Quat::from_rotation_z(1.2);
        assert!(close(quaternion_scale(q, 1.), q));
        assert!(close(quaternion_scale(q, 0.), Quat::IDENTITY));
        assert!(close(quaternion_scale(q, 0.5), Quat::from_rotation_z(0.6)));
        assert!(quaternion_scale(-q, 0.5).w < 0.);
        // Alignment picks the nearer sign before the Hamilton product.
        let p = Quat::from_rotation_x(0.3);
        assert!(close(quaternion_mult(p, -q), p * q));
    }
    #[test]
    fn delta_layers_premultiply_and_post_layers_postmultiply() {
        let base = Quat::from_rotation_x(0.5);
        let delta = Quat::from_rotation_z(0.7);
        let mut info = ClipLayer {
            flags: sequence_flags::DELTA,
            ..Default::default()
        };
        let layer = [pose(Vec3::X * 2., delta)];
        let mut pre = [pose(Vec3::Y, base)];
        slerp_bones(&mut pre, &layer, &info, 1.).unwrap();
        assert!(close(pre[0].rotation, delta * base));
        assert_eq!(pre[0].position, Vec3::new(2., 1., 0.));
        info.flags |= sequence_flags::POST;
        let mut post = [pose(Vec3::Y, base)];
        slerp_bones(&mut post, &layer, &info, 0.5).unwrap();
        assert!(close(post[0].rotation, base * Quat::from_rotation_z(0.35)));
        assert_eq!(post[0].position, Vec3::new(1., 1., 0.));
        assert!(!close(pre[0].rotation, base * delta));
    }
    #[test]
    fn bone_weights_mask_and_scale_ordinary_blends() {
        let info = ClipLayer {
            bone_weights: vec![0., 0.5],
            ..Default::default()
        };
        let mut base = [
            pose(Vec3::ZERO, Quat::IDENTITY),
            pose(Vec3::ZERO, Quat::IDENTITY),
        ];
        let layer = [
            pose(Vec3::X * 4., Quat::from_rotation_y(1.)),
            pose(Vec3::X * 4., Quat::from_rotation_y(1.)),
        ];
        slerp_bones(&mut base, &layer, &info, 0.5).unwrap();
        assert_eq!(base[0].position, Vec3::ZERO);
        assert!(close(base[0].rotation, Quat::IDENTITY));
        assert!((base[1].position - Vec3::X).length() < 1e-6);
        assert!(close(base[1].rotation, Quat::from_rotation_y(0.25)));
        assert_eq!(
            slerp_bones(&mut base, &layer[..1], &info, 1.),
            Err(PoseError::BoneCount)
        );
        let world = ClipLayer {
            flags: sequence_flags::WORLD,
            ..Default::default()
        };
        assert!(slerp_bones(&mut base, &layer, &world, 1.).is_err());
    }
    fn ramp(flags: u32) -> AutoLayer {
        AutoLayer {
            sequence: "child".into(),
            pose: -1,
            flags,
            start: 0.2,
            peak: 0.4,
            tail: 0.6,
            end: 1.,
        }
    }
    #[test]
    fn autolayer_ramps_match_sdk_cases() {
        let linear = ramp(0);
        assert_eq!(linear.sample(0.1, 1.), Ok(None));
        assert_eq!(linear.sample(1., 1.), Ok(None));
        let (cycle, weight) = linear.sample(0.3, 0.8).unwrap().unwrap();
        assert!((cycle - 0.125).abs() < 1e-6 && (weight - 0.4).abs() < 1e-6);
        assert_eq!(linear.sample(0.5, 0.8).unwrap().unwrap().1, 0.8);
        let (_, tail) = linear.sample(0.8, 1.).unwrap().unwrap();
        assert!((tail - 0.5).abs() < 1e-6);
        let spline = ramp(autolayer_flags::SPLINE)
            .sample(0.25, 1.)
            .unwrap()
            .unwrap();
        assert!((spline.1 - simple_spline(0.25)).abs() < 1e-6);
        let noblend = ramp(autolayer_flags::NOBLEND)
            .sample(0.3, 0.2)
            .unwrap()
            .unwrap();
        assert!((noblend.1 - 0.5).abs() < 1e-6);
        let xfade = ramp(autolayer_flags::XFADE)
            .sample(0.8, 0.5)
            .unwrap()
            .unwrap();
        assert!((xfade.1 - 0.25 / 0.75).abs() < 1e-6);
        let mut constant = ramp(0);
        constant.end = constant.start;
        assert_eq!(constant.sample(0.9, 0.7), Ok(Some((0.9, 0.7))));
        assert!(ramp(autolayer_flags::POSE).sample(0.5, 1.).is_err());
        let nan = AutoLayer {
            start: f32::NAN,
            peak: f32::NAN,
            tail: f32::NAN,
            end: f32::NAN,
            ..ramp(0)
        };
        assert_eq!(nan.sample(0.5, 1.), Ok(None));
    }
    fn layered_rig() -> Rig {
        let bone = Bone {
            name: "root".into(),
            parent: None,
            bind: pose(Vec3::ZERO, Quat::from_rotation_x(0.2)),
            inverse_bind: Mat4::IDENTITY,
        };
        let parent = Clip {
            events: vec![],
            fps: 10.,
            looping: false,
            frames: vec![vec![pose(Vec3::ZERO, Quat::IDENTITY)]; 11],
            layer: ClipLayer {
                flags: sequence_flags::DELTA | sequence_flags::ALLZEROS,
                bone_weights: vec![0.],
                autolayers: vec![
                    ramp(0),
                    AutoLayer {
                        flags: autolayer_flags::LOCAL,
                        ..ramp(0)
                    },
                ],
                ..Default::default()
            },
        };
        let child = Clip {
            events: vec![],
            fps: 10.,
            looping: false,
            frames: vec![
                vec![pose(Vec3::ZERO, Quat::IDENTITY)],
                vec![pose(Vec3::Z * 8., Quat::from_rotation_z(0.8))],
            ],
            layer: ClipLayer {
                flags: sequence_flags::DELTA,
                ..Default::default()
            },
        };
        Rig {
            bones: vec![bone],
            clips: BTreeMap::from([("parent".into(), parent), ("child".into(), child)]),
            ..Default::default()
        }
    }
    #[test]
    fn accumulate_pose_adds_ramped_children_after_masked_parent() {
        let rig = layered_rig();
        let bind = rig.bind_pose();
        // Parent cycle 0.3: child weight 0.5, child cycle 0.125.
        let mut composed = rig.bind_pose();
        rig.accumulate_pose(&mut composed, "parent", 0.3, 1.)
            .unwrap();
        let child = rig.clips["child"].sample(0.125).unwrap();
        let mut expected = rig.bind_pose();
        slerp_bones(&mut expected, &child, &rig.clips["child"].layer, 0.5).unwrap();
        assert!(close(composed[0].rotation, expected[0].rotation));
        assert!((composed[0].position - Vec3::Z * 0.5).length() < 1e-5);
        assert!(!close(composed[0].rotation, bind[0].rotation));
        // Outside the ramp the zero-weight parent leaves the base unchanged.
        let mut outside = rig.bind_pose();
        rig.accumulate_pose(&mut outside, "parent", 0.1, 1.)
            .unwrap();
        assert!(close(outside[0].rotation, bind[0].rotation));
        assert_eq!(
            rig.accumulate_pose(&mut outside, "missing", 0.5, 1.),
            Err(PoseError::MissingSequence("missing".into()))
        );
    }
    #[test]
    fn accumulate_pose_rejects_cycles_local_context_and_missing_children() {
        let mut rig = layered_rig();
        let mut pose = rig.bind_pose();
        rig.clips.get_mut("child").unwrap().layer.autolayers = vec![AutoLayer {
            sequence: "child".into(),
            start: 0.,
            end: 0.,
            ..ramp(0)
        }];
        assert_eq!(
            rig.accumulate_pose(&mut pose, "child", 0.5, 1.),
            Err(PoseError::Depth)
        );
        rig.clips.get_mut("child").unwrap().layer.flags |= sequence_flags::LOCAL;
        assert!(matches!(
            rig.accumulate_pose(&mut pose, "child", 0.5, 1.),
            Err(PoseError::Unsupported(_))
        ));
        rig.clips.remove("child");
        assert_eq!(
            rig.accumulate_pose(&mut pose, "parent", 0.5, 1.),
            Err(PoseError::MissingSequence("child".into()))
        );
    }
    #[test]
    fn standalone_delta_playback_composes_onto_bind() {
        let rig = layered_rig();
        let bind = rig.bones[0].bind.rotation;
        let matrix = rig.matrices("child", 0.1);
        let (_, rotation, translation) = matrix[0].to_scale_rotation_translation();
        assert!(close(rotation, Quat::from_rotation_z(0.8) * bind));
        assert!((translation - Vec3::Z * 8.).length() < 1e-4);
        assert_eq!(
            rig.matrices("missing", 0.),
            rig.local_matrices(&rig.bind_pose())
        );
    }
}
#[cfg(test)]
mod blend_tests {
    use super::*;
    fn yaw_clip(all_zeros_middle: bool) -> (Clip, Vec<PoseParameter>) {
        let anim = |angle: f32| {
            vec![vec![Pose {
                position: Vec3::ZERO,
                rotation: Quat::from_rotation_z(angle),
            }]]
        };
        let clip = Clip {
            events: vec![],
            fps: 30.,
            looping: false,
            frames: anim(0.),
            layer: ClipLayer {
                flags: sequence_flags::DELTA | sequence_flags::POST,
                blend: Some(BlendGrid {
                    // Reversed authored range, like head_rot_z (66.7 .. -66.7).
                    axes: [
                        Some(BlendAxis {
                            parameter: 0,
                            start: 60.,
                            end: -60.,
                        }),
                        None,
                    ],
                    groups: [3, 1],
                    anims: vec![anim(1.), anim(0.), anim(-1.)],
                    all_zeros: vec![false, all_zeros_middle, false],
                }),
                ..Default::default()
            },
        };
        (
            clip,
            vec![PoseParameter {
                name: "head_yaw".into(),
                start: -60.,
                end: 60.,
                looping: 0.,
            }],
        )
    }
    fn angle(p: &[Pose]) -> f32 {
        let (axis, angle) = p[0].rotation.to_axis_angle();
        angle * axis.z.signum()
    }
    #[test]
    fn blend_grid_maps_reversed_ranges_and_interpolates() {
        let (clip, table) = yaw_clip(false);
        let at = |value: f32| {
            angle(
                &clip
                    .sample_posed(0., &[table[0].normalize(value)], &table)
                    .unwrap(),
            )
        };
        assert!(at(0.).abs() < 1e-5, "neutral uses the middle blend");
        // Blend 0 belongs to paramstart (+60), the last blend to paramend (-60).
        assert!((at(-60.) + 1.).abs() < 1e-4);
        assert!((at(60.) - 1.).abs() < 1e-4);
        assert!((at(-30.) + 0.5).abs() < 1e-3, "{}", at(-30.));
        assert_eq!(table[0].normalize(0.), 0.5);
    }
    #[test]
    fn a_base_clip_follows_its_blend_grid_with_pose_parameters() {
        let (mut clip, table) = yaw_clip(false);
        clip.layer.flags = 0;
        let rig = Rig {
            bones: vec![Bone {
                name: "root".into(),
                parent: None,
                bind: Pose {
                    position: Vec3::ZERO,
                    rotation: Quat::IDENTITY,
                },
                inverse_bind: Mat4::IDENTITY,
            }],
            clips: BTreeMap::from([("walk_all".into(), clip)]),
            pose_parameters: table.clone(),
            ..Default::default()
        };
        let at = |params: &[f32]| angle(&rig.local_pose_of("walk_all", 0., params, None));
        // Without pose parameters the central blend plays, as before.
        assert!(at(&[]).abs() < 1e-5);
        assert!(at(&[table[0].normalize(0.)]).abs() < 1e-5);
        assert!((at(&[table[0].normalize(-60.)]) + 1.).abs() < 1e-4);
        assert!((at(&[table[0].normalize(-30.)]) + 0.5).abs() < 1e-3);
    }
    #[test]
    fn all_zero_selection_skips_calc_pose_single() {
        let (clip, table) = yaw_clip(true);
        assert!(clip.sample_posed(0., &[0.5], &table).is_none());
        assert!(clip.sample_posed(0., &[0.25], &table).is_some());
        let single = Clip {
            layer: ClipLayer {
                all_zeros: true,
                ..Default::default()
            },
            ..yaw_clip(false).0
        };
        assert!(single.sample_posed(0., &[], &table).is_none());
    }
}
