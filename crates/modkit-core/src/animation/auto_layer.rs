//! Sequences that play over their parent.
use super::{autolayer_flags, simple_spline, PoseError};
use serde::{Deserialize, Serialize};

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
