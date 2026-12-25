//! Inputs of what holds and drives physics objects: the map's constraints.

use super::{Delivery, Scene};
use crate::object_orders::Order;
use crate::physics::constraints::Input;

/// Break, ConstraintBroken, TurnOn, TurnOff (physconstraint.cpp CPhysConstraint).
pub(super) fn constraint(scene: &mut Scene, d: &Delivery) -> bool {
    let input = match d.input {
        "break" | "constraintbroken" => Input::Break,
        "turnon" => Input::TurnOn,
        "turnoff" => Input::TurnOff,
        _ => return false,
    };
    let orders = &mut scene.trains.object_orders;
    orders.push((d.id, Order::Constraint(input)));
    true
}
