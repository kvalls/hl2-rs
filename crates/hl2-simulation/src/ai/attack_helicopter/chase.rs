//! How far ahead of its enemy the chopper flies, or behind him, and how far off its path
//! (CNPC_AttackHelicopter::UpdateEnemyLeading and UpdatePerpPathDistance).

use super::super::track_pather::View;
use super::{ramp, Around, Attack, Enemy, Helicopter};

/// MIN_ENEMY_SPEED: a vehicle slower than this is closed in on.
const SLOW: f32 = 300.;
/// ENEMY_CREEP_RATE, units a second.
const CREEP: f32 = 400.;
/// How fast it goes over to its enemy's side of the path, units a second.
const SHIFT: f32 = 1000.;

/// `from` at the start of a range of speeds and `to` at its end.
fn between(speed: f32, (low, high): (f32, f32), (from, to): (f32, f32)) -> f32 {
    from + (to - from) * ramp(speed, low, high)
}

impl Helicopter {
    /// UpdateEnemyLeading: it leads an enemy in a vehicle, and any while the map gave it an
    /// attack; else it takes the node that sees him best.
    pub(super) fn update_lead(&mut self, view: &View, around: &Around, since: f32) {
        let enemy = around.enemy.as_ref();
        let drives = enemy.is_some_and(|e| e.vehicle.is_some());
        let Some(enemy) = enemy.filter(|_| drives || self.attack != Attack::Default) else {
            self.pather.lead(false, view.paths);
            return;
        };
        self.pather.lead(true, view.paths);
        let speed = enemy.velocity.length();
        let along = self.pather.enemy_speeds(enemy.velocity).0;
        let closes_in = speed <= SLOW && drives;
        let creep = |range, far| self.creep(between(speed, range, far), since);
        self.pather.lead_distance = match self.attack {
            Attack::Bullrush => self.rush.lead(),
            Attack::AlwaysLead | Attack::Bomb if closes_in => creep((0., SLOW), (0., 1000.)),
            Attack::AlwaysLead if along <= 0. => between(along, (-600., -200.), (-2000., -1000.)),
            Attack::AlwaysLead | Attack::Bomb => between(along, (200., 600.), (1000., 2000.)),
            Attack::Default | Attack::Trail if closes_in => creep((150., SLOW), (500., -1000.)),
            Attack::Default | Attack::Trail => between(along, (-600., -200.), (-2500., -1000.)),
        };
    }

    /// CreepTowardEnemy.
    fn creep(&self, wanted: f32, since: f32) -> f32 {
        let now = self.pather.lead_distance;
        now + (wanted - now).clamp(-CREEP * since, CREEP * since)
    }

    /// UpdatePerpPathDistance: to its enemy's side of the path, swaying while it bombs him. The
    /// path's radius limits it, 0 for no limit.
    pub(super) fn path_offset(
        &mut self,
        view: &View,
        enemy: Option<&Enemy>,
        (bombs, limit): (bool, f32),
        since: f32,
    ) -> f32 {
        let beside = self.pather.beside.filter(|_| self.pather.is_leading());
        let (Some(enemy), Some(beside)) = (enemy, beside) else {
            self.path_off = 0.;
            return 0.;
        };
        let mut wanted = beside.off;
        if bombs {
            let (along, across) = self.pather.enemy_speeds(enemy.velocity);
            if along > 10. {
                let time = (self.pather.lead_distance / along).clamp(0., 2.);
                wanted += 0.25 * time * across;
            }
            let sway = between(along, (100., 500.), (0., 200.));
            wanted += sway * (std::f64::consts::TAU * view.now / 6.).sin() as f32;
        }
        if limit != 0. {
            wanted = wanted.min(limit);
        }
        self.path_off += (wanted - self.path_off).clamp(-SHIFT * since, SHIFT * since);
        self.path_off
    }
}
