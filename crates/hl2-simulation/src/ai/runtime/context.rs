//! What an NPC's schedules, tasks and animation events may ask about: its enemy, its weapon, the
//! player.
use super::{
    class::AiClass, headcrab, senses, yaw_of, AiRuntime, Class, Context, PlayerState, Viewer,
    PLAYER,
};
use crate::entities::Scene;
use glam::Vec3;
use modkit_core::movement::{CROUCHED_VIEW, STANDING_VIEW};
use modkit_core::World;

impl PlayerState {
    pub(super) fn center(&self) -> Vec3 {
        self.feet + Vec3::Z * if self.crouched { 18. } else { 36. }
    }

    pub(super) fn eye(&self) -> Vec3 {
        self.feet
            + Vec3::Z
                * if self.crouched {
                    CROUCHED_VIEW
                } else {
                    STANDING_VIEW
                }
    }
}

impl AiRuntime {
    /// A busy animation can lean away from the standing position. Use the existing
    /// collider pose for the ray to the player, with no second skeleton evaluation.
    pub(super) fn player_sight_origin(
        &self,
        world: &World,
        physics: &crate::physics::Physics,
        id: usize,
        standing: Vec3,
    ) -> Vec3 {
        self.actors
            .get(&id)
            .and_then(|actor| actor.class.current_actbusy())
            .filter(|activity| activity.busy)
            .and_then(|_| physics.cached_studio_attachment(world, id, "eyes"))
            .unwrap_or(standing)
    }

    pub(super) fn context(
        &mut self,
        id: usize,
        world: &World,
        scene: &Scene,
        player: PlayerState,
        now: f64,
        _dt: f32,
    ) -> Context {
        let mut ctx = self.observer_context(id, world, scene, player, now);
        self.update_target(&mut ctx, id, world, scene, player);
        ctx
    }

    /// GatherConditions chooses an enemy after constructing the observer's context.
    pub(super) fn observer_context(
        &mut self,
        id: usize,
        world: &World,
        scene: &Scene,
        player: PlayerState,
        now: f64,
    ) -> Context {
        let random = self.roll_for(id);
        let actor = &self.actors[&id];
        let fire = actor
            .weapon
            .as_ref()
            .and_then(|w| self.weapon_def(&w.class))
            .and_then(|d| d.fire);
        let weapon_range = fire.map(|f| (f.min_range, f.max_range));
        let weapon_burst = fire.map(|f| (f.min_burst, f.max_burst, f.fire_rate));
        let target = actor.movement_target(scene, player);
        let airborne = !actor.on_ground();
        let innate_range = matches!(actor.class, AiClass::Headcrab(_))
            .then_some((headcrab::MIN_JUMP_DIST, headcrab::MAX_JUMP_DIST));
        let fly_hints = matches!(actor.class, AiClass::Bird(_)).then(|| self.bird_hints.clone());
        let dist_too_far = actor.class.dist_too_far();
        Context {
            now,
            origin: scene.states[id].origin,
            eye_height: Some(eye_z(world, id)),
            target,
            best_sound: None,
            player: (!player.noclip).then_some(player.feet),
            yaw: yaw_of(scene, id),
            random,
            weapon_range,
            weapon_burst,
            best_sound_volume: 0.,
            best_sound_alarms: false,
            dist_too_far,
            airborne,
            innate_range,
            fly_hints,
            ..Default::default()
        }
    }
    /// The player as NPCs sense it: ai_ignoreplayers hides it like noclip.
    pub(super) fn sensed(&self, player: PlayerState) -> PlayerState {
        PlayerState {
            noclip: player.noclip || self.ignore_player,
            ..player
        }
    }
    /// Read only the chosen enemy's field of view, after sensing and memory updates.
    pub(super) fn update_target(
        &self,
        ctx: &mut Context,
        id: usize,
        world: &World,
        scene: &Scene,
        player: PlayerState,
    ) {
        let npc = &self.actors[&id].npc;
        let target = npc.enemy.and_then(|entity| {
            let (feet, eye, facing, field_of_view, class) = if entity == PLAYER {
                (
                    player.feet,
                    player.eye(),
                    player.facing,
                    0.766,
                    Class::Player,
                )
            } else {
                let state = living(scene, entity)?;
                let eye = state.origin + Vec3::Z * eye_z(world, entity);
                (
                    state.origin,
                    eye,
                    state.rotation * Vec3::X,
                    self.actors
                        .get(&entity)
                        .map_or(0.5, |a| a.class.field_of_view()),
                    Class::None,
                )
            };
            let viewer = Viewer {
                entity,
                class,
                eye,
                facing,
                field_of_view,
                look_distance: f32::MAX,
            };
            // FInViewCone tests only the horizontal direction.
            Some((
                (entity, feet),
                eye,
                senses::in_view_cone(&viewer, ctx.origin),
            ))
        });
        ctx.enemy = target.map(|t| t.0);
        ctx.enemy_eye = target.map(|t| t.1);
        ctx.enemy_sees_me = target.map(|t| t.2);
        ctx.enemy_lkp = ctx
            .enemy
            .and_then(|(e, _)| npc.enemies.find(Some(e)))
            .map(|m| m.last_known);
    }
}

/// A corpse may stay visible while its death animation plays. An event can arrive
/// before the next sensing pass clears the old target from enemy memory.
pub(super) fn living(scene: &Scene, id: usize) -> Option<&crate::entities::State> {
    scene.states.get(id).filter(|s| !s.dead())
}

pub(super) fn enemy_center(
    enemy: Option<usize>,
    world: &World,
    scene: &Scene,
    player: PlayerState,
) -> Option<Vec3> {
    match enemy? {
        PLAYER => Some(player.center()),
        e => Some(living(scene, e)?.origin + Vec3::Z * center_z(world, e)),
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
