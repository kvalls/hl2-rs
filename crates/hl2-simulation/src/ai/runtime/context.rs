//! What an NPC's schedules, tasks and animation events may ask about: its enemy, its weapon, the
//! player.
use super::{
    class::AiClass, enemy_sees_me, headcrab, humanoid, yaw_of, AiRuntime, Context, PlayerState,
    PLAYER,
};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::World;

impl AiRuntime {
    pub(super) fn context(
        &mut self,
        id: usize,
        _world: &World,
        scene: &Scene,
        player: PlayerState,
        now: f64,
        _dt: f32,
    ) -> Context {
        let actor = &self.actors[&id];
        let enemy = actor.npc.enemy.map(|e| {
            let position = if e == PLAYER {
                player.feet
            } else {
                scene.states[e].origin
            };
            (e, position)
        });
        let enemy_eye = actor.npc.enemy.map(|e| {
            if e == PLAYER {
                player.eye()
            } else {
                scene.states[e].origin + Vec3::Z * crate::ai::host::EYE_HEIGHT
            }
        });
        let enemy_lkp = actor
            .npc
            .enemy
            .and_then(|e| actor.npc.enemies.find(Some(e)))
            .map(|m| m.last_known);
        let fire = actor
            .weapon
            .as_ref()
            .and_then(|w| self.weapon_def(&w.class))
            .and_then(|d| d.fire);
        let weapon_range = fire.map(|f| (f.min_range, f.max_range));
        let weapon_burst = fire.map(|f| (f.min_burst, f.max_burst, f.fire_rate));
        let is_cop = actor.class.cop().is_some();
        let cop_target = actor.class.cop().and_then(|c| c.target_entity);
        let airborne = !actor.on_ground();
        let innate_range = matches!(actor.class, AiClass::Headcrab(_))
            .then_some((headcrab::MIN_JUMP_DIST, headcrab::MAX_JUMP_DIST));
        let fly_hints = matches!(actor.class, AiClass::Bird(_)).then(|| self.bird_hints.clone());
        let random = self.roll_for(id);
        Context {
            now,
            origin: scene.states[id].origin,
            enemy,
            // SetTarget(player): the cop's target is the player while precriminal; an
            // NPC enemy after SetTarget(GetEnemy()) in combat.
            target: match cop_target {
                Some(t) if t != PLAYER => scene.states.get(t).map(|s| s.origin),
                _ => (is_cop && !player.noclip).then_some(player.feet),
            },
            best_sound: None,
            player: (!player.noclip).then_some(player.feet),
            yaw: yaw_of(scene, id),
            random,
            enemy_eye,
            enemy_lkp,
            weapon_range,
            weapon_burst,
            best_sound_volume: 0.,
            best_sound_alarms: false,
            // m_flDistTooFar (SF_NPC_LONG_RANGE is not read yet).
            dist_too_far: actor.class.dist_too_far(),
            enemy_sees_me: self.enemy_sees(id, scene, player),
            airborne,
            innate_range,
            fly_hints,
        }
    }
    /// `enemy_sees_me` for the current enemy (see [`enemy_sees_me`]).
    fn enemy_sees(&self, id: usize, scene: &Scene, player: PlayerState) -> Option<bool> {
        let enemy = self.actors.get(&id)?.npc.enemy?;
        let fov = self.actors.get(&enemy).map(|a| a.class.field_of_view());
        enemy_sees_me(id, enemy, fov, scene, player)
    }
    /// The player as NPCs sense it: ai_ignoreplayers hides it like noclip.
    pub(super) fn sensed(&self, player: PlayerState) -> PlayerState {
        PlayerState {
            noclip: player.noclip || self.ignore_player,
            ..player
        }
    }
    /// Every NPC's field of view for a combine soldier's TASK_ANNOUNCE_ATTACK; none for others.
    pub(super) fn enemy_fovs(&self, id: usize) -> Vec<(usize, f32)> {
        if !matches!(&self.actors[&id].class, AiClass::Humanoid(h) if h.kind == humanoid::Kind::Combine)
        {
            return Vec::new();
        }
        self.actors
            .iter()
            .map(|(&e, a)| (e, a.class.field_of_view()))
            .collect()
    }
}

/// WorldSpaceCenter / EyePosition heights of an NPC by class (`ai_hull`).
pub(super) fn center_z(world: &World, id: usize) -> f32 {
    world
        .entities
        .get(id)
        .map_or(36., |e| crate::ai_hull::center_height(e.class()))
}
pub(super) fn eye_z(world: &World, id: usize) -> f32 {
    world
        .entities
        .get(id)
        .map_or(64., |e| crate::ai_hull::eye_height(e.class()))
}
