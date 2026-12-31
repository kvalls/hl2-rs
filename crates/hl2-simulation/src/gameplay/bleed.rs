//! CBaseEntity::TraceBleed (Source SDK game/shared/baseentity_shared.cpp): the blood a bullet or a
//! club throws on what stands behind the one it struck.
use super::BloodColor;
use crate::physics::{rays::is_brush, Physics, RayHit};
use glam::Vec3;
use modkit_core::World;

/// MASK_SOLID_BRUSHONLY without CONTENTS_GRATE: blood flies through fences.
const MASK: u32 = 0x4003;
const REACH: f32 = 172.;

/// Where blood landed and the way it flew, along which a prop's drawn mesh takes the mark.
#[derive(Clone, Copy, Debug)]
pub struct BloodMark {
    pub hit: RayHit,
    pub direction: Vec3,
    pub color: BloodColor,
}

/// A hit on someone who bleeds.
pub(super) struct Wound<'a> {
    /// The one struck, and whom else the blood flies through.
    pub ignore: &'a [usize],
    pub position: Vec3,
    /// The way the shot went.
    pub direction: Vec3,
    pub damage: f32,
    pub color: BloodColor,
}

/// What a shot along `direction` for `damage` that hit the NPC `id` throws behind it.
pub(super) fn npc_hit(
    (physics, world): (&Physics, &World),
    id: usize,
    hit: &RayHit,
    (direction, damage): (Vec3, f32),
    uniform: &mut dyn FnMut() -> f32,
    blood: &mut Vec<BloodMark>,
) {
    if let Some(wound) = Wound::of(&id, world, hit, (direction, damage)) {
        wound.bleed(physics, world, uniform, blood);
    }
}

impl<'a> Wound<'a> {
    /// The wound of an NPC (`id`) that a shot along `direction` hit; None for one that does not
    /// bleed.
    fn of(
        id: &'a usize,
        world: &World,
        hit: &RayHit,
        (direction, damage): (Vec3, f32),
    ) -> Option<Self> {
        let color = super::blood_color(world.entities.get(*id)?.class())?;
        Some(Self {
            ignore: std::slice::from_ref(id),
            position: hit.position,
            direction,
            damage,
            color,
        })
    }
    /// 1, 2 or 4 traces (damage below 10, below 25, more) that go on along the shot with 0.1, 0.2
    /// or 0.3 of noise per axis. The world, its static props and brush entities stop them; movable
    /// props, NPCs and bodies do not.
    pub fn bleed(
        &self,
        physics: &Physics,
        world: &World,
        uniform: &mut dyn FnMut() -> f32,
        blood: &mut Vec<BloodMark>,
    ) {
        if self.damage <= 0. {
            return;
        }
        let (noise, count) = match self.damage {
            d if d < 10. => (0.1, 1),
            d if d < 25. => (0.2, 2),
            _ => (0.3, 4),
        };
        let stops = |entity| is_brush(world, entity) && !self.ignore.contains(&entity);
        for _ in 0..count {
            let jitter = Vec3::new(uniform(), uniform(), uniform()) * noise;
            let direction = self.direction - jitter;
            let end = self.position + direction * REACH;
            let hit = physics.masked_ray(self.position, end, MASK, &stops);
            blood.extend(hit.map(|hit| BloodMark {
                hit,
                direction,
                color: self.color,
            }));
        }
    }
}
