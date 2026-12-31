//! Host adapters for the AI core: `Motor` over the npc.rs ground controller and the
//! scene's actor animation, and `SightWorld` over the Rapier world queries.
use super::line_of_fire::Spared;
use super::runtime::push::Spots;
use super::schedule::{Goal, Motor, MoveStatus};
use super::senses::SightWorld;
use super::standoff::{behind, Tactics};
use crate::{
    ai_hull::HullType,
    attention::Target,
    entities::Scene,
    npc::{ActorPose, Controller, GoalKey, GoalState, MoveRequest, MoveStyle, Tolerance, AI_SCENE},
    npc_probe::{
        ActorHull, Hull, HullTrace, NpcCollisionWorld, Query, CONTENTS_MONSTER, NPC_SOLID_MASK,
    },
    physics::Physics,
};
use glam::Vec3;
use modkit_core::World;

/// How far above its feet a route's first leg starts.
const FLIGHT_START_LIFT: f32 = 2.;

/// CAI_Motor over the shared controller for one NPC during one think.
pub struct SceneMotor<'a> {
    pub entity: usize,
    pub world: &'a World,
    pub scene: &'a mut Scene,
    pub controller: &'a mut Controller,
    pub physics: &'a Physics,
    pub transients: &'a [ActorHull],
    /// The NPC's current AI navigation goal.
    pub goal: &'a mut Option<GoalKey>,
    /// Goal serials (GoalKey::event) for AI_SCENE keys.
    pub serial: &'a mut usize,
    /// Seconds since the NPC's last think (UpdateYaw clamps it to 0.2).
    pub dt: f32,
    /// MaxYawSpeed for the current activity (the motor turns at 10x it per second).
    pub yaw_speed: f32,
    /// CNPC_MetroPolice::NPC_TranslateActivity: ACT_IDLE becomes ACT_IDLE_ANGRY while
    /// the weapon is drawn and the cop is in combat or has the baton on.
    pub idle_angry: bool,
    /// The active weapon's class (Weapon_TranslateActivity).
    pub weapon: Option<String>,
    /// What its class does to an activity (NPC_TranslateActivity).
    pub rules: ActivityRules,
    /// CNPC_BaseZombie::NPC_TranslateActivity while IsOnFire.
    pub on_fire: bool,
    /// Whom its shots must not hit, and its enemy.
    pub spared: &'a Spared,
    pub enemy: Option<usize>,
    /// Weapon_SetActivity requests of this think: (weapon activity, NPC sequence
    /// duration), applied by the runtime to the weapon's world model.
    pub weapon_activity: Option<(String, f32)>,
    /// The path tolerance of the running schedule.
    pub tolerance: Tolerance,
    /// The battle lines, low cover and posture of a standoff.
    pub tactics: Tactics,
    /// Where a companion steps out of the player's way.
    pub step_aside: &'a mut Spots,
    /// Diagnostics: refused move requests by reason.
    pub blocked_moves: &'a mut std::collections::BTreeMap<String, u32>,
}
pub fn yaw_of(scene: &Scene, entity: usize) -> f32 {
    let forward = scene.states[entity].rotation * Vec3::X;
    forward.y.atan2(forward.x).to_degrees()
}
pub fn angle_diff(a: f32, b: f32) -> f32 {
    (a - b + 180.).rem_euclid(360.) - 180.
}
/// AI_ClampYaw: move `current` toward `ideal` by at most `speed` x `dt` degrees.
pub fn clamp_yaw(speed: f32, current: f32, ideal: f32, dt: f32) -> f32 {
    let delta = angle_diff(ideal, current);
    let step = speed * dt;
    if delta.abs() <= step {
        ideal
    } else {
        current + step * delta.signum()
    }
}
/// NPC_TranslateActivity's class rules.
#[derive(Clone, Copy, Debug, Default)]
pub struct ActivityRules {
    /// CNPC_Combine: ACT_RANGE_ATTACK2 is the grenade throw (ACT_COMBINE_THROW_GRENADE;
    /// combine_soldier has no ACT_RANGE_ATTACK2 sequence).
    pub combine: bool,
    /// CZombie: ACT_RUN becomes ACT_WALK (routes walk).
    pub walk_only: bool,
    /// CNPC_Manhack with its blades active: idling, walking and running are all its flight.
    pub flies: bool,
    /// CAI_FuncTankBehavior at its gun: whatever he does, he holds it.
    pub mans_gun: bool,
}
/// CNPC_Manhack::IsFlyingActivity.
const FLYING: [&str; 4] = ["ACT_FLY", "ACT_IDLE", "ACT_RUN", "ACT_WALK"];
impl SceneMotor<'_> {
    fn release_goal(&mut self) {
        if let Some(key) = self.goal.take() {
            self.controller.cancel(key);
            self.controller.forget(key);
            self.scene.ai_forget_move(key);
        }
    }
}
impl SceneMotor<'_> {
    /// CAI_BaseNPC::NPC_TranslateActivity -> Weapon_TranslateActivity: the active
    /// weapon's acttable, kept only when the model has the result.
    fn translate_activity(&self, activity: &str) -> String {
        let weapon = self.weapon.as_deref().unwrap_or("");
        let activity = self.low_activity(weapon, activity).unwrap_or(activity);
        // CNPC_Combine::NPC_TranslateActivity: nothing changes the activity while it
        // burns (ACT_COMBINE_BUGBAIT).
        let activity = if self.rules.mans_gun {
            "ACT_IDLE_MANNEDGUN"
        } else if self.rules.combine && self.on_fire {
            "ACT_COMBINE_BUGBAIT"
        } else if self.rules.flies && FLYING.contains(&activity) {
            "ACT_FLY"
        } else if self.idle_angry && activity == "ACT_IDLE" {
            "ACT_IDLE_ANGRY"
        } else if self.rules.combine && activity == "ACT_RANGE_ATTACK2" {
            "ACT_COMBINE_THROW_GRENADE"
        } else if self.rules.walk_only && activity == "ACT_RUN" {
            "ACT_WALK"
        } else {
            activity
        };
        // CNPC_BaseZombie::NPC_TranslateActivity (zombies: walk-only) and
        // CNPC_MetroPolice's ACT_RUN -> ACT_RUN_ON_FIRE.
        let on_fire = match activity {
            "ACT_WALK" | "ACT_RUN_ON_FIRE" if self.on_fire && self.rules.walk_only => {
                Some("ACT_WALK_ON_FIRE")
            }
            "ACT_IDLE" if self.on_fire && self.rules.walk_only => Some("ACT_IDLE_ON_FIRE"),
            "ACT_RUN" if self.on_fire && !self.rules.walk_only && !self.rules.combine => {
                Some("ACT_RUN_ON_FIRE")
            }
            _ => None,
        };
        let activity = on_fire
            .filter(|a| self.scene.actor_has_activity(self.world, self.entity, a))
            .unwrap_or(activity);
        let translated = crate::npc_weapons::translate(weapon, activity)
            .filter(|t| self.scene.actor_has_activity(self.world, self.entity, t));
        self.walk_or_run(translated.unwrap_or(activity)).to_owned()
    }
    /// What a standoff's posture makes of `activity`, when the model has it with this weapon.
    fn low_activity(&self, weapon: &str, activity: &str) -> Option<&'static str> {
        let has = |name: &str| (self.scene).actor_has_activity(self.world, self.entity, name);
        let low = self.tactics.posture.translate(activity)?;
        let armed = crate::npc_weapons::translate(weapon, low);
        (has(low) || armed.is_some_and(has)).then_some(low)
    }
    /// TranslateActivity's last resort: a model with no walk runs, and one with no run walks. A
    /// scanner has only ACT_RUN, so its hover's ACT_WALK plays the inspect sequences.
    fn walk_or_run<'a>(&self, activity: &'a str) -> &'a str {
        let other = match activity {
            "ACT_WALK" => "ACT_RUN",
            "ACT_RUN" => "ACT_WALK",
            _ => return activity,
        };
        let has = |name| self.scene.actor_has_activity(self.world, self.entity, name);
        if !has(activity) && has(other) {
            other
        } else {
            activity
        }
    }
    /// MaintainActivity as the think begins: a transition that has played makes way for what it
    /// leads to; whoever has just caught fire goes on with his burning walk, run or idle.
    pub fn maintain_activity(&mut self, ignited: Option<&str>) {
        if let Some(activity) = self.scene.ai_maintain_activity(self.world, self.entity) {
            self.begins(activity);
        }
        if let Some(activity) = ignited.filter(|a| ["ACT_WALK", "ACT_RUN", "ACT_IDLE"].contains(a))
        {
            self.set_activity(activity);
        }
    }
    /// `activity` plays, or a transition to it does, in which the NPC does not move
    /// (CAI_Navigator::Move: ACT_TRANSITION has no speed).
    fn begins(&mut self, activity: String) {
        let left = self.scene.transition_left(self.entity);
        self.controller.hold(self.entity, left);
        if left.is_none() {
            self.weapon_follows(activity);
        }
    }
    /// Weapon_SetActivity(weapon activity, SequenceDuration) after a sequence change.
    fn weapon_follows(&mut self, activity: String) {
        if self.weapon.is_some() {
            let duration = self.scene.ai_sequence_duration(self.world, self.entity);
            self.weapon_activity = Some((activity, duration));
        }
    }
}
impl Motor for SceneMotor<'_> {
    fn set_activity(&mut self, activity: &str) {
        self.try_set_activity(activity);
    }
    fn try_set_activity(&mut self, activity: &str) -> bool {
        let activity = self.translate_activity(activity);
        let ok = (self.scene).ai_set_ideal_activity(self.world, self.entity, &activity);
        if ok {
            self.begins(activity);
        }
        ok
    }
    /// CAI_Navigator::MoveNormal's SetActivity(GetMovementActivity()): a walk needs no transition,
    /// waits for one that plays, and shows only where there is a way to go.
    fn set_movement_activity(&mut self, activity: &str) {
        if !matches!(self.movement(), MoveStatus::Moving) {
            return;
        }
        let activity = self.translate_activity(activity);
        if (self.scene).ai_set_movement_activity(self.world, self.entity, &activity) {
            self.weapon_follows(activity);
        }
    }
    fn auto_movement(&mut self, finish: bool) -> bool {
        self.scene.ai_auto_movement(self.world, self.entity, finish)
    }
    fn teleport(&mut self, origin: Vec3, yaw: f32) {
        self.release_goal();
        let state = &mut self.scene.states[self.entity];
        state.origin = origin;
        state.rotation = glam::Quat::from_rotation_z(yaw.to_radians());
    }
    fn reselect_activity(&mut self, activity: &str) {
        let activity = self.translate_activity(activity);
        if self
            .scene
            .ai_reselect_activity(self.world, self.entity, &activity)
        {
            self.begins(activity);
        }
    }
    fn activity_finished(&self) -> bool {
        self.scene.ai_activity_finished(self.entity)
    }
    fn stop_moving(&mut self) -> bool {
        self.release_goal();
        true
    }
    /// CAI_Motor::UpdateYaw toward the goal; FacingIdeal (within 0.006 degrees).
    fn face(&mut self, goal: Goal) -> bool {
        let state = &self.scene.states[self.entity];
        let ideal = match goal {
            Goal::Yaw(yaw) => yaw,
            Goal::Position(p) => {
                let d = p - state.origin;
                if d.truncate().length_squared() < 1e-6 {
                    return true;
                }
                d.y.atan2(d.x).to_degrees()
            }
        };
        let current = yaw_of(self.scene, self.entity);
        let rate = self.yaw_speed * 10.;
        // The think's step, as retail's server takes it, decides whether the NPC faces its ideal;
        // the body itself turns over the next ticks at the same rate (`Scene::ai_turn`).
        let next = clamp_yaw(rate, current, ideal, self.dt.min(0.2));
        if next != current {
            self.scene.ai_turn(self.entity, ideal, rate);
        }
        angle_diff(ideal, next).abs() <= 0.006
    }
    fn set_tolerance(&mut self, tolerance: Tolerance) {
        self.tolerance = tolerance;
    }
    fn path_to(&mut self, goal: Vec3, run: bool) -> bool {
        self.path_with(goal, if run { MoveStyle::Run } else { MoveStyle::Walk })
    }
    fn arrive_facing(&mut self, yaw: f32) {
        if let Some(key) = *self.goal {
            self.controller.arrive_facing(key, yaw);
        }
    }
    fn path_with(&mut self, goal: Vec3, style: MoveStyle) -> bool {
        let style = match style {
            MoveStyle::Run if self.rules.walk_only => MoveStyle::Walk,
            style => style,
        };
        // Goal entities often float above the floor (the d1_canals_01 rally point is 32
        // units up); ground routes end on the floor below (CAI_MoveProbe::FloorPoint over
        // the step height and a little more), else at the goal as given.
        let hull = crate::npc_probe::Hull {
            mins: HUMAN_MINS,
            maxs: HUMAN_MAXS,
        };
        let goal = crate::npc_makers::floor_point(self.physics, goal, hull, self.entity, 0., -72.)
            .unwrap_or(goal);
        self.release_goal();
        *self.serial += 1;
        let key = GoalKey {
            scene: AI_SCENE,
            event: *self.serial,
            actor: self.entity,
        };
        let state = &self.scene.states[self.entity];
        let pose = ActorPose {
            entity: self.entity,
            feet: state.origin,
            yaw_degrees: yaw_of(self.scene, self.entity),
            scripted_by: None,
        };
        self.scene.ai_register_move(key);
        // GOALTYPE_ENEMY: the enemy is no obstacle on the way to it.
        let enemy = matches!(self.tolerance, Tolerance::Enemy(_)).then_some(self.enemy);
        let status = self.controller.request(
            key,
            MoveRequest {
                target_entity: enemy.flatten().unwrap_or(self.entity),
                target_feet: goal,
                style,
                event_distance: 0.,
                tolerance: self.tolerance,
                arrival_yaw: None,
            },
            pose,
            self.physics,
            self.transients,
        );
        *self.goal = Some(key);
        if let GoalState::Blocked(reason) = &status {
            let reason = format!("{reason:?}");
            let reason: String = reason.chars().take(160).collect();
            *self.blocked_moves.entry(reason).or_default() += 1;
        }
        !matches!(status, GoalState::Blocked(_) | GoalState::Canceled)
    }
    /// FindCoverNode with CAI_BaseNPC::IsCoverPosition (the threat's eye cannot see the
    /// node's eye point: feet + the standing eye offset, MASK_BLOCKLOS ignoring this NPC).
    fn find_cover(&mut self, threat: Vec3, threat_eye: Vec3, min: f32, max: f32) -> Option<Vec3> {
        let origin = self.scene.states[self.entity].origin;
        self.find_cover_near(origin, (threat, threat_eye), min, max)
    }
    /// A low cover hint has to hide only a crouched NPC's eyes; IsValidCover keeps an NPC to its
    /// hint group, and behind its battle lines.
    fn find_cover_near(
        &mut self,
        near: Vec3,
        (threat, threat_eye): (Vec3, Vec3),
        min: f32,
        max: f32,
    ) -> Option<Vec3> {
        let sight = PhysicsSight {
            physics: self.physics,
            world: self.world,
        };
        let (me, tactics) = (self.entity, &self.tactics);
        let standing = crate::ai_hull::eye_height(self.world.entities[me].class());
        self.controller
            .find_cover_node((me, near), threat, min, max, |feet| {
                let eye = if tactics.covers_low(feet) {
                    CROUCHED_EYE_HEIGHT
                } else {
                    standing
                };
                behind(&tactics.fronts, feet)
                    && !sight.visible(threat_eye, feet + Vec3::Z * eye, &[me])
            })
    }
    fn set_tactics(&mut self, tactics: &Tactics) {
        self.tactics = tactics.clone();
    }
    /// FindLateralLos, else FindLosNode, with TestShootPosition (WeaponLOSCondition from
    /// there to the threat's eye).
    fn find_los(
        &mut self,
        (threat, threat_eye): (Vec3, Vec3),
        (min, max): (f32, f32),
        here: bool,
    ) -> Option<Vec3> {
        let sight = PhysicsSight {
            physics: self.physics,
            world: self.world,
        };
        let me = self.entity;
        let enemy = self.enemy.unwrap_or(me);
        let state = &self.scene.states[me];
        let (origin, forward) = (state.origin, state.rotation * Vec3::X);
        // IsValidShootPosition: behind the battle lines too.
        let fronts = &self.tactics.fronts;
        let shoots = |feet: Vec3| {
            let shot = (self.spared).in_the_way(&sight, (me, feet), (enemy, threat_eye));
            shot.is_none() && behind(fronts, feet)
        };
        let eyes = crate::ai_hull::eye_height(self.world.entities[me].class());
        let sees = |feet| sight.visible(threat_eye, feet + Vec3::Z * eyes, &[me, enemy]);
        let query = Query {
            transients: self.transients,
            ..Default::default()
        };
        let fits = |feet: Vec3| sees(feet) && shoots(feet);
        let place = (origin, forward);
        let beside = (self.controller).find_lateral_los(self.physics, me, place, here, query, fits);

        let in_range = |place: &Vec3| (min..max).contains(&place.distance(threat_eye));
        beside
            .filter(in_range)
            .or_else(|| (self.controller).find_los_node((me, origin), threat, min, max, shoots))
    }
    /// FindBackAwayPos from the NPC's feet.
    fn find_backaway(&mut self, threat: Vec3) -> Option<Vec3> {
        let me = self.entity;
        let feet = self.scene.states[me].origin;
        (self.controller).find_backaway(self.physics, me, feet, threat, Query::default())
    }
    fn step_aside(&mut self, player: Vec3) -> Option<Vec3> {
        let feet = self.scene.states[self.entity].origin;
        self.step_aside.take(feet, player, self.scene.time)
    }
    /// AddFacingTarget(EyePosition + BodyDirection2D * 240, 1, 2).
    fn hold_facing(&mut self) {
        let state = &mut self.scene.states[self.entity];
        let ahead = state.origin + state.rotation * Vec3::X * 240.;
        let until = (self.scene.time, 2.);
        state.facing.add(until, Target::Position(ahead), ahead, 1.);
    }
    /// The first way open in the order of `Controller::find_move_away`.
    fn find_move_away(&mut self, distance: f32) -> Option<Vec3> {
        let me = self.entity;
        let state = &self.scene.states[me];
        let (feet, forward) = (state.origin, state.rotation * Vec3::X);
        let query = Query {
            transients: self.transients,
            ..Default::default()
        };
        self.controller
            .find_move_away(self.physics, me, (feet, forward, distance), query)
    }
    /// From just off the ground, so that a bird standing on it can leave.
    fn fly_route(&mut self, goal: Vec3, tolerance: f32) -> Option<Vec<Vec3>> {
        let from = self.scene.states[self.entity].origin + Vec3::Z * FLIGHT_START_LIFT;
        let ground = (self.world, self.physics);
        air_route(
            ground,
            self.controller,
            self.entity,
            (from, goal, tolerance),
        )
    }
    fn fly_patrol(&mut self, length: f32, onward: bool, seed: &mut u64) -> Option<Vec<Vec3>> {
        let (world, physics, me) = (self.world, self.physics, self.entity);
        let hull = flight_hull(world, me);
        let from = self.scene.states[me].origin;
        let clear = |a, b| clear_flight(physics, (a, b), hull, me);
        let roll = || super::roll(seed);
        self.controller
            .fly_patrol(hull, from, (length, onward), clear, roll)
    }
    fn movement(&self) -> MoveStatus {
        let Some(key) = *self.goal else {
            return MoveStatus::Idle;
        };
        match self.controller.status(key) {
            Some(GoalState::Arrived) => MoveStatus::Arrived,
            Some(GoalState::Moving) => MoveStatus::Moving,
            Some(_) => MoveStatus::Failed,
            None => MoveStatus::Idle,
        }
    }
}

/// The hull an NPC flies with.
fn flight_hull(world: &World, id: usize) -> HullType {
    let class = world.entities.get(id).map(|e| e.class());
    class
        .and_then(crate::ai_hull::class_hull)
        .unwrap_or(HullType::Tiny)
}

/// The way through the air for `me`.
pub(super) fn air_route(
    (world, physics): (&World, &Physics),
    controller: &mut Controller,
    me: usize,
    leg: (Vec3, Vec3, f32),
) -> Option<Vec<Vec3>> {
    let hull = flight_hull(world, me);
    let eyes = crate::ai_hull::eye_height(world.entities[me].class());
    let reach = |a, b| flight_reach(physics, (a, b), hull, me);
    // NearestNodeToPoint looks from a unit above the point to where the eyes would be at the node.
    let in_line = |point: Vec3, node: Vec3| {
        let (from, to) = (point + Vec3::Z, node + Vec3::Z * eyes);
        let others = |id: usize| id != me;
        physics.masked_ray(from, to, FLIGHT_MASK, &others).is_none()
    };
    controller.fly_route(hull, leg, reach, in_line)
}

/// Whether a body can fly a straight leg.
fn clear_flight(physics: &Physics, leg: (Vec3, Vec3), hull: HullType, id: usize) -> bool {
    flight_reach(physics, leg, hull, id) >= 1.
}

/// The share of a straight leg a body can fly (none when it starts in something solid).
fn flight_reach(physics: &Physics, leg: (Vec3, Vec3), hull: HullType, id: usize) -> f32 {
    let hit = flight_trace(physics, leg, hull.bounds(), id);
    if hit.trace.start_solid {
        0.
    } else {
        hit.trace.fraction
    }
}

/// What stops a flight.
pub const FLIGHT_MASK: u32 = NPC_SOLID_MASK & !CONTENTS_MONSTER;

/// A hull trace that only the world and props stop: birds pass through NPCs, each other and the
/// player (HL2COLLISION_GROUP_CROW). NPC colliders are CONTENTS_MONSTER, so the mask leaves them
/// out in one trace (tracing again past each NPC met cost up to nine sweeps in a swarm).
pub fn flight_trace(
    physics: &Physics,
    (from, to): (Vec3, Vec3),
    hull: Hull,
    id: usize,
) -> HullTrace {
    flight_trace_past(physics, (from, to), hull, &[id])
}

/// The same past several entities.
pub fn flight_trace_past(
    physics: &Physics,
    (from, to): (Vec3, Vec3),
    hull: Hull,
    past: &[usize],
) -> HullTrace {
    physics.npc_trace_hull(
        from,
        to,
        hull,
        Query {
            contents_mask: FLIGHT_MASK,
            excluded_entities: past,
            ..Default::default()
        },
    )
}

/// FVisible: the world, brush entities and large props stop looks (`Physics::sight_ray`).
pub struct PhysicsSight<'a> {
    pub physics: &'a Physics,
    pub world: &'a World,
}
impl PhysicsSight<'_> {
    /// Where a line first meets something that stops sight. NPCs do not; their colliders are left
    /// out of the one ray: casting again past each NPC met cost up to nine rays a look in a crowd.
    pub fn first_solid(&self, from: Vec3, to: Vec3, ignore: &[usize]) -> Option<Vec3> {
        self.physics.sight_ray(from, to, ignore)
    }
}
impl SightWorld for PhysicsSight<'_> {
    fn visible(&self, from: Vec3, to: Vec3, ignore: &[usize]) -> bool {
        !self.physics.sight_blocked(from, to, ignore)
    }
}

/// CC_NPC_Create placement over the physics world (HULL_HUMAN for every class: the
/// per-class hulls are not modeled; UTIL_DropToFloor traces 256 units down).
pub struct PhysicsPlacement<'a> {
    pub physics: &'a Physics,
}
/// GetCrouchEyeOffset.
const CROUCHED_EYE_HEIGHT: f32 = 40.;
/// m_HackedGunPos height above the feet, independent of the model's eyes.
pub const GUN_HEIGHT: f32 = 55.;
const HUMAN_MINS: Vec3 = Vec3::new(-13., -13., 0.);
const HUMAN_MAXS: Vec3 = Vec3::new(13., 13., 72.);
impl super::spawn::PlacementWorld for PhysicsPlacement<'_> {
    fn trace_line(&self, start: Vec3, end: Vec3) -> Option<Vec3> {
        let delta = end - start;
        self.physics
            .impact_ray(start, delta.normalize_or_zero(), delta.length())
            .map(|hit| hit.position)
    }
    fn drop_to_floor(&self, _class: &str, origin: Vec3) -> Option<Vec3> {
        use modkit_core::movement::CollisionWorld;
        let trace =
            self.physics
                .trace_hull(origin, origin - Vec3::Z * 256., HUMAN_MINS, HUMAN_MAXS);
        (!trace.start_solid && trace.fraction < 1.)
            .then(|| origin - Vec3::Z * 256. * trace.fraction)
    }
    fn hull_fits(&self, _class: &str, origin: Vec3) -> bool {
        use modkit_core::movement::CollisionWorld;
        // UTIL_DropToFloor's trace ends DIST_EPSILON off the floor; ours ends on the
        // contact, so the fit test (AI_TraceHull origin -> origin + 1) starts slightly up
        // or the floor itself would count as start-solid.
        let start = origin + Vec3::Z * 0.25;
        let trace = self
            .physics
            .trace_hull(start, start + Vec3::Z, HUMAN_MINS, HUMAN_MAXS);
        !trace.start_solid && trace.fraction >= 1.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wall(min: Vec3, max: Vec3) -> modkit_core::Brush {
        modkit_core::Brush {
            contents: 1,
            planes: [
                (Vec3::X, max.x),
                (-Vec3::X, -min.x),
                (Vec3::Y, max.y),
                (-Vec3::Y, -min.y),
                (Vec3::Z, max.z),
                (-Vec3::Z, -min.z),
            ]
            .into_iter()
            .map(|(normal, distance)| modkit_core::Plane { normal, distance })
            .collect(),
        }
    }
    #[test]
    fn sight_is_blocked_by_world_brushes_but_not_by_npc_bodies() {
        use rapier3d::prelude::*;
        // Synthetic: a wall at x 100..110 and an NPC collider (entity 0) at x 50.
        let world = World {
            brushes: vec![wall(Vec3::new(100., -50., -50.), Vec3::new(110., 50., 50.))],
            entities: vec![modkit_core::Entity {
                properties: vec![("classname".into(), "npc_citizen".into())],
            }],
            ..Default::default()
        };
        let mut physics = Physics::new(&world);
        physics.colliders.insert(
            ColliderBuilder::cuboid(16. / 39.37, 16. / 39.37, 36. / 39.37)
                .translation(Vec3::new(50. / 39.37, 0., 0.))
                .user_data(1),
        );
        physics.refresh_queries();
        let sight = PhysicsSight {
            physics: &physics,
            world: &world,
        };
        assert!(
            sight.visible(Vec3::ZERO, Vec3::X * 90., &[]),
            "NPC body ignored"
        );
        assert!(
            !sight.visible(Vec3::ZERO, Vec3::X * 200., &[]),
            "wall blocks"
        );
    }
    #[test]
    fn visible_and_first_solid_agree_across_npc_hitbox_supply_and_wall() {
        use rapier3d::prelude::*;
        let scale = 1. / 39.37;
        let world = World {
            brushes: vec![wall(Vec3::new(150., -50., -50.), Vec3::new(160., 50., 50.))],
            entities: vec![
                modkit_core::Entity {
                    properties: vec![("classname".into(), "npc_citizen".into())],
                },
                modkit_core::Entity {
                    properties: vec![("classname".into(), "item_healthkit".into())],
                },
            ],
            ..Default::default()
        };
        let mut physics = Physics::new(&world);
        // Trace-only NPC hitbox (`NPC_GROUP` / `Group::GROUP_3`) and supply prop at x=50 and x=80.
        physics.colliders.insert(
            ColliderBuilder::cuboid(10. * scale, 10. * scale, 10. * scale)
                .translation(Vec3::new(50. * scale, 0., 0.))
                .collision_groups(InteractionGroups::new(
                    Group::GROUP_3,
                    Group::NONE,
                    InteractionTestMode::Or,
                ))
                .user_data(1),
        );
        physics.colliders.insert(
            ColliderBuilder::cuboid(8. * scale, 8. * scale, 8. * scale)
                .translation(Vec3::new(80. * scale, 0., 0.))
                .user_data(2),
        );
        physics.refresh_queries();
        let sight = PhysicsSight {
            physics: &physics,
            world: &world,
        };
        assert!(sight.visible(Vec3::ZERO, Vec3::X * 120., &[]));
        assert_eq!(sight.first_solid(Vec3::ZERO, Vec3::X * 120., &[]), None);
        assert!(!sight.visible(Vec3::ZERO, Vec3::X * 200., &[]));
        assert!(sight
            .first_solid(Vec3::ZERO, Vec3::X * 200., &[])
            .is_some_and(|p| (p.x - 150.).abs() < 0.5));
    }
    #[test]
    fn model_backed_non_npc_blocks_sight_while_model_backed_npc_does_not() {
        fn mesh_box(min: Vec3, max: Vec3) -> modkit_core::Surface {
            let vertices = (0..8)
                .map(|i| modkit_core::Vertex {
                    normal: Default::default(),
                    position: Vec3::new(
                        if i & 1 == 0 { min.x } else { max.x },
                        if i & 2 == 0 { min.y } else { max.y },
                        if i & 4 == 0 { min.z } else { max.z },
                    ),
                    uv: glam::Vec2::ZERO,
                    light_uv: glam::Vec2::ZERO,
                    color: [255; 4],
                    skin: None,
                })
                .collect();
            modkit_core::Surface {
                flex_source: None,
                background: false,
                material: "synthetic".into(),
                lightmap: None,
                vertices,
                indices: vec![
                    0, 2, 3, 0, 3, 1, 4, 5, 7, 4, 7, 6, 0, 1, 5, 0, 5, 4, 2, 6, 7, 2, 7, 3, 0, 4,
                    6, 0, 6, 2, 1, 3, 7, 1, 7, 5,
                ],
            }
        }
        let npc_inst = modkit_core::ModelInstance {
            background: false,
            model: "synthetic_npc_mesh.mdl".into(),
            origin: Vec3::new(50., 0., 0.),
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "npc_citizen".into(),
            solid: true,
            solid_mode: Some(2),
            entity: Some(0),
            look: String::new(),
        };
        let prop_inst = modkit_core::ModelInstance {
            background: false,
            model: "synthetic_blocker_prop.mdl".into(),
            origin: Vec3::new(150., 0., 0.),
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "prop_dynamic".into(),
            solid: true,
            solid_mode: Some(6),
            entity: Some(1),
            look: String::new(),
        };
        let mut model_assets = std::collections::BTreeMap::new();
        model_assets.insert(
            npc_inst.asset_key(),
            vec![mesh_box(Vec3::splat(-12.), Vec3::new(12., 12., 72.))],
        );
        model_assets.insert(
            prop_inst.asset_key(),
            vec![mesh_box(
                Vec3::new(-10., -24., -24.),
                Vec3::new(10., 24., 72.),
            )],
        );
        let world = World {
            entities: vec![
                modkit_core::Entity {
                    properties: vec![("classname".into(), "npc_citizen".into())],
                },
                modkit_core::Entity {
                    properties: vec![("classname".into(), "prop_dynamic".into())],
                },
            ],
            model_assets,
            model_instances: vec![npc_inst, prop_inst],
            ..Default::default()
        };
        let mut physics = Physics::new(&world);
        physics.refresh_queries();
        let sight = PhysicsSight {
            physics: &physics,
            world: &world,
        };
        assert!(
            sight.visible(Vec3::new(0., 0., 36.), Vec3::new(100., 0., 36.), &[]),
            "model-backed NPC collider must not block sight"
        );
        assert_eq!(
            sight.first_solid(Vec3::new(0., 0., 36.), Vec3::new(100., 0., 36.), &[]),
            None
        );
        assert!(
            !sight.visible(Vec3::new(0., 0., 36.), Vec3::new(220., 0., 36.), &[]),
            "model-backed non-NPC blocker must stop sight"
        );
        assert!(sight
            .first_solid(Vec3::new(0., 0., 36.), Vec3::new(220., 0., 36.), &[])
            .is_some_and(|p| (p.x - 140.).abs() < 1.0));
    }
    #[test]
    fn placement_drops_to_the_floor_and_rejects_a_wall() {
        use crate::ai::spawn::{place, SpawnRequest};
        // Synthetic: a floor (top z 0) and a wall at x 200..220.
        let world = World {
            brushes: vec![
                wall(Vec3::new(-500., -500., -16.), Vec3::new(500., 500., 0.)),
                wall(Vec3::new(200., -500., 0.), Vec3::new(220., 500., 200.)),
            ],
            ..Default::default()
        };
        let physics = Physics::new(&world);
        let request = SpawnRequest {
            classname: "npc_metropolice".into(),
            name: None,
            equipment: String::new(),
            aimed: true,
            ..Default::default()
        };
        let placement = PhysicsPlacement { physics: &physics };
        let eye = Vec3::new(0., 0., 64.);
        let floor = place(&request, eye, Vec3::new(1., 0., -1.), &placement).unwrap();
        assert!(
            (floor.origin - Vec3::new(64., 0., 0.)).length() < 1.,
            "{floor:?}"
        );
        assert!(floor.yaw.abs() < 1e-3);
        // Aiming straight at the wall: the hull overlaps it ("Bad Position").
        assert!(place(&request, eye, Vec3::X, &placement).is_err());
    }
    #[test]
    fn yaw_clamps_at_the_motor_rate_and_wraps() {
        // MaxYawSpeed 45 -> 450 deg/s, 0.1 s think: 45 degrees per think.
        assert_eq!(clamp_yaw(450., 0., 90., 0.1), 45.);
        assert_eq!(clamp_yaw(450., 60., 90., 0.1), 90.);
        assert_eq!(clamp_yaw(450., 170., -170., 0.1), -170.);
        assert!((clamp_yaw(450., -170., 100., 0.1) - (-215.)).abs() < 1e-4);
    }
}
