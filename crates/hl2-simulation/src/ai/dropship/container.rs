//! prop_dropship_container (Source SDK server/hl2/npc_combinedropship.cpp,
//! CCombineDropshipContainer): only blasts and the airboat's gun hurt it. Each quarter it loses
//! shows, and then it comes apart with everyone inside.

use crate::apc::Trails;
use crate::player_damage::{DMG_AIRBOAT, DMG_BLAST};
use glam::Vec3;
use serde::Serialize;

pub const CLASS: &str = "prop_dropship_container";
pub const MODEL: &str = "models/combine_dropship_container.mdl";
pub const NAME: &str = "dropship_container";
/// sk_dropship_container_health's own value: the installed skill.cfg does not name it.
pub const HEALTH: f32 = 750.;
/// So many blasts bring it down, however hard.
const QUARTERS: f32 = 4.;
/// Where its smoke comes from, one more with each quarter.
pub const SMOKES: [&str; 4] = ["damage0", "damage1", "damage2", "damage3"];

/// What a hit does to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// ThrowFlamingGib with a blast there, and another trail of smoke.
    Chunk(Vec3),
    /// Event_Killed.
    ComeApart,
}

/// Something that hit it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub amount: f32,
    /// DMG_* bits.
    pub kind: u32,
    pub at: Vec3,
}

#[derive(Clone, Debug, Serialize)]
pub struct Container {
    pub health: f32,
    max_health: f32,
    /// m_flLastBlastTime and where that blast was: it hurts once, however many parts it meets.
    last_blast: Option<(f64, Vec3)>,
    pub trails: Trails,
}

impl Container {
    pub fn new(health: f32) -> Self {
        Self {
            health,
            max_health: health,
            last_blast: None,
            trails: Trails::default(),
        }
    }

    /// OnTakeDamage.
    pub fn hurt(&mut self, hit: &Hit, now: f64) -> Option<Order> {
        if self.health <= 0. {
            return None;
        }
        let amount = if hit.kind & DMG_BLAST != 0 {
            if self.last_blast == Some((now, hit.at)) {
                return None;
            }
            self.last_blast = Some((now, hit.at));
            (self.max_health / QUARTERS).trunc() + 1.
        } else if hit.kind & DMG_AIRBOAT != 0 {
            hit.amount
        } else {
            return None;
        };
        let quarter = |health: f32| (health / self.max_health * QUARTERS) as i32;
        let before = quarter(self.health);
        self.health = (self.health - amount).trunc().max(0.);
        if self.health <= 0. {
            return Some(Order::ComeApart);
        }
        (quarter(self.health) != before).then(|| {
            self.trails.start(now);
            Order::Chunk(hit.at)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(kind: u32, amount: f32, x: f32) -> Hit {
        Hit {
            amount,
            kind,
            at: Vec3::X * x,
        }
    }

    #[test]
    fn four_blasts_bring_it_down_and_bullets_do_nothing() {
        let mut container = Container::new(HEALTH);
        assert_eq!(container.hurt(&hit(2, 500., 0.), 0.), None);
        assert_eq!(container.health, 750.);
        for blast in 0..3 {
            let at = hit(DMG_BLAST, 1000., blast as f32);
            let now = f64::from(blast);
            assert_eq!(container.hurt(&at, now), Some(Order::Chunk(at.at)));
            // The same blast on its next piece.
            assert_eq!(container.hurt(&at, now), None);
        }
        assert_eq!(container.health, 750. - 3. * 188.);
        let last = hit(DMG_BLAST, 1., 9.);
        assert_eq!(container.hurt(&last, 5.), Some(Order::ComeApart));
        assert_eq!(container.hurt(&last, 6.), None);
    }

    #[test]
    fn the_airboats_gun_wears_it_down() {
        let mut container = Container::new(HEALTH);
        let shots = (0..100).map(|i| container.hurt(&hit(DMG_AIRBOAT, 15., 0.), f64::from(i)));
        let orders: Vec<_> = shots.flatten().collect();
        let chunks = |o: &&Order| matches!(o, Order::Chunk(_));
        assert_eq!(orders.iter().filter(chunks).count(), 4, "{orders:?}");
        assert_eq!(orders.last(), Some(&Order::ComeApart));
    }
}
