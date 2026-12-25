//! Inputs of what holds, drives and measures physics objects: constraints (physconstraint.cpp),
//! motors, thrusters and upright keepers (phys_controller.cpp), velocity sensors
//! (PointAngularVelocitySensor.cpp).

use super::{Delivery, Scene};
use crate::object_orders::{devices::Input, Order};
use crate::physics::{constraints, convert::Convert, drives, sensors};

fn order(scene: &mut Scene, d: &Delivery, input: Input) -> bool {
    let orders = &mut scene.trains.object_orders;
    orders.push((d.id, Order::Device(input)));
    true
}

pub(super) fn constraint(scene: &mut Scene, d: &Delivery) -> bool {
    let input = match d.input {
        "break" | "constraintbroken" => constraints::Input::Break,
        "turnon" => constraints::Input::TurnOn,
        "turnoff" => constraints::Input::TurnOff,
        "setvelocity" if d.class == "phys_slideconstraint" => constraints::Input::Speed(d.value),
        _ => return false,
    };
    order(scene, d, Input::Constraint(input))
}

pub(super) fn drive(scene: &mut Scene, d: &Delivery) -> bool {
    let input = match (d.class, d.input) {
        ("phys_motor" | "phys_keepupright", "turnon") => drives::Input::On,
        ("phys_motor" | "phys_keepupright", "turnoff") => drives::Input::Off,
        ("phys_thruster" | "phys_torque", "activate") => drives::Input::On,
        ("phys_thruster" | "phys_torque", "deactivate") => drives::Input::Off,
        ("phys_motor", "setspeed")
        | ("phys_keepupright", "setangularlimit")
        | ("phys_thruster" | "phys_torque", "scale") => drives::Input::Value(d.value),
        _ => return false,
    };
    order(scene, d, Input::Drive(input))
}

/// ConvertTarget: OnConvert, then every entity its target names becomes a physics object.
pub(super) fn convert(scene: &mut Scene, d: &Delivery) -> bool {
    if d.input != "converttarget" {
        return false;
    }
    scene.fire(d.id, "OnConvert", d.pending.activator);
    let target = d.entity.get("target").unwrap_or("").trim().to_string();
    let named = super::Pending {
        target,
        ..d.pending.clone()
    };
    let input = Input::Convert(Convert::of(d.entity));
    for id in scene.targets(d.world, &named) {
        let orders = &mut scene.trains.object_orders;
        orders.push((id, Order::Device(input)));
    }
    true
}

pub(super) fn sensor(scene: &mut Scene, d: &Delivery) -> bool {
    let input = match (d.class, d.input) {
        ("point_angularvelocitysensor", "test") => sensors::Input::Test,
        ("point_angularvelocitysensor", "testwithinterval") => sensors::Input::TestWithInterval,
        ("point_velocitysensor", "enable") => sensors::Input::Enable,
        ("point_velocitysensor", "disable") => sensors::Input::Disable,
        _ => return false,
    };
    order(scene, d, Input::Sensor(input))
}
