//! The five loops of a dropship (Source SDK server/hl2/npc_combinedropship.cpp,
//! InitializeRotorSound, UpdateRotorWashVolume, SetLandingState, StartCannon and StopCannon).

use super::super::base_helicopter::{self, THINK};
use super::Dropship;
use crate::sounds::PatchOp;
use crate::vehicles::remap_clamped;
use glam::Vec3;
use serde::Serialize;

const ROTOR: usize = 0;
const NEAR: usize = 1;
const GROUND: usize = 2;
const WARNING: usize = 3;
const CANNON: usize = 4;
pub const NAMES: [&str; 5] = [
    "NPC_CombineDropship.RotorLoop",
    "NPC_CombineDropship.NearRotorLoop",
    "NPC_CombineDropship.OnGroundRotorLoop",
    "NPC_CombineDropship.DescendingWarningLoop",
    "NPC_CombineDropship.FireLoop",
];
/// DROPSHIP_NEAR_SOUND_MIN_DISTANCE and _MAX_DISTANCE.
const NEAR_REACH: (f32, f32) = (1000., 2500.);
/// DROPSHIP_GROUND_WASH_MIN_ALTITUDE and _MAX_ALTITUDE.
const GROUND_REACH: (f32, f32) = (100., 750.);

/// One loop: how loud it is and will be.
#[derive(Clone, Copy, Debug, Default, Serialize)]
struct Loop {
    level: f32,
    wanted: f32,
    /// From silent to full in this long.
    fade: f32,
}

impl Loop {
    /// One think later.
    fn step(&mut self) {
        let step = if self.fade > 0. {
            THINK as f32 / self.fade
        } else {
            1.
        };
        self.level = crate::vehicles::approach(self.wanted, self.level, step);
    }

    /// The volume it should have, with what to tell its sound when that is another than before.
    fn turn(&mut self, wanted: f32, fade: f32) -> Option<PatchOp> {
        if (wanted - self.wanted).abs() < 0.005 && (wanted == 0.) == (self.wanted == 0.) {
            return None;
        }
        (self.wanted, self.fade) = (wanted, fade);
        Some(PatchOp::Volume {
            volume: wanted,
            seconds: (wanted - self.level).abs() * fade,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Sounds {
    loops: [Loop; 5],
    playing: bool,
}

impl Sounds {
    /// StopLoopingSounds: whether they ran.
    pub fn stop(&mut self) -> bool {
        std::mem::take(self).playing
    }
}

impl Dropship {
    /// What its sounds are told after a think, for a player there who moves so.
    pub fn sound(
        &mut self,
        altitude: f32,
        (player, moves): (Vec3, Vec3),
    ) -> Vec<(&'static str, PatchOp)> {
        let mut out = Vec::new();
        if !std::mem::replace(&mut self.sounds.playing, true) {
            let (volume, pitch) = (0., 100.);
            out.extend(NAMES.map(|name| (name, PatchOp::Play { volume, pitch })));
        }
        let loud = if self.craft.silent { 0. } else { 1. };
        let engines = self.thrust * loud;
        let far = player.distance(self.body().origin);
        let near = remap_clamped(far, NEAR_REACH, (1., 0.));
        let warns = if self.landing.warns() { loud } else { 0. };
        let fires = if self.gun.firing { 1. } else { 0. };
        // How loud each should be, and how long from silent to full.
        let volumes = [
            (engines * (1. - near), 3.),
            (engines * near, 3.),
            (remap_clamped(altitude, GROUND_REACH, (1., 0.)) * loud, 0.5),
            (warns, if warns > 0. { 0.3 } else { 0. }),
            (fires, if fires > 0. { 0. } else { 0.1 }),
        ];
        let loops = self.sounds.loops.iter_mut().zip(volumes);
        for ((one, (volume, fade)), name) in loops.zip(NAMES) {
            one.step();
            out.extend(one.turn(volume, fade).map(|op| (name, op)));
        }
        let pitch = base_helicopter::doppler(self.body(), player, moves);
        let pitch = pitch + 0.2 + self.thrust * 0.8;
        let seconds = THINK as f32;
        let turned = [ROTOR, NEAR, GROUND].map(|i| (NAMES[i], PatchOp::Pitch { pitch, seconds }));
        out.extend(turned);
        out
    }

    /// Whether it sounds its warning, and its gun: what a test asks.
    pub fn sounding(&self) -> (bool, bool) {
        let loud = |i: usize| self.sounds.loops[i].wanted > 0.;
        (loud(WARNING), loud(CANNON))
    }
}
