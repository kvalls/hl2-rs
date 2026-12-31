//! Impacts one at a time, as the retail game's physics solves them. The contact hook takes the
//! points that close fast from Rapier's solver, which would stop them early and all together.
//! After Rapier's step their objects go through it again from where they began it: they fly until
//! two of them meet, that impact is solved, and they fly on. Contacts that rest or slide, joints
//! and gravity stay with Rapier.

use super::collisions::Meeting;
use super::pre_step::PreStep;
use super::{vehicles, Physics, WorldSideMaterials, SCALE, VPHYSICS_CONTACT_MARGIN};
use glam::{Mat3, Quat, Vec3};
use rapier3d::parry::query;
use rapier3d::prelude::{
    Collider, ColliderHandle, ColliderSet, ContactData, ContactManifold, ContactPair,
    ModifiableManifold, Pose, RigidBody, RigidBodyHandle, RigidBodySet, Shape, SolverContact,
    TrackedContact,
};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

mod law;
mod system;
#[cfg(test)]
mod tests;

use system::{Contact, Look, Object, State, System};

/// What falls gains this much (m/s) in one step.
const FALL: f32 = 600. * SCALE * 0.015;
/// A point that closes slower than this (m/s) is left to the solver: a contact that opened less
/// than `OPENS` still lasts, and from there it falls back as fast as this.
const FAST: f32 = 28. * SCALE;
/// The same for a first touch, which is an impact however slow: nobody would see a slower one.
const GENTLE: f32 = 4. * SCALE;
/// What a contact's user data says once it bore a load, until it opens.
const TOUCHED: u32 = 1;
/// The gap (m) of a resting contact, the one at which an impact happens, and the one from which
/// on a contact that was hit can be hit anew.
const RESTS: f32 = VPHYSICS_CONTACT_MARGIN * SCALE;
const MEETS: f32 = 0.5 * RESTS;
const OPENS: f32 = 2.25 * RESTS;
/// A contact is still the same one when its place moved less than this (m).
const SAME: f32 = SCALE;
/// How exactly two shapes have to meet where a contact closes (m), and in which direction.
const NEAR: f32 = 0.1 * SCALE;
const ALONG: f32 = 0.95;
/// How far around (m) the nearest places of two shapes are looked for.
const AROUND: f32 = 6. * SCALE;
/// So many objects take part in the impacts of one step; the others stand like walls.
const OBJECTS: usize = 64;

type Pair = (ColliderHandle, ColliderHandle);

/// A contact that was hit: its place on both colliders, and the normal from the second to the
/// first.
type Lasting = ([Vec3; 2], Vec3);

/// What the contact hook leaves to the pass, and what lasts from earlier impacts.
#[derive(Default)]
pub struct Impacts {
    /// The length of the step (s).
    pub(super) dt: f32,
    taken: Mutex<Vec<Pair>>,
    lasting: HashMap<Pair, Vec<Lasting>>,
}

impl Impacts {
    /// Whether the contact at `places` on its colliders was hit and has not opened since.
    fn lasts(&self, pair: Pair, places: [Vec3; 2]) -> bool {
        let contacts = self.lasting.get(&pair).into_iter().flatten();
        contacts.into_iter().any(|(old, _)| same(old, &places))
    }

    fn taken(&mut self) -> &mut Vec<Pair> {
        self.taken.get_mut().unwrap_or_else(|e| e.into_inner())
    }
}

fn same(old: &[Vec3; 2], new: &[Vec3; 2]) -> bool {
    (0..2).any(|side| old[side].distance(new[side]) < SAME)
}

/// A tracked point's place on both colliders.
fn places(manifold: &ContactManifold, point: &TrackedContact<ContactData>) -> [Vec3; 2] {
    let on = |pose: Option<&Pose>, place| pose.map_or(place, |pose| *pose * place);
    [
        on(manifold.subshape_pos1(), point.local_p1),
        on(manifold.subshape_pos2(), point.local_p2),
    ]
}

/// The body that physics moves with this collider.
fn moved<'a>(
    bodies: &'a RigidBodySet,
    collider: &Collider,
) -> Option<(RigidBodyHandle, &'a RigidBody)> {
    let handle = collider.parent()?;
    let body = bodies.get(handle).filter(|body| body.is_dynamic())?;
    Some((handle, body))
}

/// Where a body gets to in `time` seconds (or was, when negative) as it moves now.
fn flown(body: &RigidBody, time: f32) -> Pose {
    let rotation = (Quat::from_scaled_axis(body.angvel() * time) * *body.rotation()).normalize();
    let center = body.center_of_mass() + body.linvel() * time;
    Pose::from_parts(center - rotation * body.local_center_of_mass(), rotation)
}

impl WorldSideMaterials {
    /// Whether the impacts of this pair are solved here: what physics moves, against something
    /// still or another such object. The player's shadow, vehicles, ragdolls and what a
    /// constraint holds stay with Rapier: an impact on those has to know their joints.
    fn strikes(&self, bodies: &RigidBodySet, colliders: &ColliderSet, pair: Pair) -> bool {
        let mut any = false;
        [pair.0, pair.1].into_iter().all(|handle| {
            let Some(collider) = colliders.get(handle) else {
                return false;
            };
            let Some((body, _)) = moved(bodies, collider) else {
                return true;
            };
            any = true;
            collider.contact_skin() > 0.
                && !vehicles::is_vehicle(collider)
                && !self.ragdoll_bodies.contains_key(&body)
                && !self.held.contains(&body)
        }) && any
    }

    /// Takes the points that close fast from Rapier's solver. What was hit already and has not
    /// opened since, or bears a load, stays there.
    pub(super) fn take_impacts(
        &self,
        (bodies, colliders): (&RigidBodySet, &ColliderSet),
        (handles, pair): ([Option<RigidBodyHandle>; 2], Pair),
        manifold: &mut ModifiableManifold,
    ) {
        let sides = handles.map(|body| body.and_then(|body| bodies.get(body)));
        let velocity = |side: usize, place| {
            let body: Option<&RigidBody> = sides[side];
            body.map_or(Vec3::ZERO, |body| body.velocity_at_point(place))
        };
        let (normal, dt) = (*manifold.normal, self.impacts.dt);
        let near = |contact: &SolverContact| contact.dist + RESTS < OPENS;
        let mut points = manifold.manifold.points.iter();
        if points.any(|point| point.data.impulse > 0.) {
            *manifold.user_data = TOUCHED;
        } else if !manifold.solver_contacts.iter().any(near) {
            *manifold.user_data = 0;
        }
        let touched = *manifold.user_data == TOUCHED;
        let least = if touched { FAST } else { GENTLE };
        let fast = |contact: &SolverContact| {
            let closing = velocity(0, contact.anchor1) - velocity(1, contact.anchor2);
            let closing = closing.dot(normal);
            closing > least && contact.dist < (closing + FALL) * dt
        };
        if !manifold.solver_contacts.iter().any(fast) || !self.strikes(bodies, colliders, pair) {
            return;
        }
        let tracked = manifold.manifold;
        let before = manifold.solver_contacts.len();
        manifold.solver_contacts.retain(|contact| {
            let point = &tracked.points[contact.contact_indices()[0] as usize];
            let bears = point.data.impulse > 0. && near(contact);
            !fast(contact) || bears || self.impacts.lasts(pair, places(tracked, point))
        });
        if manifold.solver_contacts.len() < before {
            let mut taken = self.impacts.taken.lock().unwrap_or_else(|e| e.into_inner());
            taken.push(pair);
        }
    }
}

/// Where the objects and contacts of a system come from.
#[derive(Default)]
struct Cast {
    /// Each object's body and its pose as the step began.
    bodies: Vec<(RigidBodyHandle, Pose)>,
    /// The colliders of each pair in the system.
    pairs: Vec<Pair>,
}

impl Cast {
    /// Where an object's body is at this moment of the step.
    fn pose(&self, system: &System, index: usize, body: &RigidBody) -> Pose {
        let object = &system.objects[index];
        let rotation = (object.turned * self.bodies[index].1.rotation).normalize();
        Pose::from_parts(
            object.center - rotation * body.local_center_of_mass(),
            rotation,
        )
    }
}

/// Sets up the system of a step's impacts and says how the shapes in it meet.
struct Stage<'a> {
    physics: &'a Physics,
    before: &'a HashMap<RigidBodyHandle, PreStep>,
    dt: f32,
    cast: Cast,
    known: HashMap<RigidBodyHandle, usize>,
    seen: HashSet<Pair>,
}

impl<'a> Stage<'a> {
    /// Plays the step for the objects of these pairs and whatever lies against them.
    fn play(mut self, taken: &[Pair]) -> (Cast, System) {
        let (physics, mut system) = (self.physics, System::default());
        for collider in taken.iter().flat_map(|pair| [pair.0, pair.1]) {
            let collider = physics.colliders.get(collider);
            if let Some((body, _)) = collider.and_then(|c| moved(&physics.bodies, c)) {
                self.object(&mut system, body);
            }
        }
        let mut next = 0;
        while let Some(&(body, _)) = self.cast.bodies.get(next) {
            for &collider in physics.bodies[body].colliders() {
                for pair in physics.narrow.contact_pairs_with(collider) {
                    if self.seen.insert((pair.collider1, pair.collider2)) {
                        self.add_contacts(&mut system, pair);
                    }
                }
            }
            next += 1;
        }
        system.play(self.dt, |system, contact| self.look(system, contact));
        (self.cast, system)
    }

    /// Where a body was as the step began; one that slept then has no record.
    fn start(&self, handle: RigidBodyHandle, body: &RigidBody) -> Pose {
        self.before.get(&handle).map_or_else(
            || flown(body, -self.dt),
            |start| {
                let center = start.rotation * body.local_center_of_mass();
                Pose::from_parts(start.center - center, start.rotation)
            },
        )
    }

    fn object(&mut self, system: &mut System, handle: RigidBodyHandle) -> Option<usize> {
        if let Some(&index) = self.known.get(&handle) {
            return Some(index);
        }
        let index = self.cast.bodies.len();
        if index >= OBJECTS {
            return None;
        }
        let body = &self.physics.bodies[handle];
        let start = self.start(handle, body);
        let props = body.mass_properties();
        let ease = props.effective_world_inv_inertia;
        let ease = Mat3::from_cols(ease * Vec3::X, ease * Vec3::Y, ease * Vec3::Z);
        let back = Mat3::from_quat(start.rotation * body.rotation().inverse());
        system.objects.push(Object {
            center: start * body.local_center_of_mass(),
            turned: Quat::IDENTITY,
            velocity: body.linvel(),
            spin: body.angvel(),
            lightness: props.effective_inv_mass,
            ease: back * ease * back.transpose(),
            hit: false,
        });
        self.cast.bodies.push((handle, start));
        self.known.insert(handle, index);
        Some(index)
    }

    /// A collider's object, its pose as the step began, and its body when that is no object.
    fn side(
        &mut self,
        system: &mut System,
        collider: &Collider,
    ) -> (Option<usize>, Pose, Option<&'a RigidBody>) {
        let bodies = &self.physics.bodies;
        let Some((handle, body)) = collider.parent().and_then(|b| Some((b, bodies.get(b)?))) else {
            return (None, *collider.position(), None);
        };
        let object = match body.is_dynamic() {
            true => self.object(system, handle),
            false => None,
        };
        let start = self.start(handle, body);
        let local = collider.position_wrt_parent();
        let pose = local.map_or(start, |local| start * *local);
        (object, pose, object.is_none().then_some(body))
    }

    fn add_contacts(&mut self, system: &mut System, contact: &ContactPair) {
        let (physics, pair) = (self.physics, (contact.collider1, contact.collider2));
        let (Some(first), Some(second)) =
            (physics.colliders.get(pair.0), physics.colliders.get(pair.1))
        else {
            return;
        };
        // Ragdolls push nothing.
        let materials = &physics.world_sides;
        let ragdolls = &materials.ragdoll_bodies;
        let ragdoll = |c: &Collider| c.parent().is_some_and(|body| ragdolls.contains_key(&body));
        let manifolds = contact.solver_manifolds();
        if ragdoll(first) || ragdoll(second) || manifolds.iter().all(|m| m.points.is_empty()) {
            return;
        }
        let strikes = materials.strikes(&physics.bodies, &physics.colliders, pair);
        let sides = [self.side(system, first), self.side(system, second)];
        system.ready.push(0.);
        self.cast.pairs.push(pair);
        for manifold in manifolds {
            let normal = -manifold.data.normal;
            for point in &manifold.points {
                let local = places(manifold, point);
                let at = [0, 1].map(|side| sides[side].1 * local[side]);
                let gap = (at[0] - at[1]).dot(normal);
                let bears = point.data.impulse > 0. && gap < OPENS;
                let lasts = !strikes || bears || materials.impacts.lasts(pair, local);
                system.contacts.push(Contact {
                    objects: sides.map(|side| side.0),
                    arms: [0, 1].map(|side| match sides[side].0 {
                        Some(object) => at[side] - system.objects[object].center,
                        None => at[side],
                    }),
                    drifts: [0, 1].map(|side| {
                        let body = sides[side].2;
                        body.map_or(Vec3::ZERO, |body| body.velocity_at_point(at[side]))
                    }),
                    normal,
                    friction: manifold.data.friction,
                    elasticity: manifold.data.restitution,
                    meets: MEETS,
                    pair: system.ready.len() - 1,
                    state: if lasts { State::Lasts } else { State::Open },
                });
            }
        }
    }

    /// Where a collider is at this moment of the step.
    fn pose(&self, system: &System, handle: ColliderHandle) -> Pose {
        let collider = &self.physics.colliders[handle];
        let Some(handle) = collider.parent() else {
            return *collider.position();
        };
        let body = &self.physics.bodies[handle];
        let pose = match self.known.get(&handle) {
            Some(&index) => self.cast.pose(system, index, body),
            None => flown(body, system.now - self.dt),
        };
        let local = collider.position_wrt_parent();
        local.map_or(pose, |local| pose * *local)
    }

    /// A contact's normal is from the start of the step: do its shapes meet there now?
    fn look(&self, system: &System, index: usize) -> Look {
        let contact = &system.contacts[index];
        let pair = self.cast.pairs[contact.pair];
        let poses = [pair.0, pair.1].map(|c| self.pose(system, c));
        let shapes = [pair.0, pair.1].map(|c| self.physics.colliders[c].shape());
        let Some((places, normal, gap)) = nearest(shapes, poses) else {
            return Look::Misses;
        };
        let here = contact.state != State::Roams && normal.dot(contact.normal) > ALONG;
        if here && gap <= contact.meets + NEAR {
            Look::Meets
        } else {
            Look::Elsewhere(places, normal)
        }
    }
}

/// Where two shapes are nearest: the place on each, the normal from the second to the first and
/// the gap. The library can end in the middle of a face that leans a little, so the outermost
/// point of each shape is tried too.
fn nearest(shapes: [&dyn Shape; 2], poses: [Pose; 2]) -> Option<([Vec3; 2], Vec3, f32)> {
    let near = query::contact(&poses[0], shapes[0], &poses[1], shapes[1], AROUND);
    let near = near.ok()??;
    let normal = -near.normal1;
    let mut best = ([near.point1, near.point2], near.dist);
    for (side, towards) in [(0, -normal), (1, normal)] {
        let Some(shape) = shapes[side].as_support_map() else {
            continue;
        };
        let tip = shape.support_point(&poses[side], towards);
        let foot = shapes[1 - side]
            .project_point(&poses[1 - side], tip, true)
            .point;
        let gap = tip.distance(foot);
        if gap < best.1 {
            best = (if side == 0 { [tip, foot] } else { [foot, tip] }, gap);
        }
    }
    Some((best.0, normal, best.1))
}

impl Physics {
    /// Plays this step again for the objects of the points that the hook took, moves them to
    /// where that takes them, and adds what happened to the step's collisions.
    pub(super) fn strike(&mut self, before: &HashMap<RigidBodyHandle, PreStep>, dt: f32) {
        let mut taken = std::mem::take(self.world_sides.impacts.taken());
        if !taken.is_empty() {
            let order = |c: ColliderHandle| c.into_raw_parts();
            taken.sort_unstable_by_key(|pair| (order(pair.0), order(pair.1)));
            let stage = Stage {
                physics: self,
                before,
                dt,
                cast: Cast::default(),
                known: HashMap::new(),
                seen: HashSet::new(),
            };
            let (cast, system) = stage.play(&taken);
            self.place_objects(&cast, &system);
            self.tell_impacts(&cast, &system, dt);
            self.keep_contacts(&cast, &system);
            taken.clear();
        }
        // The list keeps its memory.
        *self.world_sides.impacts.taken() = taken;
        self.drop_opened();
    }

    fn place_objects(&mut self, cast: &Cast, system: &System) {
        // The player's shadow follows the player.
        let shadow = self.player_shadow.map(|(body, _)| body);
        let mut placed = Vec::new();
        for (index, object) in system.objects.iter().enumerate() {
            let handle = cast.bodies[index].0;
            if !object.hit || Some(handle) == shadow {
                continue;
            }
            let pose = cast.pose(system, index, &self.bodies[handle]);
            let body = &mut self.bodies[handle];
            body.set_position(pose, true);
            body.set_linvel(object.velocity, true);
            body.set_angvel(object.spin, true);
            placed.extend_from_slice(body.colliders());
        }
        if !placed.is_empty() {
            self.bodies
                .propagate_modified_body_positions_to_colliders(&mut self.colliders);
            self.set_query_bounds(&placed);
        }
    }

    fn tell_impacts(&mut self, cast: &Cast, system: &System, dt: f32) {
        let start = self.time - f64::from(dt);
        let met = system.hits.iter().map(|hit| Meeting {
            pair: cast.pairs[system.contacts[hit.contact].pair],
            place: hit.place,
            normal: -system.contacts[hit.contact].normal,
            speed: hit.speed,
            time: start + f64::from(hit.time),
            before: hit.before,
            after: hit.after,
        });
        self.tell_meetings(&met.collect::<Vec<_>>());
    }

    /// Remembers the contacts that were hit, as places on their colliders.
    fn keep_contacts(&mut self, cast: &Cast, system: &System) {
        for contact in &system.contacts {
            if contact.state != State::Struck {
                continue;
            }
            let pair = cast.pairs[contact.pair];
            let on = |side: usize, collider: ColliderHandle| {
                let place = system.place(contact, side, 0.);
                (self.colliders[collider].position()).inverse_transform_point(place)
            };
            let places = [on(0, pair.0), on(1, pair.1)];
            let lasting = self.world_sides.impacts.lasting.entry(pair).or_default();
            lasting.retain(|(old, _)| !same(old, &places));
            lasting.push((places, contact.normal));
        }
    }

    /// Forgets the contacts that have opened, so that they can strike again.
    fn drop_opened(&mut self) {
        let colliders = &self.colliders;
        self.world_sides.impacts.lasting.retain(|pair, contacts| {
            let (Some(first), Some(second)) = (colliders.get(pair.0), colliders.get(pair.1)) else {
                return false;
            };
            contacts.retain(|(places, normal)| {
                let apart = first.position() * places[0] - second.position() * places[1];
                apart.dot(*normal) < OPENS
            });
            !contacts.is_empty()
        });
    }
}
