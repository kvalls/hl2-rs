//! The gun under a dropship's container (Source SDK server/hl2/npc_combinedropship.cpp,
//! UpdateContainerGunFacing and FireCannonRound): it turns after the enemy and fires one round a
//! think, in bursts.

use super::super::host::angle_diff;
use crate::apc::GunAim;
use crate::func_tank::scatter;
use crate::vehicles::approach;
use glam::{Mat4, Vec3};
use modkit_core::animation::Rig;
use serde::Serialize;

/// The container's attachments it turns and fires by.
pub const ATTACHMENTS: [&str; 3] = ["muzzle", "gun_base", "gun_ref"];
/// DROPSHIP_GUN_SPEED: degrees a think.
const TURNS: f32 = 10.;
/// How far weapon_pitch and weapon_yaw go.
const PITCH: (f32, f32) = (-90., 30.);
const YAW: (f32, f32) = (-60., 60.);
/// DOT_15DEGREE: no farther off its enemy does it fire.
const ON_TARGET: f32 = 0.9659258;
/// VECTOR_CONE_2DEGREES.
const CONE: f32 = 0.01745;
/// How far its rounds fly.
pub const REACH: f32 = 8192.;
/// m_iBurstRounds at first, and after each reload.
const FIRST_BURST: i32 = 15;
const BURST: (i32, i32) = (10, 20);

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Gun {
    pub pitch: f32,
    pub yaw: f32,
    rounds: i32,
    next: f64,
    /// Its sound runs.
    pub firing: bool,
}

impl Default for Gun {
    fn default() -> Self {
        Self {
            pitch: 0.,
            yaw: 0.,
            rounds: FIRST_BURST,
            next: 0.,
            firing: false,
        }
    }
}

/// What it aims by: `ATTACHMENTS`, the middle of its enemy, and how far it reaches.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub muzzle: Mat4,
    pub base: Mat4,
    pub reference: Mat4,
    pub target: Vec3,
    pub range: f32,
}

/// One round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub from: Vec3,
    pub direction: Vec3,
}

impl Gun {
    /// DoCombatStuff's gun, once a think. `roll` answers 0 to 1.
    pub fn think(
        &mut self,
        now: f64,
        sight: Option<&Sight>,
        roll: &mut dyn FnMut() -> f32,
    ) -> Option<Round> {
        let (keeps_firing, round) = match sight {
            Some(sight) => self.aim_and_fire(now, sight, roll),
            None => (false, None),
        };
        self.firing = self.firing && keeps_firing || round.is_some();
        round
    }

    /// FireCannonRound: whether its sound goes on, and the round.
    fn aim_and_fire(
        &mut self,
        now: f64,
        sight: &Sight,
        roll: &mut dyn FnMut() -> f32,
    ) -> (bool, Option<Round>) {
        self.turn(sight);
        let from = sight.muzzle.w_axis.truncate();
        let way = sight.target - from;
        if way.length() > sight.range {
            return (false, None);
        }
        let toward = way.normalize_or_zero();
        if toward.dot(sight.muzzle.x_axis.truncate()) < ON_TARGET {
            self.next = now + 0.1;
            return (false, None);
        }
        if self.rounds <= 0 {
            let more = (roll() * (BURST.1 - BURST.0 + 1) as f32) as i32;
            self.rounds = (BURST.0 + more).min(BURST.1);
            self.next = now + f64::from(self.rounds) * 0.1;
            return (false, None);
        }
        if self.next > now {
            return (true, None);
        }
        self.rounds -= 1;
        self.next = now + 0.05;
        let direction = scatter(toward, CONE, &mut || roll() * 2. - 1.);
        (true, Some(Round { from, direction }))
    }

    /// UpdateContainerGunFacing: ten degrees a think toward the angles that lay its barrel on the
    /// enemy, as far as it goes.
    fn turn(&mut self, sight: &Sight) {
        let muzzle = sight.reference.inverse();
        let muzzle = muzzle.transform_point3(sight.muzzle.w_axis.truncate());
        let Some(aim) = GunAim::at(sight.base, muzzle, sight.target) else {
            return;
        };
        let toward = |wanted: f32, now: f32, (low, high): (f32, f32)| {
            let way = angle_diff(wanted, now);
            approach(now + way, now, TURNS).clamp(low, high)
        };
        self.pitch = toward(-aim.pitch, self.pitch, PITCH);
        self.yaw = toward(aim.yaw, self.yaw, YAW);
    }

    /// Writes its angles over its container's normalized pose parameters.
    pub fn apply(&self, rig: &Rig, params: &mut [f32]) {
        rig.set_pose(params, "weapon_pitch", self.pitch);
        rig.set_pose(params, "weapon_yaw", self.yaw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sight(gun: &Gun, target: Vec3) -> Sight {
        let turned = crate::physics::angles(Vec3::new(-gun.pitch, gun.yaw, 0.));
        let muzzle = Mat4::from_rotation_translation(turned, turned * Vec3::X * 46.);
        Sight {
            muzzle,
            base: Mat4::IDENTITY,
            reference: Mat4::from_quat(turned),
            target,
            range: 1500.,
        }
    }

    /// The rounds of ten seconds of thinks, and how often its sound began.
    fn shoot(gun: &mut Gun, target: Vec3) -> (Vec<f64>, usize) {
        let (mut rounds, mut sounds) = (Vec::new(), 0);
        for think in 0..100 {
            let now = f64::from(think) * 0.1;
            let before = gun.firing;
            let sight = sight(gun, target);
            if gun.think(now, Some(&sight), &mut || 0.5).is_some() {
                rounds.push(now);
            }
            sounds += usize::from(gun.firing && !before);
        }
        (rounds, sounds)
    }

    #[test]
    fn it_turns_to_its_enemy_and_fires_in_bursts() {
        let mut gun = Gun::default();
        let (rounds, sounds) = shoot(&mut gun, Vec3::new(700., 700., -300.));
        assert!((gun.yaw - 45.).abs() < 1., "{gun:?}");
        assert!(gun.pitch < -10., "down is negative here: {gun:?}");
        // Three thinks of turning, fifteen rounds, a pause of as many tenths as the next burst.
        assert!(rounds[0] > 0.2 && rounds[0] < 0.6, "{rounds:?}");
        assert!((rounds[14] - rounds[0] - 1.4).abs() < 0.01, "{rounds:?}");
        assert!((rounds[15] - rounds[14] - 1.6).abs() < 0.11, "{rounds:?}");
        assert!(sounds >= 3);
    }

    #[test]
    fn it_does_not_fire_behind_itself_or_out_of_its_range() {
        let mut gun = Gun::default();
        assert!(shoot(&mut gun, Vec3::new(-700., 0., 0.)).0.is_empty());
        let mut gun = Gun::default();
        assert!(shoot(&mut gun, Vec3::new(1700., 0., 0.)).0.is_empty());
        assert_eq!(gun.think(10., None, &mut || 0.), None);
        assert!(!gun.firing);
    }
}
