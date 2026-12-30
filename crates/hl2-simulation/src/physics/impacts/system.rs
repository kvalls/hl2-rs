//! The objects of one step that meet something, as plain values. They fly until two of them
//! close; that impact is solved where and when it happens, with what it sets off at the other
//! contacts of its objects, and they fly on.

use super::law::Point;
use crate::physics::SCALE;
use glam::{Mat3, Quat, Vec3};

/// The step of the retail game's physics (s): a contact that closes within it belongs to an impact.
const STEP: f32 = 0.015;
/// Contacts further open than this (m) have no part in another one's impact.
const FAR: f32 = 5.5 * SCALE;
/// What closes slower than this (m/s) does not.
const CLOSES: f32 = 1e-4;
/// An impact goes through this many contacts at most, and all impacts of a step together through
/// this many: whatever closes after that is left to the next step.
const MOST: usize = 200;
const MOST_IN_ALL: usize = 1000;

/// A body that physics moves.
#[derive(Clone, Debug)]
pub struct Object {
    /// Its center of mass (m) and how far it turned since the step began.
    pub center: Vec3,
    pub turned: Quat,
    pub velocity: Vec3,
    pub spin: Vec3,
    /// Inverse mass along the axes, and inverse inertia as the step began.
    pub lightness: Vec3,
    pub ease: Mat3,
    /// Whether an impact changed its way.
    pub hit: bool,
}

/// What a contact has to do with the impacts of the step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// Not touched yet: it starts an impact when it closes.
    Open,
    /// It was hit before and has not opened since: it starts none, but takes part in others.
    Lasts,
    /// The same, hit in this step.
    Struck,
    /// The shapes pass each other here.
    Passed,
}

/// A place where two sides meet or may meet.
#[derive(Clone, Debug)]
pub struct Contact {
    /// Index of each side's object; `None` for what no impact moves.
    pub objects: [Option<usize>; 2],
    /// The place on each side as the step began: from its object's center, or in the world.
    pub arms: [Vec3; 2],
    /// How a side without an object moves (m/s).
    pub drifts: [Vec3; 2],
    /// Unit vector from the second side to the first.
    pub normal: Vec3,
    pub friction: f32,
    pub elasticity: f32,
    /// The gap (m) at which the two meet.
    pub meets: f32,
    pub state: State,
}

/// What became of a contact that closes when the shapes themselves are looked at.
pub enum Look {
    Meets,
    /// They are nearest elsewhere: the place on each side in the world, and the normal.
    Elsewhere([Vec3; 2], Vec3),
    Misses,
}

/// One impact, with all it set off.
#[derive(Clone, Debug)]
pub struct Hit {
    pub contact: usize,
    /// Seconds into the step.
    pub time: f32,
    pub place: Vec3,
    /// How fast the two closed (m/s).
    pub speed: f32,
    /// Velocity and spin of each side.
    pub before: [(Vec3, Vec3); 2],
    pub after: [(Vec3, Vec3); 2],
}

#[derive(Default)]
pub struct System {
    pub objects: Vec<Object>,
    pub contacts: Vec<Contact>,
    pub hits: Vec<Hit>,
    /// Seconds into the step.
    pub now: f32,
    /// The contacts of each object.
    of: Vec<Vec<usize>>,
    strikes: usize,
}

impl Object {
    fn place(&self, arm: Vec3, ahead: f32) -> Vec3 {
        let turned = Quat::from_scaled_axis(self.spin * ahead) * self.turned;
        self.center + self.velocity * ahead + turned * arm
    }

    fn ease_now(&self) -> Mat3 {
        let turned = Mat3::from_quat(self.turned);
        turned * self.ease * turned.transpose()
    }

    /// The velocity a place on it gains per impulse there.
    fn gives(&self, arm: Vec3) -> Mat3 {
        let cross = Mat3::from_cols(
            Vec3::new(0., arm.z, -arm.y),
            Vec3::new(-arm.z, 0., arm.x),
            Vec3::new(arm.y, -arm.x, 0.),
        );
        Mat3::from_diagonal(self.lightness) - cross * self.ease_now() * cross
    }

    fn push(&mut self, arm: Vec3, impulse: Vec3) {
        self.velocity += impulse * self.lightness;
        self.spin += self.ease_now() * arm.cross(impulse);
        self.hit = true;
    }

    fn fly(&mut self, time: f32) {
        self.center += self.velocity * time;
        self.turned = (Quat::from_scaled_axis(self.spin * time) * self.turned).normalize();
    }
}

impl System {
    /// Where a contact is on one side, `ahead` seconds from now.
    pub fn place(&self, contact: &Contact, side: usize, ahead: f32) -> Vec3 {
        let arm = contact.arms[side];
        match contact.objects[side] {
            Some(object) => self.objects[object].place(arm, ahead),
            None => arm + contact.drifts[side] * (self.now + ahead),
        }
    }

    fn gap(&self, contact: &Contact, ahead: f32) -> f32 {
        (self.place(contact, 0, ahead) - self.place(contact, 1, ahead)).dot(contact.normal)
    }

    /// From the side's center to the contact, as it has turned.
    fn arm(&self, contact: &Contact, side: usize) -> Vec3 {
        contact.objects[side].map_or(Vec3::ZERO, |object| {
            self.objects[object].turned * contact.arms[side]
        })
    }

    fn motion(&self, contact: &Contact, side: usize) -> (Vec3, Vec3) {
        contact.objects[side].map_or((contact.drifts[side], Vec3::ZERO), |object| {
            (self.objects[object].velocity, self.objects[object].spin)
        })
    }

    /// The first side's velocity against the second's, where they meet.
    fn velocity(&self, contact: &Contact) -> Vec3 {
        let [first, second] = [0, 1].map(|side| {
            let (velocity, spin) = self.motion(contact, side);
            velocity + spin.cross(self.arm(contact, side))
        });
        first - second
    }

    fn closing(&self, contact: &Contact) -> f32 {
        -self.velocity(contact).dot(contact.normal)
    }

    /// Plays a step of `length` seconds. `look` says whether the shapes meet where a contact closes.
    pub fn play(&mut self, length: f32, mut look: impl FnMut(&Self, usize) -> Look) {
        const LOOKS: u32 = 4;
        let mut looks = vec![0; self.contacts.len()];
        self.list_contacts();
        while let Some((wait, index)) = self.next(length - self.now) {
            if self.strikes >= MOST_IN_ALL {
                break;
            }
            self.fly(wait);
            looks[index] += 1;
            match look(self, index) {
                Look::Meets => self.hit(index),
                Look::Elsewhere(places, normal) if looks[index] < LOOKS => {
                    self.aim(index, places, normal);
                }
                _ => self.contacts[index].state = State::Passed,
            }
        }
        self.fly(length - self.now);
    }

    fn list_contacts(&mut self) {
        self.of = vec![Vec::new(); self.objects.len()];
        for (index, contact) in self.contacts.iter().enumerate() {
            for object in contact.objects.into_iter().flatten() {
                self.of[object].push(index);
            }
        }
    }

    fn fly(&mut self, time: f32) {
        self.objects.iter_mut().for_each(|object| object.fly(time));
        self.now += time;
    }

    fn aim(&mut self, index: usize, places: [Vec3; 2], normal: Vec3) {
        for (side, place) in places.into_iter().enumerate() {
            self.contacts[index].arms[side] = match self.contacts[index].objects[side] {
                Some(object) => {
                    let object = &self.objects[object];
                    object.turned.inverse() * (place - object.center)
                }
                None => place - self.contacts[index].drifts[side] * self.now,
            };
        }
        self.contacts[index].normal = normal;
    }

    /// How soon the next contact closes within `left` seconds, and which.
    fn next(&self, left: f32) -> Option<(f32, usize)> {
        let contacts = self.contacts.iter().enumerate();
        let open = contacts.filter(|(_, contact)| contact.state == State::Open);
        open.filter_map(|(index, contact)| Some((self.meets(contact, left)?, index)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The gap is close to straight in so short a time, so a few false positions find its end.
    fn meets(&self, contact: &Contact, left: f32) -> Option<f32> {
        let gap = |ahead| self.gap(contact, ahead) - contact.meets;
        let (mut open, mut shut) = ((0., gap(0.)), (left, gap(left)));
        if open.1 <= 0. {
            return (self.closing(contact) > CLOSES).then_some(0.);
        }
        if shut.1 > 0. {
            return None;
        }
        for _ in 0..8 {
            let at = open.0 + (shut.0 - open.0) * open.1 / (open.1 - shut.1);
            let gap = gap(at);
            *(if gap > 0. { &mut open } else { &mut shut }) = (at, gap);
            if gap.abs() < 1e-6 {
                break;
            }
        }
        Some(shut.0)
    }

    /// Solves the impact at contact `first`, then those of the other contacts of its objects
    /// that would still close, the worst one first.
    fn hit(&mut self, first: usize) {
        let contact = self.contacts[first].clone();
        let motions = |system: &Self| [0, 1].map(|side| system.motion(&contact, side));
        let (before, speed) = (motions(self), self.closing(&contact));
        let place = self.place(&contact, 1, 0.);
        let mut joined: Vec<usize> = Vec::new();
        // Each contact that is hit, and how often it was hit again.
        let mut again: Vec<(usize, u32)> = vec![(first, 0)];
        let mut next = Some(first);
        for _ in 0..MOST {
            let Some(index) = next else {
                break;
            };
            let times = match again.iter_mut().find(|(contact, _)| *contact == index) {
                Some((_, times)) => times,
                None => {
                    again.push((index, 1));
                    &mut again.last_mut().expect("just added").1
                }
            };
            self.strike(index, *times);
            *times += 1;
            for object in self.contacts[index].objects.into_iter().flatten() {
                if !joined.contains(&object) {
                    joined.push(object);
                }
            }
            next = self.worst(&joined);
        }
        self.hits.push(Hit {
            contact: first,
            time: self.now,
            place,
            speed,
            before,
            after: motions(self),
        });
    }

    /// The lasting contact of these objects that closes most.
    fn worst(&self, joined: &[usize]) -> Option<usize> {
        let contacts = joined.iter().flat_map(|object| &self.of[*object]);
        let rate = |&index: &usize| {
            let contact = &self.contacts[index];
            if !matches!(contact.state, State::Lasts | State::Struck) {
                return None;
            }
            let gap = self.gap(contact, 0.);
            let late = (gap - contact.meets).max(0.) / STEP;
            let rate = self.closing(contact) - late;
            (gap < FAR && rate > CLOSES).then_some((index, rate))
        };
        contacts
            .filter_map(rate)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    fn strike(&mut self, index: usize, again: u32) {
        self.strikes += 1;
        self.contacts[index].state = State::Struck;
        let contact = &self.contacts[index];
        let arms = [0, 1].map(|side| self.arm(contact, side));
        let gives = [0, 1].map(|side| {
            contact.objects[side]
                .map_or(Mat3::ZERO, |object| self.objects[object].gives(arms[side]))
        });
        let point = Point {
            normal: contact.normal,
            gives,
            friction: contact.friction,
            elasticity: contact.elasticity,
        };
        let impulse = point.impulse(self.velocity(contact), again);
        for (side, impulse) in [impulse, -impulse].into_iter().enumerate() {
            if let Some(object) = self.contacts[index].objects[side] {
                self.objects[object].push(arms[side], impulse);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(center: Vec3, velocity: Vec3) -> Object {
        Object {
            center,
            turned: Quat::IDENTITY,
            velocity,
            spin: Vec3::ZERO,
            lightness: Vec3::ONE,
            ease: Mat3::IDENTITY * 60.,
            hit: false,
        }
    }

    /// A place on object 0 above the floor.
    fn on_floor(arm: Vec3, elasticity: f32) -> Contact {
        Contact {
            objects: [Some(0), None],
            arms: [arm, Vec3::ZERO],
            drifts: [Vec3::ZERO; 2],
            normal: Vec3::Z,
            friction: 0.5,
            elasticity,
            meets: 0.,
            state: State::Open,
        }
    }

    #[test]
    fn a_fall_ends_and_turns_back_inside_the_step() {
        let mut system = System {
            objects: vec![object(Vec3::Z * 0.02, Vec3::NEG_Z * 4.)],
            contacts: vec![on_floor(Vec3::ZERO, 0.25)],
            ..Default::default()
        };
        system.play(0.015, |_, _| Look::Meets);
        // 5 ms down and 10 ms up again with half the speed.
        let object = &system.objects[0];
        assert!((object.velocity.z - 2.).abs() < 1e-3, "{object:?}");
        assert!((object.center.z - 0.02).abs() < 1e-4, "{object:?}");
        assert!((system.hits[0].time - 0.005).abs() < 1e-4);
        assert!((system.hits[0].speed - 4.).abs() < 1e-3);
    }

    #[test]
    fn a_box_that_lands_flat_does_not_start_to_spin() {
        let corners = [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)];
        let arms = corners.map(|(x, y)| Vec3::new(x, y, -1.) * 0.2);
        let mut system = System {
            objects: vec![object(Vec3::Z * 0.21, Vec3::NEG_Z * 3.)],
            contacts: arms.map(|arm| on_floor(arm, 0.04)).to_vec(),
            ..Default::default()
        };
        system.play(0.015, |_, _| Look::Meets);
        let object = &system.objects[0];
        assert!(object.velocity.z > 0., "{object:?}");
        assert!(object.spin.length() < 3., "{object:?}");
    }

    #[test]
    fn a_ball_hands_its_momentum_on_through_a_row() {
        let at = |x: f32| Vec3::X * x;
        let touch = |a: usize, state| Contact {
            objects: [Some(a + 1), Some(a)],
            arms: [at(-0.1), at(0.1)],
            drifts: [Vec3::ZERO; 2],
            normal: Vec3::X,
            friction: 0.,
            elasticity: 1.,
            meets: 0.,
            state,
        };
        let mut system = System {
            objects: vec![
                object(at(0.), at(2.)),
                object(at(0.21), Vec3::ZERO),
                object(at(0.41), Vec3::ZERO),
            ],
            contacts: vec![touch(0, State::Open), touch(1, State::Lasts)],
            ..Default::default()
        };
        system.play(0.015, |_, _| Look::Meets);
        let speeds = [0, 1, 2].map(|index| system.objects[index].velocity.x);
        assert!(
            speeds[0].abs() < 0.05 && speeds[1].abs() < 0.05,
            "{speeds:?}"
        );
        assert!((speeds[2] - 2.).abs() < 0.05, "{speeds:?}");
        assert_eq!(system.hits.len(), 1, "one impact with all it set off");
    }

    #[test]
    fn what_only_seems_to_close_changes_nothing() {
        for answer in [0, 1] {
            let mut system = System {
                objects: vec![object(Vec3::Z * 0.02, Vec3::new(1., 0., -4.))],
                contacts: vec![on_floor(Vec3::ZERO, 0.25)],
                ..Default::default()
            };
            system.play(0.015, |system, _| match answer {
                0 => Look::Misses,
                // Nearest to an edge that it passes.
                _ => Look::Elsewhere([system.objects[0].center, Vec3::X], Vec3::NEG_X),
            });
            assert_eq!(system.objects[0].velocity, Vec3::new(1., 0., -4.));
            assert!((system.objects[0].center.z + 0.04).abs() < 1e-4);
            assert!(system.hits.is_empty() && !system.objects[0].hit);
        }
    }

    /// The third hit of a television on a window pane in the retail game: a corner strikes, one
    /// that struck before is pressed in by it, and the first gets it back.
    #[test]
    fn a_television_on_glass_turns_as_in_the_retail_game() {
        let corners = [
            ([-0.17840, -0.19432, 0.17821], 0., State::Open),
            ([0.14326, -0.18832, -0.25637], 0.2361, State::Lasts),
            ([0.24341, -0.19349, 0.03147], 0.0328, State::Lasts),
        ];
        let contacts = corners.map(|(arm, over, state)| Contact {
            objects: [Some(0), None],
            arms: [Vec3::from(arm), Vec3::Y * (arm[1] - (0.25 + over) * SCALE)],
            normal: Vec3::Y,
            friction: 0.4,
            elasticity: 0.02,
            meets: 0.25 * SCALE,
            state,
            ..on_floor(Vec3::ZERO, 0.)
        });
        let ease = [
            3.99927, 0.00231, -0.48424, 0.00231, 2.49379, -0.00284, -0.48424, -0.00284, 2.77575,
        ];
        let mut system = System {
            objects: vec![Object {
                spin: Vec3::new(9.54902, -5.86485, 16.95831),
                lightness: Vec3::splat(1. / 15.),
                ease: Mat3::from_cols_array(&ease),
                ..object(Vec3::ZERO, Vec3::new(-0.32625, -3.32132, -2.46028))
            }],
            contacts: contacts.to_vec(),
            ..Default::default()
        };
        system.list_contacts();
        system.hit(0);
        let object = &system.objects[0];
        let velocity = Vec3::new(-0.84542, 1.09481, -1.58955);
        let spin = Vec3::new(-3.79388, -0.24576, 3.10685);
        assert!(object.velocity.distance(velocity) < 0.01, "{object:?}");
        assert!(object.spin.distance(spin) < 0.1, "{object:?}");
    }
}
