//! The func_breakable_surf touch stage: what touches cracked windows (SurfaceTouch).
use super::Gameplay;
use glam::Vec3;
use hl2_simulation::physics::Physics;
use modkit_core::movement::Player;

/// How far from a cracked window a physics body's origin may be for its box to be checked.
const PROP_REACH: f32 = 128.;

impl Gameplay {
    /// Once a window has cracked, the player and the physics props near it touch it. Prop
    /// velocities (only the shard force) are not passed.
    pub(super) fn touch_breakable_surfs(&mut self, physics: &Physics, player: &Player) {
        if self.scene.breakable_surfs.any_cracked() {
            if !player.dead {
                let height = if player.crouched { 36. } else { 72. };
                let min = player.feet - Vec3::new(16., 16., 0.);
                let max = player.feet + Vec3::new(16., 16., height);
                self.scene
                    .touch_breakable_surfs((min, max), player.velocity);
            }
            for &id in physics.dynamic.keys() {
                let near = physics.entity_pose(id).is_some_and(|(origin, _)| {
                    let windows = &self.scene.breakable_surfs;
                    windows.near_cracked(origin, PROP_REACH)
                });
                let solid = self.scene.states.get(id).is_some_and(|s| s.collides());
                if let Some(bounds) = (near && solid)
                    .then(|| physics.entity_world_bounds(id))
                    .flatten()
                {
                    self.scene.touch_breakable_surfs(bounds, Vec3::ZERO);
                }
            }
        }
        self.scene.breakable_surfs.expire_bursts(self.scene.time);
    }
}
