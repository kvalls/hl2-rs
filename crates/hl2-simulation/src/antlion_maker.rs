//! Independent decisions for antlion template makers. Source SDK
//! game/server/hl2/antlion_maker.cpp and the installed server's static behavior.
//! The ordinary maker still owns template copies and child lifetimes.

use crate::ai::actbusy::HintCandidate;
use crate::entities::number;
use crate::npc_makers::flags;
use glam::Vec3;
use modkit_core::Entity;

const RANDOM_NODE: u32 = 1 << 10;
const NEAR_TARGET: u32 = 1 << 11;
const BURROW_POINT: i32 = 400;

/// What a successful custom spawn uses. The ordinary maker owns the total count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    Infinite,
    TotalCount,
    PoolCredit,
}

/// The regeneration timer is independent of the maker's spawn frequency.
#[derive(Clone, Debug)]
pub struct Pool {
    credits: i32,
    maximum: i32,
    pub regen_amount: i32,
    interval: f32,
    next: Option<f64>,
}

impl Pool {
    /// Activate on a fresh map. Restoring a saved maker needs the saved deadline.
    pub fn from_entity(e: &Entity, now: f64) -> Self {
        let mut pool = Self {
            credits: (number(e, "pool_start", 0.) as i32).max(0),
            maximum: (number(e, "pool_max", 0.) as i32).max(0),
            regen_amount: number(e, "pool_regen_amount", 0.) as i32,
            interval: number(e, "pool_regen_time", 0.),
            next: None,
        };
        if pool.active() && pool.interval == 0. {
            pool.interval = 0.1;
        }
        pool.set_enabled(number(e, "StartDisabled", 0.) == 0., now);
        pool
    }

    /// An active pool can recover from zero and prevents permanent depletion.
    pub fn active(&self) -> bool {
        self.maximum > 0
    }

    pub fn empty(&self) -> bool {
        self.active() && self.credits == 0
    }

    pub fn set_enabled(&mut self, enabled: bool, now: f64) {
        self.next = (enabled && self.active()).then_some(now + f64::from(self.interval));
    }

    pub fn set_maximum(&mut self, maximum: i32) {
        self.maximum = maximum.max(0);
        self.credits = self.credits.min(self.maximum);
        if !self.active() {
            self.next = None;
        }
    }

    /// SetPoolRegenTime replaces the pending deadline. Zero stops it.
    pub fn set_interval(&mut self, seconds: f32, now: f64) {
        self.interval = seconds;
        self.next = (seconds != 0.).then_some(now + f64::from(seconds));
    }

    pub fn add_to_pool(&mut self, amount: i32) {
        self.credits = self.credits.saturating_add(amount).clamp(0, self.maximum);
    }

    /// One regeneration per due think, scheduling the next from this simulation time.
    pub fn tick(&mut self, now: f64) {
        if self.next.is_some_and(|due| now >= due) {
            if self.credits < self.maximum {
                self.add_to_pool(self.regen_amount);
            }
            self.next = Some(now + f64::from(self.interval));
        }
    }

    /// Call after finding a valid custom spawn position. Include pending copies
    /// in the live count. A failed copy must refund the returned cost.
    pub fn reserve(&mut self, live: usize, limit: i32, infinite: bool) -> Option<Cost> {
        if limit == 0 || (limit > 0 && live >= limit as usize) || self.empty() {
            return None;
        }
        if infinite {
            return Some(Cost::Infinite);
        }
        if self.active() {
            self.credits -= 1;
            Some(Cost::PoolCredit)
        } else {
            Some(Cost::TotalCount)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Template,
    NearTarget,
    Burrow,
}

/// ChangeDestinationGroup and SetSpawnRadius can change these independently.
#[derive(Clone, Debug)]
pub struct Placement {
    pub group: String,
    pub radius: f32,
    flags: u32,
}

impl Placement {
    pub fn from_entity(e: &Entity) -> Self {
        Self {
            group: e.get("spawngroup").unwrap_or("").trim().to_owned(),
            radius: number(e, "spawnradius", 0.),
            flags: flags(e),
        }
    }

    pub fn mode(&self) -> Mode {
        if self.flags & NEAR_TARGET != 0 {
            Mode::NearTarget
        } else if self.group.is_empty() {
            Mode::Template
        } else {
            Mode::Burrow
        }
    }

    /// The caller supplies live, unlocked hints after visibility checks, and
    /// the maker's position or predicted target as the search center.
    pub fn choose_hint<'a>(
        &self,
        center: Vec3,
        available: impl Iterator<Item = &'a HintCandidate> + Clone,
        random_index: impl FnOnce(usize) -> usize,
    ) -> Option<&'a HintCandidate> {
        if self.mode() != Mode::Burrow {
            return None;
        }
        let distance = |h: &HintCandidate| h.origin.distance_squared(center);
        let mut candidates = available.filter(|h| {
            h.hint_type == BURROW_POINT
                && !h.disabled
                && h.group.eq_ignore_ascii_case(&self.group)
                && distance(h) < self.radius * self.radius
        });
        if self.flags & RANDOM_NODE == 0 {
            return candidates.min_by(|a, b| distance(a).total_cmp(&distance(b)));
        }
        let count = candidates.clone().count();
        if count == 0 {
            return None;
        }
        candidates.nth(random_index(count))
    }
}

/// Observations at a ground hit in near-target mode. The upward medium-hull
/// sweep supplies an endpoint only if the hull cleared the full sweep.
#[derive(Clone, Copy, Debug)]
pub struct GroundHit {
    pub water: bool,
    pub material: Option<char>,
    pub repelled: bool,
    pub clear_hull_end: Option<Vec3>,
}

impl GroundHit {
    pub fn spawn_origin(self) -> Option<Vec3> {
        if self.water || self.repelled || self.material.is_some_and(|m| m != 'N') {
            return None;
        }
        Some(self.clear_hull_end? + Vec3::Z * 5.)
    }
}

#[cfg(test)]
mod tests;
