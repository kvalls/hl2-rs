//! What hurts the chopper and what it shows (CNPC_AttackHelicopter's TraceAttack, OnTakeDamage
//! and OnTakeDamage_Alive): only the airboat's gun and missiles, a smoke trail after every fifth
//! of its health, a blast after every thirteenth, and OnHealthChanged at every tenth.

use super::{Attack, Command, Helicopter, BADLY_DAMAGED};
use crate::entities::NpcDamage;
use crate::player_damage::{DMG_AIRBOAT, DMG_BLAST};
use crate::projectiles::{Attacker, FROM_MISSILE};
use glam::Vec3;
use serde::Serialize;

/// MAX_SMOKE_TRAILS, on the attachments damage0 to damage4, and MAX_EXPLOSIONS.
pub const TRAILS: usize = 5;
const EXPLOSIONS: usize = 13;
/// A blast throws it this fast, and rolls it.
const BLAST_PUSH: f32 = 500.;

#[derive(Clone, Debug, Default, Serialize)]
pub struct Hurt {
    /// BecomeIndestructible: nothing takes the last of its health.
    pub indestructible: bool,
    /// Its health at the last look; None before the first.
    health: Option<f32>,
    pub trails: usize,
    /// m_flGoalRollDmg.
    pub(super) roll: f32,
}

/// Who deals a hit, its kind bits and how much it takes.
pub type Blow = (Attacker, u32, f32);

/// What a loss of health shows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shown {
    pub blast: bool,
    /// OnHealthChanged's value, percent.
    pub percent: Option<f32>,
}

/// ShouldTriggerDamageEffect: the health passed one of `parts` marks.
fn passed(before: f32, after: f32, parts: f32) -> bool {
    (before * parts) as i32 != (after * parts) as i32
}

impl Helicopter {
    /// OnTakeDamage: whether it takes nothing of a hit.
    pub fn refuses(&self, id: usize, (attacker, kind, amount): Blow) -> bool {
        // Its own bombs, and what is neither the airboat's gun nor a missile. Damage of no kind
        // from itself is the map's SetHealth or SelfDestruct.
        let own = attacker == Attacker::Entity(id);
        let told = own && kind == 0;
        let left = self.hurt.health.unwrap_or(f32::MAX);
        !told && (own || kind & (DMG_AIRBOAT | FROM_MISSILE) == 0)
            || self.hurt.indestructible && left < amount
    }

    /// OnTakeDamage_Alive's push: a blast throws it and rolls it off the level.
    pub fn struck(&mut self, report: &NpcDamage) {
        if report.kind & DMG_BLAST == 0 {
            return;
        }
        let along = report.force.normalize_or_zero();
        self.body.velocity += along * BLAST_PUSH;
        let right = self.body.axes().1;
        let roll = 10. + 20. * self.roll();
        self.hurt.roll = if along.dot(right) > 0. { roll } else { -roll };
    }

    /// PrescheduleThink: the roll eases off.
    pub(super) fn ease_roll(&mut self) -> f32 {
        let roll = self.hurt.roll;
        self.hurt.roll = roll.signum() * (roll.abs() - 2.).max(0.);
        roll
    }

    /// Looks at its health once a think and shows what it lost.
    pub fn show_damage(&mut self, (health, max): (f32, f32), out: &mut Vec<Command>) -> Shown {
        let mut shown = Shown::default();
        let Some(before) = self.hurt.health.replace(health) else {
            return shown;
        };
        if health >= before || max <= 0. {
            return shown;
        }
        let below = self.rush.mega_bomb_health(max);
        if self.attack == Attack::Bullrush && before > below && health <= below {
            out.push(Command::Sound(BADLY_DAMAGED));
        }
        let (before, after) = (before / max, health.max(0.) / max);
        if passed(before, after, TRAILS as f32) {
            self.hurt.trails = (self.hurt.trails + 1).min(TRAILS);
        }
        shown.blast = passed(before, after, EXPLOSIONS as f32);
        let tenth = |share: f32| ((share * 100.) as i32 + 9) / 10;
        shown.percent = (tenth(before) != tenth(after)).then_some((after * 100.).trunc());
        shown
    }

    /// A health the map set (SetHealthFraction) shows nothing.
    pub fn health_set(&mut self, health: f32) {
        self.hurt.health = Some(health);
    }

    /// Where a loose piece of a hit shows: somewhere in the middle of its body.
    pub fn hit_place(&mut self) -> Vec3 {
        let mut one = |reach: f32| (self.roll() * 2. - 1.) * reach;
        let (x, y, z) = (one(80.), one(40.), one(30.));
        self.body.origin + crate::physics::angles(self.body.angles) * Vec3::new(x, y, z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player_damage::{DMG_BULLET, DMG_CLUB};

    fn chopper() -> Helicopter {
        let entity = modkit_core::Entity {
            properties: vec![("classname".into(), "npc_helicopter".into())],
        };
        Helicopter::for_entity(3, &entity).unwrap()
    }

    #[test]
    fn only_the_airboats_gun_and_missiles_hurt_it() {
        let h = chopper();
        let player = Attacker::Player;
        for kind in [DMG_BULLET, DMG_CLUB, DMG_BLAST] {
            assert!(h.refuses(3, (player, kind, 10.)));
        }
        let missile = DMG_BLAST | FROM_MISSILE;
        assert!(!h.refuses(3, (player, DMG_AIRBOAT, 10.)));
        assert!(!h.refuses(3, (player, missile, 200.)));
        assert!(h.refuses(3, (Attacker::Entity(3), missile, 200.)));
        assert!(
            !h.refuses(3, (Attacker::Entity(3), 0, 1.)),
            "the map's order"
        );
        assert!(h.refuses(3, (Attacker::Entity(4), 0, 1.)), "a trigger");
    }

    #[test]
    fn an_indestructible_one_keeps_the_last_of_its_health() {
        let mut h = chopper();
        h.hurt.indestructible = true;
        h.health_set(150.);
        assert!(!h.refuses(3, (Attacker::Player, DMG_AIRBOAT, 100.)));
        assert!(h.refuses(3, (Attacker::Player, DMG_AIRBOAT, 200.)));
    }

    #[test]
    fn lost_health_smokes_blasts_and_tells_every_tenth() {
        let mut h = chopper();
        let mut out = Vec::new();
        let mut tell = |health: f32| h.show_damage((health, 1000.), &mut out);
        assert_eq!(tell(1000.), Shown::default());
        // 95%: still in the last tenth, and in the last fifth.
        assert_eq!(tell(950.).percent, None);
        assert_eq!(tell(890.).percent, Some(89.));
        assert!(tell(840.).blast, "eleven thirteenths");
        tell(790.);
        tell(390.);
        assert_eq!(h.hurt.trails, 3, "one a think, whatever the hit took");
    }

    #[test]
    fn a_blast_throws_it_and_rolls_it() {
        let mut h = chopper();
        h.struck(&NpcDamage::new(3, true, 100., Vec3::X * 10., DMG_AIRBOAT));
        assert_eq!(h.body.velocity, Vec3::ZERO);
        h.struck(&NpcDamage::new(3, true, 100., Vec3::NEG_Y * 10., DMG_BLAST));
        assert!((h.body.velocity.y + BLAST_PUSH).abs() < 1.);
        assert!((10. ..=30.).contains(&h.hurt.roll), "{}", h.hurt.roll);
    }
}
