//! The player's physics shadow: an 85 kg object that follows the player's hull, pushes what
//! physics moves and tells the player where that left them (Source SDK server/player.cpp
//! SetupVPhysicsShadow, PostThinkVPhysics and VPhysicsShadowUpdate; the retail physics
//! controller's own rules for its speed).
//!
//! Unlike Source's, this shadow does not collide with the world: its height always follows
//! the player's, [`Physics::hull_toward`] and `short_of_walls` stand in for the walls and a
//! fixed drop in speed for the floor's friction. It has no gravity either; on what physics moves it presses down
//! by itself.

use super::{
    and_groups, pose, vector, Physics, PreStep, NPC_GROUP, PLAYER_GROUPS, PLAYER_PUSH_MASS_LIMIT,
    PLAYER_PUSH_SPEED_LIMIT, PLAYER_SHADOW_MASS, PROJECTILE_GROUP, RAGDOLL_GROUP, SCALE,
    SHADOW_GROUP, VPHYSICS_CONTACT_MARGIN,
};
use glam::{Quat, Vec3};
use modkit_core::movement::{CollisionWorld, Player};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::{
    Aabb, ActiveHooks, CoefficientCombineRule, Collider, ColliderBuilder, ColliderHandle, Cuboid,
    Group, QueryFilter, RigidBody, RigidBodyBuilder, RigidBodyHandle, SharedShape,
};
use std::collections::HashMap;

mod underfoot;
pub use underfoot::ShadowSide;

/// IsRideablePhysics: ground of more than twice the player's mass carries the player.
const RIDEABLE_MASS: f32 = 2. * PLAYER_SHADOW_MASS;
/// The controller puts its object at the target when that is farther away than this.
const TELEPORT_DISTANCE: f32 = 24.;
/// The feet are that much lower than the shadow after a step down.
const STEP_DOWN: f32 = 2.;
/// m_outStepHeight above which the shadow goes to the player instead of only up.
const STEP_TELEPORT: f32 = 4.;
/// The "player" surfaceprop's friction (SetupVPhysicsShadow).
const FRICTION: f32 = 0.5;
/// What an ordinary floor's friction takes from the shadow's speed in a second.
const FLOOR_FRICTION: f32 = FRICTION * 0.8 * 600.;
/// What the shadow presses down with (units/s2): on the ground the retail controller adds a
/// second gravity to the first.
const PRESS: f32 = 2. * 600.;
/// The most a support carries of that, in times its own weight. Rapier's contacts are springs
/// only as stiff as the lighter body needs: a 3 kg box would sink an inch into the floor.
const LOAD_LIMIT: f32 = 12.;
/// Slower than this is Rapier's doing, not the game's (units/s): bodies at rest creep, and
/// they lose a contact that is a hair apart.
const CREEP: f32 = 3.;
/// How far ahead the shadow and what comes at it see their hit, so that it happens at full
/// speed and at the surface.
const LOOK_AHEAD: f32 = 24.;
/// The player's moves stop this far from what blocks them.
const DIST_EPSILON: f32 = 0.03125;
/// sv_stepsize: what is no higher does not stop a player on foot.
const STEP: f32 = 18.;
/// Objects this close touch (VPhysics keeps a contact while its gap is small).
const TOUCH_GAP: f32 = 0.1;
/// How deep the shadow may sink into its support.
const GIVE: f32 = 1.;
/// The shadow touches what the player landed on within this many steps.
const LANDING_TICKS: u8 = 3;

/// One move of the player as the shadow needs it.
#[derive(Clone, Copy, Debug)]
pub struct ShadowMove {
    /// The feet before the move (m_oldOrigin) and after it.
    pub old_feet: Vec3,
    pub feet: Vec3,
    pub velocity: Vec3,
    /// The velocity the move set out with, before anything blocked it.
    pub swept: Vec3,
    pub crouched: bool,
    /// On the ground and alive.
    pub grounded: bool,
    /// m_outStepHeight: how far the move stepped up.
    pub step_height: f32,
    /// m_outWishVel: where the player wanted to go.
    pub wish_velocity: Vec3,
    /// The entity the player carries; the shadow never pushes it.
    pub held: Option<usize>,
}

impl ShadowMove {
    pub fn new(player: &Player, old_feet: Vec3, held: Option<usize>) -> Self {
        Self {
            old_feet,
            feet: player.feet,
            velocity: player.velocity,
            swept: player.swept_velocity,
            crouched: player.crouched,
            grounded: player.grounded && !player.dead,
            step_height: player.step_height,
            wish_velocity: player.wish_velocity,
            held,
        }
    }
    fn is_finite(&self) -> bool {
        let (places, speeds) = (self.old_feet + self.feet, self.velocity + self.swept);
        (places + speeds + self.wish_velocity).is_finite()
    }
    fn center(&self, feet: Vec3) -> Vec3 {
        feet + Vec3::Z * half_hull(self.crouched).z
    }
}

/// What a move leaves for the feedback after the next physics step.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct ShadowState {
    /// m_touchedPhysObject: the move ran into a body that physics moves.
    touched: bool,
    /// The physics object under the feet (GetGroundVPhysics), and how deep the shadow sank
    /// into it.
    ground: Option<RigidBodyHandle>,
    sunk: f32,
    /// The velocity the shadow entered the step with, and the step's length.
    driven: Vec3,
    dt: f32,
    /// Where `update_player_shadow` last saw `player.feet`; an external teleport before the
    /// next feedback pass invalidates the stale shadow state so it cannot snap the player back.
    feet: Option<Vec3>,
    /// How fast the player fell onto that ground, and for how many ticks more the shadow may
    /// first touch it.
    fall: (f32, u8),
}

/// Half of VEC_HULL or VEC_DUCK_HULL; the body's origin is the hull's center.
fn half_hull(crouched: bool) -> Vec3 {
    Vec3::new(16., 16., if crouched { 18. } else { 36. })
}

/// The shadow's box and its offset from the body's origin: the hull at its sides and top,
/// raised at the bottom by the margin props keep, so that a player who stands on a prop only
/// just touches it.
fn shadow_box(crouched: bool) -> (Vec3, Vec3) {
    let raised = Vec3::Z * ((VPHYSICS_CONTACT_MARGIN - DIST_EPSILON) * 0.5);
    (half_hull(crouched) - raised, raised)
}

/// The contact planes that limit the shadow's speed, and the speed they allow into them.
struct Planes {
    normals: Vec<Vec3>,
    limit: f32,
}

impl Planes {
    /// The retail controller's plane rule: one plane takes what exceeds the limit, two leave
    /// the speed along their crease, more stop a shadow that runs into any of them.
    fn clip(&self, velocity: Vec3) -> Vec3 {
        match self.normals.as_slice() {
            [] => velocity,
            [n] => velocity - *n * (velocity.dot(*n) - self.limit).max(0.),
            [a, b] => {
                let crease = a.cross(*b);
                crease * crease.dot(velocity)
            }
            many if many.iter().any(|n| n.dot(velocity) > 0.) => Vec3::ZERO,
            _ => velocity,
        }
    }

    /// A shadow that wants into what cannot give way leans on it: Rapier forgets a contact
    /// between resting bodies a hair apart, and the shadow would hit it anew at full speed.
    fn lean(&self, velocity: Vec3, wanted: Vec3) -> Vec3 {
        let lean = |v: Vec3, n: &Vec3| v + *n * (CREEP.min(wanted.dot(*n)) - v.dot(*n)).max(0.);
        match self.limit > 0. {
            true => velocity,
            false => self.normals.iter().fold(velocity, lean),
        }
    }
}

impl Physics {
    /// CBasePlayer::PostThinkVPhysics and UpdateVPhysicsPosition for one tick: where the
    /// shadow should go in the next physics step, and how fast it may.
    pub fn update_player_shadow(&mut self, player: &ShadowMove, dt: f32) {
        if !player.is_finite() || dt <= 0. {
            return;
        }
        let handle = self.shadow_body(player);
        self.foresee_hits(player.center(player.feet), half_hull(player.crouched));
        let held = player.held.and_then(|id| self.dynamic.get(&id).copied());
        let half = half_hull(player.crouched);
        let ground = self.physics_ground(player, held);
        self.world_sides.shadow.excluded = self.shadow_exclusions(held, ground);
        let swept = player.swept * dt;
        let swept = swept + swept.normalize_or_zero() * DIST_EPSILON;
        let touched = self
            .first_movable(half, player.center(player.old_feet), swept, held)
            .is_some_and(|(body, _)| Some(body) != ground);
        let wish = player.wish_velocity;
        let mut target = player.center(player.feet);
        if touched && player.grounded && ground.is_none() && player.step_height <= 0. {
            // Halfway to where the player wanted to be: this is what shoves the object.
            target = (target + player.center(player.old_feet + wish * dt)) * 0.5;
        }
        if ground.is_some() {
            target.z -= self.shadow.sunk;
        }
        let Some(body) = self.bodies.get(handle) else {
            return;
        };
        let (mut position, current) = (body.translation() / SCALE, body.linvel() / SCALE);
        // Whoever walks down a step (StayOnGround) is not driven after his feet into what he came
        // from: the installed game's controller has no downward speed to do that with.
        let stepped_down = player.grounded && ground.is_none() && position.z - target.z > STEP_DOWN;
        if player.step_height > STEP_TELEPORT || stepped_down {
            position = target;
        } else if player.step_height > 0.1 {
            position.z = target.z;
        }
        let velocity = if position.distance(target) > TELEPORT_DISTANCE {
            position = target;
            Vec3::ZERO
        } else {
            let tracking = (target - position) / dt;
            let wanted = if touched || ground.is_some() {
                // On physics ground nothing else holds a player who stands still: friction
                // carries the shadow along with it.
                let base = self.ride_velocity(ground, player.feet);
                let hold = self.at_rest(ground, player.feet).then_some(CREEP);
                let to = controlled(current - base, tracking, wish, hold.unwrap_or(0.)) + base;
                // What raises the ground raises the shadow, whose weight alone is against it.
                to.with_z(ground.map_or(to.z, |_| to.z.max(current.z)))
            } else {
                tracking
            };
            let planes = self.contact_planes(wanted);
            let mut velocity = planes.clip(wanted);
            if touched && player.grounded && ground.is_none() {
                velocity = rubbed(velocity, dt);
            }
            let velocity = planes.lean(velocity, wanted);
            let mut velocity = self.short_of_immovable(player, position, velocity, held, dt);
            if touched || ground.is_some() {
                velocity = self.short_of_walls(half, position, velocity, dt);
            }
            velocity - Vec3::Z * self.press(ground) * dt
        };
        let fall = match (ground, self.shadow.ground) {
            (Some(_), None) => (player.swept.z.min(0.), LANDING_TICKS),
            (Some(_), Some(_)) if self.shadow.fall.1 > 0 => {
                (self.shadow.fall.0, self.shadow.fall.1 - 1)
            }
            _ => (0., 0),
        };
        self.shadow = ShadowState {
            touched,
            ground,
            sunk: 0.,
            driven: velocity,
            dt,
            feet: Some(player.feet),
            fall,
        };
        self.carry_underfoot(ground, player.feet, velocity, dt);
        self.sync_player_shadow_body(handle, position, velocity);
    }

    /// The shadow meets what the player lands on as fast as he fell: the retail controller
    /// corrects it only along the wish there, which has no height. This one is led to where he
    /// stands, so the impacts of the step are told instead.
    pub(super) fn tell_landing(&self, before: &mut HashMap<RigidBodyHandle, PreStep>) {
        let shadow = self
            .player_shadow
            .and_then(|(body, _)| before.get_mut(&body));
        if let Some(start) = shadow {
            start.velocity.z = start.velocity.z.min(self.shadow.fall.0 * SCALE);
        }
    }

    /// CBasePlayer::VPhysicsShadowUpdate: after the physics step, a player whose shadow
    /// touches something that physics moves takes the shadow's place and what its velocity
    /// has beyond the player's own, once they are 2 units or 10 units/s apart.
    pub fn player_shadow_feedback(&mut self, player: &mut Player) {
        let Some((handle, crouched)) = self.player_shadow else {
            return;
        };
        if player.dead || crouched != player.crouched {
            return;
        }
        let state = self.shadow;
        if state
            .feet
            .is_some_and(|last| player.feet.distance(last) > 1.)
        {
            self.shadow = ShadowState::default();
            return;
        }
        let touched = state.touched || self.shadow_touches();
        if !touched && state.ground.is_none() {
            return;
        }
        let Some(body) = self.bodies.get(handle) else {
            return;
        };
        let half = half_hull(crouched);
        let mut place = body.translation() / SCALE - Vec3::Z * half.z;
        // GetShadowVelocity: relative to ground that carries the player.
        let mut velocity = body.linvel() / SCALE - self.ride_velocity(state.ground, player.feet);
        if state.ground.is_none() {
            // The shadow's height is the player's own; only what the step changed counts,
            // and nothing holds the shadow up where the player stands.
            velocity.z = player.velocity.z + velocity.z - state.driven.z;
            if player.grounded {
                place.z = place.z.max(player.feet.z);
            }
        }
        let rideable = self.rideable(state.ground).is_some();
        let (far, fast) = if rideable { (1., 5.) } else { (2., 10.) };
        let drift = (velocity - player.velocity).length();
        let (mins, maxs) = (Vec3::new(-16., -16., 0.), half.with_z(half.z * 2.));
        if state.ground.is_some() {
            // Rapier's contacts give under a load (a lift pushes a crate at the player): the
            // feet stand on what the shadow sank into.
            let above = place + Vec3::Z * GIVE;
            let down = self.trace_hull(above, place, mins, maxs);
            if !down.start_solid {
                self.shadow.sunk = GIVE * (1. - down.fraction);
                place.z += self.shadow.sunk;
            }
        }
        let free = |at: Vec3| !self.trace_hull(at, at, mins, maxs).start_solid;
        let place_free = free(place);
        if player.feet.distance(place) >= far || drift >= fast || !touched {
            if drift >= fast && !rideable {
                let speed = player.velocity.length();
                let ahead = player.velocity.normalize_or_zero();
                let along = velocity.dot(ahead).clamp(-speed, speed);
                player.velocity += velocity - ahead * along;
            }
            player.feet = if place_free {
                place
            } else {
                self.hull_toward(player.feet, place, mins, maxs)
            };
        } else if place_free && !free(player.feet) {
            player.feet = place;
        }
        if !place_free && free(player.feet) {
            let center = player.feet + Vec3::Z * half.z;
            if let Some(body) = self.bodies.get_mut(handle) {
                body.set_translation(vector(center), true);
            }
        }
    }

    /// The shadow comes along with what carries the player (a train or lift: Source's
    /// rests on it).
    pub fn carry_player_shadow(&mut self, by: Vec3) {
        if by == Vec3::ZERO || !by.is_finite() {
            return;
        }
        if let Some(body) = self
            .player_shadow
            .and_then(|(handle, _)| self.bodies.get_mut(handle))
        {
            let at = body.translation();
            body.set_translation(at + vector(by), true);
        }
        if let Some(feet) = &mut self.shadow.feet {
            *feet += by;
        }
    }

    /// A flying player has no shadow (VPHYS_NOCLIP turns its collisions off).
    pub fn remove_player_shadow(&mut self) {
        if let Some((handle, _)) = self.player_shadow.take() {
            self.remove_body(handle);
            self.drag_disabled.remove(&handle);
            self.world_sides.shadow = ShadowSide::default();
        }
        self.shadow = ShadowState::default();
    }

    pub fn player_shadow_center(&self) -> Option<Vec3> {
        let body = self.bodies.get(self.player_shadow?.0)?;
        Some(body.translation() / SCALE)
    }

    /// SetupVPhysicsShadow for a new shadow, SetVCollisionState when the hull changes: the
    /// other hull starts where the player is, with the player's velocity.
    fn shadow_body(&mut self, player: &ShadowMove) -> RigidBodyHandle {
        let (half, raised) = shadow_box(player.crouched);
        let shape = SharedShape::cuboid(half.x * SCALE, half.y * SCALE, half.z * SCALE);
        let center = player.center(player.feet);
        if let Some((handle, crouched)) = self
            .player_shadow
            .filter(|(handle, _)| self.bodies.contains(*handle))
        {
            if crouched != player.crouched {
                for collider in &self.world_sides.shadow.colliders {
                    if let Some(c) = self.colliders.get_mut(*collider) {
                        c.set_shape(shape.clone());
                    }
                }
                let body = &mut self.bodies[handle];
                body.set_translation(vector(center), true);
                body.set_linvel(vector(player.velocity), true);
                self.player_shadow = Some((handle, player.crouched));
            }
            return handle;
        }
        let handle = self.bodies.insert(
            RigidBodyBuilder::dynamic()
                .pose(pose(center, Quat::IDENTITY))
                .lock_rotations()
                .gravity_scale(0.)
                .additional_mass(PLAYER_SHADOW_MASS)
                .ccd_enabled(false)
                .soft_ccd_prediction(LOOK_AHEAD * SCALE),
        );
        let collider = self.colliders.insert_with_parent(
            ColliderBuilder::new(shape)
                .translation(vector(raised))
                .density(0.)
                .friction(FRICTION)
                .friction_combine_rule(CoefficientCombineRule::Multiply)
                .active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS)
                .collision_groups(and_groups(
                    SHADOW_GROUP,
                    Group::ALL
                        .difference(PROJECTILE_GROUP)
                        .difference(NPC_GROUP)
                        .difference(SHADOW_GROUP),
                )),
            handle,
            &mut self.bodies,
        );
        self.world_sides.shadow.colliders = vec![collider];
        self.drag_disabled.insert(handle);
        self.ccd_gated.insert(handle, 0.);
        self.player_shadow = Some((handle, player.crouched));
        handle
    }

    /// Has what physics moves near the shadow predict its contacts too: Rapier foresees a hit
    /// only from the speed of a body that asks for it, and a box that slid into a standing
    /// player was found when it was already inside the hull, which then could not move.
    fn foresee_hits(&mut self, center: Vec3, half: Vec3) {
        let reach = vector(half + Vec3::splat(LOOK_AHEAD));
        let near: Vec<_> = self
            .queries(Self::movable_filter())
            .intersect_aabb_conservative(Aabb::from_half_extents(vector(center), reach))
            .filter_map(|(_, collider)| collider.parent())
            .filter(|body| self.bodies[*body].soft_ccd_prediction() == 0.)
            .collect();
        for body in near {
            self.bodies[body].set_soft_ccd_prediction(LOOK_AHEAD * SCALE);
        }
    }

    /// GetGroundVPhysics: the body under the feet, when physics moves it and nothing else
    /// there is higher.
    fn physics_ground(
        &self,
        player: &ShadowMove,
        held: Option<RigidBodyHandle>,
    ) -> Option<RigidBodyHandle> {
        if !player.grounded {
            return None;
        }
        // A little narrower than the hull: what it only touches at its sides is not under it.
        let half = half_hull(player.crouched) - Vec3::new(TOUCH_GAP, TOUCH_GAP, 0.);
        let (from, by) = (player.feet + Vec3::Z * 0.5, Vec3::Z * -2.5);
        let (body, near) = self.first_movable(half, player.center(from), by, held)?;
        let maxs = Vec3::new(16., 16., half.z * 2.);
        let all = self.trace_hull(from, from + by, Vec3::new(-16., -16., 0.), maxs);
        (all.start_solid || all.fraction + 0.05 >= near).then_some(body)
    }

    /// IsRideablePhysics: ground that carries the player.
    fn rideable(&self, ground: Option<RigidBodyHandle>) -> Option<&RigidBody> {
        let body = self.bodies.get(ground?)?;
        (body.mass() > RIDEABLE_MASS).then_some(body)
    }

    /// How fast rideable ground moves the player's place on it.
    fn ride_velocity(&self, ground: Option<RigidBodyHandle>, feet: Vec3) -> Vec3 {
        self.rideable(ground)
            .map_or(Vec3::ZERO, |b| b.velocity_at_point(vector(feet)) / SCALE)
    }

    /// Physics ground that lies still, where friction holds the player's place.
    fn at_rest(&self, ground: Option<RigidBodyHandle>, feet: Vec3) -> bool {
        ground.and_then(|b| self.bodies.get(b)).is_some_and(|b| {
            let moves = b.velocity_at_point(vector(feet)) / SCALE;
            moves.truncate().length() < CREEP
        })
    }

    /// What the shadow presses the ground with: nothing where physics does not move it.
    fn press(&self, ground: Option<RigidBodyHandle>) -> f32 {
        ground.and_then(|b| self.bodies.get(b)).map_or(0., |b| {
            PRESS.min(LOAD_LIMIT * 600. * b.mass() / PLAYER_SHADOW_MASS)
        })
    }

    /// The first body physics moves in the way of a hull centered at `from`, and the share
    /// of the way to it.
    fn first_movable(
        &self,
        half: Vec3,
        from: Vec3,
        by: Vec3,
        held: Option<RigidBodyHandle>,
    ) -> Option<(RigidBodyHandle, f32)> {
        if by == Vec3::ZERO {
            return None;
        }
        let options = ShapeCastOptions {
            stop_at_penetration: false,
            ..ShapeCastOptions::with_max_time_of_impact(1.)
        };
        let (collider, hit) = self.queries(Self::movable_filter()).cast_shape(
            &pose(from, Quat::IDENTITY),
            vector(by),
            &Cuboid::new(vector(half)),
            options,
        )?;
        let body = self.colliders.get(collider)?.parent()?;
        self.bodies
            .get(body)
            .filter(|b| b.is_dynamic() && Some(body) != held)
            .map(|_| (body, hit.time_of_impact))
    }

    /// The shadow's contacts: the normal into what it touches, that body and the load on the
    /// contact in newtons. Rapier's distances are from before the last step; what moved off
    /// the shadow since then no longer touches it.
    fn shadow_contacts(&self) -> impl Iterator<Item = (Vec3, RigidBodyHandle, f32)> + '_ {
        let dt = self.shadow.dt.max(1e-3);
        let own = self.player_shadow.map(|(handle, _)| handle);
        // Where a contact's anchor, kept in its body's frame, is now.
        let now = |body: Option<RigidBodyHandle>, anchor| {
            body.and_then(|b| self.bodies.get(b))
                .map_or(anchor, |b| b.center_of_mass() + b.rotation() * anchor)
        };
        self.world_sides
            .shadow
            .colliders
            .iter()
            .flat_map(move |shadow| {
                self.narrow
                    .contact_pairs_with(*shadow)
                    .filter_map(move |pair| {
                        let (sign, other) = if pair.collider1 == *shadow {
                            (1., pair.collider2)
                        } else {
                            (-1., pair.collider1)
                        };
                        let body = self.colliders.get(other)?.parent()?;
                        Some((sign, body, pair))
                    })
                    .flat_map(move |(sign, body, pair)| {
                        let (first, second) = if sign > 0. {
                            (own, Some(body))
                        } else {
                            (Some(body), own)
                        };
                        pair.manifolds().iter().filter_map(move |manifold| {
                            let normal = manifold.data.normal;
                            let near = manifold.data.solver_contacts.iter().any(|c| {
                                let gap = now(second, c.anchor2) - now(first, c.anchor1);
                                gap.dot(normal) <= TOUCH_GAP * SCALE
                            });
                            let load: f32 = manifold.points.iter().map(|p| p.data.impulse).sum();
                            near.then(|| (normal * sign, body, load / dt))
                        })
                    })
            })
    }

    /// IPhysicsPlayerController::IsInContact: with something that physics moves.
    fn shadow_touches(&self) -> bool {
        self.shadow_contacts().next().is_some()
    }

    /// The retail controller's contact planes: at most 50 units/s into something the player
    /// can push, nothing once a contact is heavier than the push mass limit or cannot give
    /// way. The first hit is not limited; it lands at the shadow's full speed.
    fn contact_planes(&self, velocity: Vec3) -> Planes {
        let mut planes = Planes {
            normals: Vec::new(),
            limit: PLAYER_PUSH_SPEED_LIMIT,
        };
        for (normal, body, load) in self.shadow_contacts() {
            if normal.z <= -0.99 {
                continue;
            }
            if self.immovable(body, normal) {
                planes.limit = 0.;
            }
            if velocity.dot(normal) + load / PLAYER_SHADOW_MASS > planes.limit
                && planes.normals.len() < 8
                && planes.normals.iter().all(|n| n.dot(normal) <= 0.99)
            {
                planes.normals.push(normal);
            }
        }
        planes
    }

    /// Too heavy to push, or pressed against something fixed (or too heavy) behind it: a
    /// shove into a wall would leave it inside the player's hull.
    fn immovable(&self, body: RigidBodyHandle, along: Vec3) -> bool {
        self.bodies
            .get(body)
            .is_none_or(|b| b.mass() > PLAYER_PUSH_MASS_LIMIT)
            || self.blocked_along(body, along)
    }

    /// The velocity that stops the shadow at the first body that cannot give way: one that
    /// follows a falling or walking player several units a tick was already deep inside
    /// when the step found the contact (a landing rammed a 5 kg box 1.7 units into the
    /// floor, and its rebound filled the player's hull).
    fn short_of_immovable(
        &self,
        player: &ShadowMove,
        position: Vec3,
        velocity: Vec3,
        held: Option<RigidBodyHandle>,
        dt: f32,
    ) -> Vec3 {
        let (half, raised) = shadow_box(player.crouched);
        let (shape, delta) = (Cuboid::new(vector(half)), velocity * dt);
        let groups = and_groups(
            SHADOW_GROUP,
            Group::ALL
                .difference(PROJECTILE_GROUP)
                .difference(NPC_GROUP)
                .difference(SHADOW_GROUP)
                .difference(RAGDOLL_GROUP),
        );
        let direction = velocity.normalize_or_zero();
        let in_the_way = |_: ColliderHandle, collider: &Collider| {
            collider.parent().is_some_and(|b| {
                Some(b) != held
                    && self.bodies.get(b).is_some_and(|b| b.is_dynamic())
                    && self.immovable(b, direction)
            })
        };
        let filter = QueryFilter::default()
            .groups(groups)
            .exclude_sensors()
            .predicate(&in_the_way);
        let Some((_, hit)) = self.queries(filter).cast_shape(
            &pose(position + raised, Quat::IDENTITY),
            vector(delta),
            &shape,
            ShapeCastOptions::with_max_time_of_impact(1.),
        ) else {
            return velocity;
        };
        let into = velocity.dot(hit.normal1);
        velocity - hit.normal1 * (into - into * hit.time_of_impact).max(0.)
    }

    /// What the walls leave of the shadow's velocity: one that does not simply follow the player
    /// (who lands on a crate at full speed and is stopped by the wall behind it) would fly on
    /// through them and then pull the player back. What the player steps onto is no wall.
    fn short_of_walls(&self, half: Vec3, from: Vec3, mut velocity: Vec3, dt: f32) -> Vec3 {
        let raised = Vec3::Z * (STEP * 0.5);
        let shape = Cuboid::new(vector(half - raised));
        let solid = |handle: ColliderHandle, collider: &Collider| {
            collider.is_enabled()
                && !self.npc_hitboxes.contains(&handle)
                && !self.player_passes.contains(&handle)
        };
        let filter = QueryFilter::exclude_dynamic()
            .groups(PLAYER_GROUPS)
            .exclude_sensors()
            .predicate(&solid);
        for _ in 0..3 {
            let Some((_, hit)) = self.queries(filter).cast_shape(
                &pose(from + raised, Quat::IDENTITY),
                vector(velocity.with_z(0.) * dt),
                &shape,
                ShapeCastOptions::with_max_time_of_impact(1.),
            ) else {
                break;
            };
            let wall = hit.normal1.with_z(0.).normalize_or_zero();
            let into = velocity.dot(wall);
            if into <= 0.01 {
                break;
            }
            velocity -= wall * into * (1. - hit.time_of_impact);
        }
        velocity
    }

    /// As far as the hull gets from `from` toward `to`, along what it meets on the way.
    fn hull_toward(&self, from: Vec3, to: Vec3, mins: Vec3, maxs: Vec3) -> Vec3 {
        let (mut at, mut left) = (from, to - from);
        for _ in 0..2 {
            let trace = self.trace_hull(at, at + left, mins, maxs);
            if trace.start_solid {
                break;
            }
            at += left * trace.fraction;
            left *= 1. - trace.fraction;
            left -= trace.normal * left.dot(trace.normal).min(0.);
        }
        at
    }
}

/// The retail controller's correction while the player touches a physics object: only along
/// the axes of the wish, each by at most the wish times |1 - speed|, where the speed is the
/// shadow's along the wish in meters per second (retail multiplies the two as they are).
/// `hold` is allowed on every axis.
fn controlled(current: Vec3, tracking: Vec3, wish: Vec3, hold: f32) -> Vec3 {
    let along = (current * SCALE).dot(wish.normalize_or_zero()).max(0.);
    let bound = (wish * (1. - along)).abs() + Vec3::splat(hold);
    (current + (tracking - current).clamp(-bound, bound)).with_z(tracking.z)
}

/// The floor's friction on the shadow. The controller presses it down with twice its weight
/// (Source's own rule for a shadow on the ground).
fn rubbed(velocity: Vec3, dt: f32) -> Vec3 {
    let slide = velocity.with_z(0.);
    let kept = (slide.length() - 2. * FLOOR_FRICTION * dt).max(0.);
    (slide.normalize_or_zero() * kept).with_z(velocity.z)
}

#[cfg(test)]
mod tests;
