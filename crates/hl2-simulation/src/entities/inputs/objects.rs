//! Inputs of what physics moves: the prop_physics classes and func_physbox.

use super::{Delivery, Scene};
use crate::object_orders::Order;
use crate::physics::motion::Hold;

pub(super) fn object(scene: &mut Scene, d: &Delivery) -> bool {
    let order = match d.input {
        "enablemotion" => Order::Start,
        "disablemotion" => Order::Stop(Hold::after_stop(d.entity)),
        "wake" => Order::Wake,
        "sleep" => Order::Sleep,
        "forcedrop" if d.class == "func_physbox" => Order::Drop,
        _ => return false,
    };
    scene.trains.object_orders.push((d.id, order));
    true
}
