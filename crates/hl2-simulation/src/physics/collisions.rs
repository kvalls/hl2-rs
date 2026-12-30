//! A step's new contacts as VPhysics collision events, and what each impact did to its two
//! objects. VPhysics solves one impact at a time, so an event's velocities differ by that
//! impact's impulse alone, as those do that `impacts` solves. What Rapier meets it solves
//! together with all contacts of a step, so a body's whole change also holds what the floor and
//! its other neighbors did.
use super::{Physics, PreStep, SCALE};
use glam::Vec3;
use rapier3d::prelude::{Collider, ColliderHandle, RigidBody, RigidBodyHandle};
use std::collections::{HashMap, HashSet};

/// One VPhysics-style collision event (gamevcollisionevent_t subset).
#[derive(Clone, Debug)]
pub struct PhysicsCollision {
    pub colliders: [ColliderHandle; 2],
    /// Entity ids; None for world geometry and free bodies (thrown frags).
    pub entities: [Option<usize>; 2],
    /// Surfaceprop of authored bodies; None when the collider carries none (world).
    pub surfaceprops: [Option<String>; 2],
    pub position: Vec3,
    /// Each side's object origin (pObject->GetPosition), the contact for fixed geometry.
    pub origins: [Vec3; 2],
    /// Contact normal (from the first collider toward the second).
    pub normal: Vec3,
    /// collisionSpeed: relative normal speed before the impact, units/s.
    pub speed: f32,
    /// deltaCollisionTime: seconds since this pair last started touching.
    pub delta_time: f32,
    /// Each side's body velocity before and after this impact alone (units/s; zero for fixed
    /// or kinematic colliders) and mass (0 when not dynamic): gamevcollisionevent_t
    /// preVelocity/postVelocity and GetMass for impact damage. Only `resolved_collisions` have
    /// the velocity after it.
    pub pre_velocities: [Vec3; 2],
    pub post_velocities: [Vec3; 2],
    pub masses: [f32; 2],
    /// Each side's angular velocity before the impact (rad/s, world axes).
    pub spins: [Vec3; 2],
    /// Each side's angular speed before the step (deg/s) and DotProductAbs(GetInertia,
    /// local preAngularVelocity): the principal inertia (kg m^2: the retail
    /// vphysics.dll applies no length conversion to it) times the local angular
    /// velocity in deg/s; zero for non-dynamic sides.
    pub angular: [(f32, f32); 2],
}
/// IVP reports a step's impacts in time order, so a fast prop's first collision is the
/// face it meets head-on. Rapier finds them together, one event per collider pair, in a
/// pair order that changes between runs (a launched sawblade meeting a pillar made of
/// two stacked brushes logged either the face, dot 1.0, or the lower brush's top edge,
/// dot 0.1). Hardest impacts first (collisionSpeed, stable) stands in for the time
/// order, so first-collision rules (HandleInteractionStick, the launch damage bonus) see
/// the head-on impact.
pub fn impact_order(collisions: &mut [PhysicsCollision]) {
    collisions.sort_by(|a, b| b.speed.total_cmp(&a.speed));
}
/// Two colliders that met: where (m), when, and how each side moved before and after.
pub(super) struct Meeting {
    pub pair: (ColliderHandle, ColliderHandle),
    pub place: Vec3,
    /// From the first to the second.
    pub normal: Vec3,
    /// How fast they closed (m/s), and the simulated second.
    pub speed: f32,
    pub time: f64,
    /// Velocity and spin (m/s, rad/s).
    pub before: [(Vec3, Vec3); 2],
    pub after: [(Vec3, Vec3); 2],
}
/// What VPhysics has as one object: a body, an entity's still colliders, or the world (0).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Object {
    Body(RigidBodyHandle),
    Still(u128),
}
/// What a step's contacts did to one body along their normals (kg m/s).
#[derive(Default)]
struct Pushes {
    /// From the object it is asked about, with the friction and restitution coefficients of
    /// those contacts.
    pair: Vec3,
    friction: f32,
    restitution: f32,
    /// From everything else.
    others: Vec3,
}

fn gravity_step(body: &RigidBody, dt: f32) -> Vec3 {
    Vec3::Z * (-600. * SCALE * dt * body.gravity_scale())
}

impl Physics {
    /// Forget the pair times of colliders that no longer exist (past 4096 pairs).
    fn forget_pair_times(&mut self) {
        if self.pair_times.len() > 4096 {
            let colliders = &self.colliders;
            self.pair_times
                .retain(|(a, b), _| colliders.contains(*a) && colliders.contains(*b));
        }
    }
    /// New contacts of this step as VPhysics collision events: the pre-step relative
    /// speed along the contact normal (collisionSpeed) and the time since the pair last
    /// touched (deltaCollisionTime). Resting contacts that persist raise no event.
    pub(super) fn collect_collisions(&mut self, before: &HashMap<RigidBodyHandle, PreStep>) {
        self.collisions.clear();
        let mut touching = HashSet::new();
        let mut met = Vec::new();
        for pair in self.narrow.contact_pairs() {
            if !pair.has_any_active_contact() {
                continue;
            }
            let key = (pair.collider1, pair.collider2);
            touching.insert(key);
            if self.touching.contains(&key) {
                continue;
            }
            let (Some(c1), Some(c2)) = (
                self.colliders.get(pair.collider1),
                self.colliders.get(pair.collider2),
            ) else {
                continue;
            };
            let Some((manifold, point)) = pair.manifolds().iter().find_map(|m| {
                m.points
                    .iter()
                    .find(|p| p.dist <= 0.01)
                    .or(m.points.first())
                    .map(|p| (m, p))
            }) else {
                continue;
            };
            let start = |c: &Collider| c.parent().and_then(|b| before.get(&b)).copied();
            let starts = [start(c1), start(c2)];
            if starts.iter().all(Option::is_none) {
                continue;
            }
            let place = c1.position() * point.local_p1;
            let normal = manifold.data.normal;
            let [first, second] = starts.map(|start| {
                let start = start.unwrap_or_default();
                start.velocity + start.spin.cross(place - start.center)
            });
            let motion = starts.map(|start| start.map_or_default(|s| (s.velocity, s.spin)));
            met.push(Meeting {
                pair: key,
                place,
                normal,
                speed: (first - second).dot(normal).abs(),
                time: self.time,
                before: motion,
                after: motion,
            });
        }
        for meeting in &met {
            let event = self.meeting_event(meeting);
            self.collisions.extend(event);
        }
        self.forget_pair_times();
        self.touching = touching;
        impact_order(&mut self.collisions);
    }
    fn meeting_event(&mut self, met: &Meeting) -> Option<PhysicsCollision> {
        let colliders = [met.pair.0, met.pair.1];
        let last = self.pair_times.insert(met.pair, met.time);
        let sides = [
            self.colliders.get(colliders[0])?,
            self.colliders.get(colliders[1])?,
        ];
        let body = |side: usize| self.bodies.get(sides[side].parent()?);
        let moved = |side: usize| body(side).filter(|b| b.is_dynamic());
        let velocity = |side: usize, motion: &[(Vec3, Vec3); 2]| match moved(side) {
            Some(_) => motion[side].0 / SCALE,
            None => Vec3::ZERO,
        };
        let place = met.place / SCALE;
        Some(PhysicsCollision {
            angular: [0, 1].map(|side| {
                moved(side).map_or((0., 0.), |b| angular_motion(b, &met.before[side].1))
            }),
            pre_velocities: [0, 1].map(|side| velocity(side, &met.before)),
            post_velocities: [0, 1].map(|side| velocity(side, &met.after)),
            masses: [0, 1].map(|side| moved(side).map_or(0., |b| b.mass())),
            spins: [0, 1].map(|side| moved(side).map_or(Vec3::ZERO, |_| met.before[side].1)),
            colliders,
            entities: sides.map(|c| (c.user_data as usize).checked_sub(1)),
            surfaceprops: colliders.map(|c| self.collider_materials.get(&c).cloned()),
            position: place,
            origins: [0, 1].map(|side| body(side).map_or(place, |b| b.translation() / SCALE)),
            normal: met.normal,
            speed: met.speed / SCALE,
            delta_time: last.map_or(f32::MAX, |t| (met.time - t) as f32),
        })
    }
    /// Adds the impacts that `impacts` solved, in the order of time and before what Rapier met.
    pub(super) fn tell_meetings(&mut self, met: &[Meeting]) {
        let objects = |physics: &Self, met: &Meeting| {
            [met.pair.0, met.pair.1].map(|collider| physics.object(collider))
        };
        let mut told = Vec::with_capacity(met.len());
        for (index, meeting) in met.iter().enumerate() {
            let Some(mut event) = self.meeting_event(meeting) else {
                continue;
            };
            // All pieces of an object count for when it was hit last.
            let [first, second] = objects(self, meeting);
            let last = met[..index].iter().rev().find(|earlier| {
                let pair = objects(self, earlier);
                pair == [first, second] || pair == [second, first]
            });
            if let Some(last) = last {
                event.delta_time = event.delta_time.min((meeting.time - last.time) as f32);
            }
            self.touching.insert(meeting.pair);
            told.push(event);
        }
        self.collisions.splice(0..0, told.iter().cloned());
        self.resolved_collisions.splice(0..0, told);
    }
    /// This step's events with the velocities around their impact, one per pair of objects:
    /// the pieces of a hull and the brushes of a floor are one impact (see [`impact_order`]).
    /// Rapier 0.36 finds a step's contacts at its start and solves them in it.
    pub(super) fn resolve_collisions(
        &mut self,
        before: &HashMap<RigidBodyHandle, PreStep>,
        dt: f32,
    ) {
        let mut seen = HashSet::new();
        let mut resolved = Vec::new();
        for event in &self.collisions {
            let [Some(a), Some(b)] = event.colliders.map(|c| self.object(c)) else {
                continue;
            };
            if seen.contains(&(b, a)) || !seen.insert((a, b)) {
                continue;
            }
            let mut event = event.clone();
            self.resolve_event(&mut event, [a, b], before, dt);
            resolved.push(event);
        }
        self.resolved_collisions = resolved;
    }
    fn resolve_event(
        &self,
        event: &mut PhysicsCollision,
        [a, b]: [Object; 2],
        before: &HashMap<RigidBodyHandle, PreStep>,
        dt: f32,
    ) {
        let impact = self.impact([a, b], before, event.speed * SCALE, dt);
        for (side, (object, push)) in [(a, impact), (b, -impact)].into_iter().enumerate() {
            if let Some((body, velocity, spin)) = self.moving(object, before) {
                event.spins[side] = spin;
                event.pre_velocities[side] = velocity / SCALE;
                event.post_velocities[side] = (velocity + push / body.mass()) / SCALE;
            }
        }
    }
    fn object(&self, collider: ColliderHandle) -> Option<Object> {
        let collider = self.colliders.get(collider)?;
        let moves = |body: &RigidBodyHandle| self.bodies.get(*body).is_some_and(|b| b.is_dynamic());
        let still = Object::Still(collider.user_data);
        Some((collider.parent().filter(moves)).map_or(still, Object::Body))
    }
    /// A dynamic body and its velocities before the step (m/s, rad/s; it slept without an entry).
    fn moving(
        &self,
        object: Object,
        before: &HashMap<RigidBodyHandle, PreStep>,
    ) -> Option<(&RigidBody, Vec3, Vec3)> {
        let Object::Body(handle) = object else {
            return None;
        };
        let body = self.bodies.get(handle).filter(|b| b.is_dynamic())?;
        let start = before.get(&handle).copied().unwrap_or_default();
        Some((body, start.velocity, start.spin))
    }
    /// The impulse (kg m/s) the contacts of two objects gave the first one in this step.
    /// Rapier reports it along the normals only: friction is what else changed a side's
    /// velocity across them, as far as the friction of these contacts reaches. `speed` (m/s)
    /// is how fast they met: two objects cannot give each other more than that lets them,
    /// the rest held one of them against something else (the player, a box and the wall).
    fn impact(
        &self,
        objects: [Object; 2],
        before: &HashMap<RigidBodyHandle, PreStep>,
        speed: f32,
        dt: f32,
    ) -> Vec3 {
        let mut normal = Vec3::ZERO;
        let mut friction: Option<Vec3> = None;
        let (mut coefficient, mut bounce, mut yielding) = (0., 0., 0.);
        for side in 0..2 {
            let Some((body, velocity, _)) = self.moving(objects[side], before) else {
                continue;
            };
            let pushes = self.pushes(body, objects[1 - side]);
            let gravity = gravity_step(body, dt);
            let rest =
                (body.linvel() - velocity - gravity) * body.mass() - pushes.pair - pushes.others;
            let along = pushes.pair.normalize_or_zero();
            let across = rest - along * rest.dot(along);
            let sign = if side == 0 { 1. } else { -1. };
            normal = pushes.pair * sign;
            (coefficient, bounce) = (pushes.friction, pushes.restitution);
            yielding += body.mass().recip();
            // Both sides share this impact's friction; the rest is their other contacts'.
            if friction.is_none_or(|f| across.length() < f.length()) {
                friction = Some(across * sign);
            }
        }
        let met = speed + 600. * SCALE * dt;
        let most = (1. + bounce) * met / yielding.max(f32::MIN_POSITIVE);
        // The player's shadow gets a new velocity every tick, before Rapier's soft contacts
        // have stopped it on what stands on the floor: its first touch is the whole blow.
        let shadow = self.player_shadow.map(|(body, _)| Object::Body(body));
        let normal = if objects.map(Some).contains(&shadow) {
            normal.normalize_or_zero() * most
        } else {
            normal.clamp_length_max(most)
        };
        let reach = coefficient * normal.length();
        normal + friction.unwrap_or(Vec3::ZERO).clamp_length_max(reach)
    }
    /// Gives a collider's body back `share` of these velocities (units/s, rad/s).
    pub(crate) fn restore_velocity(
        &mut self,
        collider: ColliderHandle,
        (velocity, spin): (Vec3, Vec3),
        share: f32,
    ) {
        let body = self.colliders.get(collider).and_then(|c| c.parent());
        if let Some(body) = body.and_then(|b| self.bodies.get_mut(b)) {
            let velocity = body.linvel().lerp(velocity * SCALE, share);
            let spin = body.angvel().lerp(spin, share);
            body.set_linvel(velocity, true);
            body.set_angvel(spin, true);
        }
    }
    fn pushes(&self, body: &RigidBody, other: Object) -> Pushes {
        let mut pushes = Pushes::default();
        for &collider in body.colliders() {
            for pair in self.narrow.contact_pairs_with(collider) {
                // Normals point from the first collider to the second.
                let (partner, sign) = if pair.collider1 == collider {
                    (pair.collider2, -1.)
                } else {
                    (pair.collider1, 1.)
                };
                let push = pair.total_impulse() * sign;
                if self.object(partner) == Some(other) {
                    pushes.pair += push;
                    for manifold in pair.manifolds() {
                        let data = &manifold.data;
                        pushes.friction = pushes.friction.max(data.friction);
                        pushes.restitution = pushes.restitution.max(data.restitution);
                    }
                } else {
                    pushes.others += push;
                }
            }
        }
        pushes
    }
}

/// A body's angular speed (degrees per second, in its principal frame) for an angular
/// velocity `w`, and the summed |I_k w_k| over its principal axes.
fn angular_motion(body: &RigidBody, w: &Vec3) -> (f32, f32) {
    let props = body.mass_properties().local_mprops;
    let frame = body.rotation() * props.principal_inertia_local_frame;
    let local = (frame.inverse() * *w) * (180. / std::f32::consts::PI);
    let s = props.inv_principal_inertia.powf(0.5);
    let inertia = |k: f32| if k > 0. { 1. / (k * k) } else { 0. };
    let momentum = (inertia(s.x) * local.x).abs()
        + (inertia(s.y) * local.y).abs()
        + (inertia(s.z) * local.z).abs();
    (local.length(), momentum)
}

#[cfg(test)]
mod tests;
