//! Contact-based ladder movement for CONTENTS_LADDER brushes.
use super::{axis, hull, ladder_tick, CLIMB, MINS};
use glam::Vec3;
use modkit_core::{
    movement::{CollisionWorld, Input, Player, TICK},
    BrushSet, CONTENTS_LADDER,
};

#[derive(Clone, Debug, Default)]
pub(super) struct BrushLadders {
    pub(super) brushes: BrushSet,
    pub(super) normal: Option<Vec3>,
}

impl BrushLadders {
    pub(super) fn step(
        &mut self,
        player: &mut Player,
        world: &impl CollisionWorld,
        input: Input,
        pitch: f32,
    ) -> bool {
        if self.brushes.brushes().is_empty()
            || (self.normal.is_none() && (input.jump || (input.forward == 0. && input.side == 0.)))
        {
            return false;
        }
        let (sin, cos) = input.yaw.sin_cos();
        let forward = Vec3::new(cos * pitch.cos(), sin * pitch.cos(), pitch.sin());
        let right = Vec3::new(sin, -cos, 0.);
        let wish = forward * input.forward + right * input.side;
        let direction = self.normal.map_or_else(|| wish.normalize_or_zero(), |n| -n);
        let feet = player.feet;
        let end = feet + 2. * direction;
        let maxs = hull(player.crouched);
        let contact = self.brushes.trace(feet, end, MINS, maxs, CONTENTS_LADDER);
        if contact.fraction >= 1.
            || contact.normal == Vec3::ZERO
            || contact.normal.z.abs() >= 0.7
            || world.trace_hull(feet, end, MINS, maxs).fraction + 0.001 < contact.fraction
        {
            self.normal = None;
            return false;
        }
        let n = contact.normal;
        if input.jump {
            self.normal = None;
            player.velocity = n * 270.;
            return false;
        }
        self.normal = Some(n);
        let motion = (forward * axis(input.forward) + right * axis(input.side)) * CLIMB;
        let into = motion.dot(n);
        let up = n.cross(Vec3::Z.cross(n).normalize_or_zero());
        let mut velocity = motion - n * into - up * into;
        if player.grounded && into > 0. {
            velocity += n * CLIMB;
        }
        ladder_tick(player, velocity);
        if velocity != Vec3::ZERO {
            let target = feet + velocity * TICK;
            let hit = world.trace_hull(feet, target, MINS, maxs);
            player.feet = feet.lerp(target, hit.fraction);
            if hit.fraction < 1. {
                let blocked = player.velocity.dot(hit.normal).min(0.);
                player.velocity -= hit.normal * blocked;
            }
        }
        true
    }
}
