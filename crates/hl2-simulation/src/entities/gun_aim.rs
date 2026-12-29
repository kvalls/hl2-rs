//! Gun aiming pose parameters of NPCs with bits_CAP_AIM_GUN (CAI_BaseNPC::AimGun, SetAim,
//! RelaxAim; Source SDK `game/server/ai_basenpc.cpp`).
//!
//! The server sets `aim_pitch`/`aim_yaw` once per think (PostMovement) and the client draws the
//! change over its interpolation window (`cl_interp`; Source SDK `game/client/c_baseanimating.cpp`
//! latches pose parameters for interpolation). HL2-RS has no snapshots: the drawn value moves
//! linearly from where it was drawn to the think's new value over the same window, so a think's
//! jump to a new enemy is seen as a quick swing instead of a one-tick snap.
use super::turning::{angle_diff, clamp_yaw};
use super::{Scene, World};
use crate::attention::Target;
use glam::{Vec2, Vec3};

/// The client interpolation window (`cl_interp` 0.1 s), also the NPC think interval.
pub const AIM_INTERP: f64 = 0.1;

/// UTIL_ApproachAngle: `value` toward `target` by at most `speed` degrees.
fn approach_angle(target: f32, value: f32, speed: f32) -> f32 {
    clamp_yaw(speed.abs(), value, target)
}
/// AngleNormalize: degrees in (-180, 180].
fn normalize(angle: f32) -> f32 {
    let a = angle.rem_euclid(360.);
    if a > 180. {
        a - 360.
    } else {
        a
    }
}

/// VectorAngles pitch and yaw (degrees; pitch positive downward) of a direction.
pub fn aim_angles(dir: Vec3) -> Vec2 {
    let yaw = dir.y.atan2(dir.x).to_degrees();
    let pitch = (-dir.z).atan2(dir.truncate().length()).to_degrees();
    Vec2::new(pitch, yaw)
}

/// CAI_BaseNPC::SetAim: the new (pitch, yaw) pose values from the current ones, the aim
/// direction's angles and the body's yaw. Fighting an enemy, the pitch closes 80% of a step of
/// at most 20 degrees and the yaw jumps to the target; otherwise 60% of each.
pub fn set_aim(current: Vec2, aim: Vec2, body_yaw: f32, enemy: bool) -> Vec2 {
    let share = if enemy { 0.8 } else { 0.6 };
    let pitch = current.x + share * angle_diff(approach_angle(aim.x, current.x, 20.), current.x);
    let relative = angle_diff(aim.y, body_yaw);
    let yaw_share = if enemy { 1. } else { 0.6 };
    let yaw = current.y + yaw_share * angle_diff(relative, current.y);
    Vec2::new(normalize(pitch), normalize(yaw))
}

/// CAI_BaseNPC::RelaxAim: back toward zero by 3 degrees of pitch and 2 of yaw.
pub fn relax_aim(current: Vec2) -> Vec2 {
    Vec2::new(
        normalize(approach_angle(0., current.x, 3.)),
        normalize(approach_angle(0., current.y, 2.)),
    )
}

/// One NPC's gun aim pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunAim {
    /// The server's (pitch, yaw) after the last think, clamped to the model's ranges.
    pub value: Vec2,
    /// The drawn value when the last think set `value`.
    from: Vec2,
    /// Scene time of the last think.
    since: f64,
    /// SetPoseParameter's clamp: (start, end) of aim_pitch and aim_yaw.
    ranges: [(f32, f32); 2],
}

impl GunAim {
    /// The value drawn at `time`: linear from `from` to `value` over [`AIM_INTERP`].
    pub fn drawn(&self, time: f64) -> Vec2 {
        let t = ((time - self.since) / AIM_INTERP).clamp(0., 1.) as f32;
        self.from.lerp(self.value, t)
    }
    /// Stores a think's new server value, clamped, starting its interpolation at `time`.
    fn set(&mut self, value: Vec2, time: f64) {
        let clamp = |v: f32, (a, b): (f32, f32)| v.clamp(a.min(b), a.max(b));
        self.from = self.drawn(time);
        self.value = Vec2::new(
            clamp(value.x, self.ranges[0]),
            clamp(value.y, self.ranges[1]),
        );
        self.since = time;
    }
}

impl Scene {
    /// Where a scene has the NPC point its gun, whether it holds one or not: from its eyes to its
    /// target's (SCENE_AI_AIM).
    pub(super) fn told_aim(&self, world: &World, id: usize) -> Option<Vec3> {
        let (at, target) = *self.scene_actors.aims.get(&id)?;
        // A running event says so in every tick.
        if self.time - at > 0.05 {
            return None;
        }
        let eyes = self.look_position(world, Target::Entity(id))?;
        let way = self.look_position(world, target)? - eyes;
        (way.length() > 1.).then_some(way)
    }

    /// CAI_BaseNPC::AimGun after one think of actor `id`: aim along `shot` (GetShootEnemyDir
    /// from Weapon_ShootPosition) while it has an enemy, otherwise relax. The relative yaw is
    /// taken against the body's yaw after this think's turn step, which HL2-RS spreads over the
    /// next ticks (`Scene::ai_turn`) where retail sets it at once. Models without both pose
    /// parameters keep nothing. A running AI_AIM event of a scene then has its say too
    /// (MaintainLookTargets, right after AimGun).
    pub fn aim_gun(&mut self, world: &World, id: usize, shot: Option<Vec3>) {
        let time = self.time;
        let told = self.told_aim(world, id);
        let Some(state) = self.states.get_mut(id) else {
            return;
        };
        if state.killed {
            state.gun_aim = None;
            return;
        }
        let Some(aim) = state.gun_aim.or_else(|| {
            shot.or(told)?;
            let ranges = aim_ranges(world, id)?;
            let zero = Vec2::ZERO;
            Some(GunAim {
                value: zero,
                from: zero,
                since: time,
                ranges,
            })
        }) else {
            return;
        };
        let forward = state.rotation * Vec3::X;
        let mut body = forward.y.atan2(forward.x).to_degrees();
        if let Some(turn) = state.ai_turn {
            body = clamp_yaw(turn.rate * AIM_INTERP as f32, body, turn.ideal);
        }
        let toward = |value, dir| set_aim(value, aim_angles(dir), body, shot.is_some());
        let own = shot.map_or_else(|| relax_aim(aim.value), |dir| toward(aim.value, dir));
        let value = told.map_or(own, |dir| toward(own, dir));
        let mut aim = aim;
        aim.set(value, time);
        let rest = aim.value == Vec2::ZERO && aim.from == Vec2::ZERO;
        state.gun_aim = (!rest).then_some(aim);
    }

    /// The drawn aim of actor `id` this tick, if it aims.
    pub fn gun_aim(&self, id: usize) -> Option<Vec2> {
        let aim = self.states.get(id)?.gun_aim?;
        Some(aim.drawn(self.time))
    }
}

/// The ranges of `aim_pitch` and `aim_yaw` on actor `id`'s model (PopulatePoseParameters).
fn aim_ranges(world: &World, id: usize) -> Option<[(f32, f32); 2]> {
    let instance = world
        .model_instances
        .iter()
        .find(|i| i.entity == Some(id))?;
    let rig = world.rigs.get(&instance.asset_key())?;
    let range = |name: &str| {
        let p = &rig.pose_parameters[rig.pose_parameter(name)?];
        Some((p.start, p.end))
    };
    Some([range("aim_pitch")?, range("aim_yaw")?])
}

#[cfg(test)]
mod tests;
