//! What an NPC's weapon or a mounted gun fires.
use super::{apply_spread, vector_cone, FireSpec, Proficiency};
use glam::Vec3;
use serde::Serialize;

/// A FireBullets request from an NPC weapon, resolved by the host's bullet path.
#[derive(Clone, Debug, Serialize)]
pub struct NpcShot {
    pub attacker: usize,
    pub weapon: String,
    pub origin: Vec3,
    /// Pellet directions (spread already applied).
    pub directions: Vec<Vec3>,
    pub damage: f32,
    pub ammo_type: String,
    /// Tracer on this shot (every `tracer_freq` bullets).
    pub tracer: bool,
    /// An RPG launch (CMissile::Create along `directions[0]`) instead of bullets.
    pub missile: bool,
    /// A func_tank fired it; its attacker is who mans the gun, `usize::MAX` for the player.
    pub gun: Option<MountedGun>,
}

/// What a func_tank's bullets have of their own.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct MountedGun {
    pub tank: usize,
    /// What it hangs on, which its bullets pass.
    pub model: Option<usize>,
    /// What one takes of the player (`bullet_damage_vs_player`).
    pub player_damage: f32,
    /// Its tracers are the AR2's; its hits are not (CFuncTank has no DoImpactEffect).
    pub ar2_tracer: bool,
}

impl NpcShot {
    /// The entities its bullets pass: the shooter, and a mounted gun with its model.
    pub fn passes(&self) -> [usize; 3] {
        let gun = self.gun.map_or(self.attacker, |gun| gun.tank);
        let model = self.gun.and_then(|gun| gun.model).unwrap_or(gun);
        [self.attacker, gun, model]
    }

    /// GetTracerType: "AR2Tracer".
    pub fn ar2_tracer(&self) -> bool {
        self.weapon == "weapon_ar2" || self.gun.is_some_and(|gun| gun.ar2_tracer)
    }
}

/// GetActualShootTrajectory for a shot from `origin` at a target point (the enemy's
/// LKP plus its noisy BodyTarget offset): the proficiency spread with the focus-scaled
/// bias (GetSpreadBias: ai_spread_pattern_focus_time 0.8 s after the enemy became
/// valid), then, for weapons whose FireBullets spreads again, one direction per pellet.
pub fn shot_directions(
    spec: &FireSpec,
    proficiency: Proficiency,
    origin: Vec3,
    target: Vec3,
    since_valid_enemy: f32,
    uniform: &mut dyn FnMut() -> f32,
) -> Vec<Vec3> {
    let (scale, bias) = spec.proficiency[proficiency.index()];
    let focus = (since_valid_enemy.max(0.) / 0.8).min(1.);
    let aim = apply_spread(
        target - origin,
        vector_cone(spec.cone_degrees) * scale,
        bias * focus,
        uniform,
    );
    if spec.precalculated {
        return vec![aim];
    }
    (0..spec.pellets)
        .map(|_| apply_spread(aim, vector_cone(spec.cone_degrees), 1., uniform))
        .collect()
}
