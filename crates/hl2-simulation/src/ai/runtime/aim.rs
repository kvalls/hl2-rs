//! CAI_BaseNPC::PostMovement after a think: AimGun for NPCs with bits_CAP_AIM_GUN (Source SDK
//! `game/server/ai_basenpc.cpp`), then the next decision time.
use super::super::host::GUN_HEIGHT;
use super::equipment::body_target_span;
use super::{AiRuntime, PlayerState, PLAYER};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::World;

impl AiRuntime {
    pub(super) fn post_movement(
        &mut self,
        id: usize,
        world: &World,
        scene: &mut Scene,
        player: PlayerState,
    ) {
        if self.actors[&id].aims_gun {
            let shot = self.shoot_enemy_dir(id, world, scene, player);
            scene.aim_gun(world, id, shot);
        }
        self.record_decision(id, scene, player);
    }

    /// GetShootEnemyDir(Weapon_ShootPosition, not noisy): from the gun (m_HackedGunPos, 55 above
    /// the feet) to the enemy's last known position plus its BodyTarget offset (the player's
    /// eyes; an NPC's span midpoint). None without an enemy.
    fn shoot_enemy_dir(
        &self,
        id: usize,
        world: &World,
        scene: &Scene,
        player: PlayerState,
    ) -> Option<Vec3> {
        let actor = &self.actors[&id];
        let enemy = actor.npc.enemy?;
        let lkp = actor.npc.enemies.find(Some(enemy)).map(|m| m.last_known);
        let target = if enemy == PLAYER {
            lkp.unwrap_or(player.feet) + (player.eye() - player.feet)
        } else {
            let origin = scene.states.get(enemy)?.origin;
            let (low, high) = body_target_span(world.entities.get(enemy)?.class());
            lkp.unwrap_or(origin) + Vec3::Z * (low + high) * 0.5
        };
        let shoot = scene.states.get(id)?.origin + Vec3::Z * GUN_HEIGHT;
        (target - shoot).try_normalize()
    }
}
