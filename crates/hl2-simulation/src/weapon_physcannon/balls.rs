//! The gravity gun's hand on a combine ball. A ball has no rigid body here: the gun finds it as a
//! sphere among the balls of the last projectile tick and leaves orders, which the ball's own tick
//! carries out (`projectiles::balls`).
use super::launch_speed;
use crate::combine_balls::{BallState, Order, Seen};
use crate::entities::Scene;
use crate::gameplay::Inventory;
use crate::grab::{GrabController, HoldView, HOLD_MAX_ERROR};
use crate::physics::{Physics, RayHit};
use crate::projectiles::balls::MASS;
use glam::{Quat, Vec3};

/// The mass OnPhysGunPickup gives a ball.
const HELD_MASS: f32 = 20.;

/// The ball with this id, when the gun may take hold of it.
pub(super) fn listed(scene: &Scene, id: usize) -> Option<&Seen> {
    scene.combine_balls.seen(id).filter(|ball| ball.solid)
}

/// The nearest ball a trace of this half width meets within `length`.
fn along(scene: &Scene, eye: Vec3, forward: Vec3, length: f32, width: f32) -> Option<(f32, usize)> {
    let loose = |b: &&Seen| b.solid && b.state != BallState::Held;
    let meets = |ball: &Seen| {
        let (to, reach) = (ball.position - eye, ball.radius + width);
        let near = to.dot(forward);
        let aside = to.length_squared() - near * near;
        let half = (reach * reach - aside).max(0.).sqrt();
        let hits = aside <= reach * reach && near + half > 0. && near - half < length;
        hits.then(|| ((near - half).max(0.), ball.entity))
    };
    let balls = scene.combine_balls.seen.iter().filter(loose);
    balls.filter_map(meets).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// What a trace of this half width meets first: a ball or what `other` found.
pub(super) fn before(
    scene: &Scene,
    (eye, forward): (Vec3, Vec3),
    (length, width): (f32, f32),
    other: Option<RayHit>,
) -> Option<RayHit> {
    let limit = other.as_ref().map_or(length, |h| eye.distance(h.position));
    let Some((distance, entity)) = along(scene, eye, forward, limit, width) else {
        return other;
    };
    Some(RayHit {
        entity,
        position: eye + forward * distance,
        normal: -forward,
        hitgroup: 0,
        bone: None,
    })
}

/// The balls among FindObjectInCone's candidates.
pub(super) fn cone_candidates(scene: &Scene) -> impl Iterator<Item = (usize, Vec3)> + '_ {
    let balls = scene.combine_balls.seen.iter();
    balls.filter(|b| b.solid).map(|b| (b.entity, b.position))
}

impl Inventory {
    /// AttachObject for a ball.
    pub(super) fn attach_ball(&mut self, scene: &mut Scene, id: usize, forward: Vec3) {
        let Some(at) = listed(scene, id).map(|ball| ball.position) else {
            return;
        };
        let grab = GrabController::attach_flyer(id, at, Quat::IDENTITY, forward, HELD_MASS);
        self.physcannon.held = Some(id);
        self.physcannon.grab = Some(grab);
        self.physcannon.holds_ball = true;
        scene.combine_balls.orders.push((id, Order::Grab));
    }
    /// The ball's side of a drop.
    pub(super) fn drop_ball(&mut self, scene: Option<&mut Scene>, id: usize) {
        self.physcannon.holds_ball = false;
        let forward = self.physcannon.aim;
        match scene {
            Some(scene) => scene.combine_balls.orders.push((id, Order::Drop(forward))),
            None => self.physcannon.dropped_ball = Some((id, forward)),
        }
    }
}

/// UpdateObject for a held ball. False lets go: it is gone, or something keeps it 12 units off.
pub(super) fn hold(
    grab: &mut GrabController,
    physics: &Physics,
    scene: &mut Scene,
    view: HoldView,
) -> bool {
    let id = grab.entity;
    let Some(&Seen {
        position, radius, ..
    }) = listed(scene, id)
    else {
        return false;
    };
    let velocity = grab.track(physics, position, Vec3::splat(radius), view, HOLD_MAX_ERROR);
    let order = velocity.map(|velocity| (id, Order::Carry(velocity)));
    scene.combine_balls.orders.extend(order);
    order.is_some()
}

/// LaunchObject: a ball is let go at its free mass.
pub(super) fn launch(scene: &mut Scene, id: usize, forward: Vec3) {
    let velocity = forward * launch_speed(MASS);
    let order = (id, Order::Launch(velocity));
    scene.combine_balls.orders.push(order);
}

/// PuntVPhysics on a ball, which takes the launch speed (ShouldPuntUseLaunchForces).
pub(super) fn punt(scene: &mut Scene, id: usize, forward: Vec3) {
    let push = Order::Punt(forward * launch_speed(MASS));
    scene.combine_balls.orders.push((id, push));
}
