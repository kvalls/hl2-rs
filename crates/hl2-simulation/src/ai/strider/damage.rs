//! What hurts a strider (CNPC_Strider::OnTakeDamage_Alive, TakeDamageFromCombineBall): blasts near
//! its body, by the hit rather than by their damage, and combine balls. Bullets and clubs do not.

use crate::player_damage::DMG_BLAST;
use glam::Vec3;

/// m_iMaxHealth; it spawns with sk_strider_health.
pub const MAX_HEALTH: f32 = 500.;
/// sk_strider_health's default.
pub const HEALTH: f32 = 350.;
/// sk_strider_num_missiles1 to 3: the rockets its full health lasts on easy, normal and hard.
const MISSILES: [(&str, f32); 3] = [
    ("sk_strider_num_missiles1", 5.),
    ("sk_strider_num_missiles2", 7.),
    ("sk_strider_num_missiles3", 7.),
];
/// A blast counts from more than this damage, within this distance of its body.
const LEAST_BLAST: f32 = 50.;
const REACH: f32 = 200.;
/// What an NPC's blast takes, and with SF_TAKE_MINIMAL_DAMAGE_FROM_NPCS.
const BY_NPC: f32 = 20.;
const BY_NPC_MINIMAL: f32 = 1.;
const MINIMAL_FROM_NPCS: u32 = 0x20000;
/// strider_ar2_altfire_dmg.
const PULSE_BALL: f32 = 25.;
/// How long a flinch keeps its minigun quiet.
pub const FLINCH: f64 = 1.1;

/// One hit on it.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub kind: u32,
    /// The blast's damage at its middle.
    pub damage: f32,
    pub at: Vec3,
    pub by_player: bool,
}

/// The health a blast takes: a share of its full health for the player's, a fixed amount for an
/// NPC's. `skill` is 1 to 3 and `value` reads skill.cfg; `body` is the middle of its body and
/// `half` its hull's half extents.
pub fn blast(
    hit: &Hit,
    (body, half): (Vec3, Vec3),
    spawnflags: u32,
    skill: usize,
    value: &dyn Fn(&str, f32) -> f32,
) -> f32 {
    let beyond = ((hit.at - body).abs() - half).max(Vec3::ZERO).length();
    if hit.kind & DMG_BLAST == 0 || hit.damage <= LEAST_BLAST || beyond >= REACH {
        return 0.;
    }
    if hit.by_player {
        let (name, default) = MISSILES[skill.clamp(1, 3) - 1];
        return (MAX_HEALTH / value(name, default).max(1.)).trunc();
    }
    if spawnflags & MINIMAL_FROM_NPCS != 0 {
        BY_NPC_MINIMAL
    } else {
        BY_NPC
    }
}

/// The health a combine ball takes: little from a pulse rifle's, a third of it all and one more
/// from any other. `scale` is the player's damage by skill, 1 for others.
pub fn ball(from_rifle: bool, scale: f32) -> f32 {
    let damage = if from_rifle {
        PULSE_BALL
    } else {
        (MAX_HEALTH / 3.).trunc() + 1.
    };
    (damage * scale).trunc()
}

/// Smoke starts at half its spawn health; any ball but a rifle's starts it at once.
pub fn smokes(health: f32, spawn_health: f32) -> bool {
    health <= (spawn_health / 2.).trunc()
}

/// OnHalfHealth goes out with every hit from here on down.
pub fn half_health(health: f32) -> bool {
    health <= MAX_HEALTH / 2.
}
