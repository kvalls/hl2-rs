//! Cars that NPCs drive (`prop_vehicle_apc`; SDK server/vehicle_base.cpp, hl2/vehicle_apc.cpp).
//! `wheels` moves their bodies, `driver` holds the wheel and `engine_sounds` is what one hears;
//! here they come together, from what the map, the script and the model say.

use super::{
    driver::{self, Driver, Hands, Passing, Pedal, Ride},
    engine_sounds::{EngineSound, Heard},
    wheels::{Car, Controls, TireFriction, Wheel},
    Parts, INCHES_PER_MILE_PER_HOUR,
};
use crate::{
    apc::{self, GunAim},
    entities::Scene,
    physics::Physics,
    sounds::{entity_emitter, SoundRequest},
};
use anyhow::{ensure, Result};
use glam::{Quat, Vec3};
use modkit_core::{animation::Rig, World};
use serde::Serialize;
use source_assets::{
    vehicle_script::{VehicleBody, VehicleScript},
    vpk::Vfs,
};
use std::collections::BTreeMap;

/// Its wheels' attachments, and the pose parameters of their heights and turns.
const WHEELS: [&str; 4] = ["wheel_fl", "wheel_fr", "wheel_rl", "wheel_rr"];
const HEIGHTS: [&str; 4] = [
    "vehicle_wheel_fl_height",
    "vehicle_wheel_fr_height",
    "vehicle_wheel_rl_height",
    "vehicle_wheel_rr_height",
];
const SPINS: [&str; 4] = [
    "vehicle_wheel_fl_spin",
    "vehicle_wheel_fr_spin",
    "vehicle_wheel_rl_spin",
    "vehicle_wheel_rr_spin",
];
const STEER: &str = "vehicle_steer";
/// Its sequence at rest.
const REST: &str = "idle";
/// How far the steering shows the wheels' angle of this tick (STEER_DAMPING).
const STEER_FOLLOWS: f32 = 0.2;
/// The friction of a tire whose material has no surfaceprop.
const DEFAULT_FRICTION: f32 = 0.8;
/// CheckForTeleport puts it down from this high.
const DROP: f32 = 8.;

/// What its model shows, by its pose parameters.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarLooks {
    /// Each wheel's height, 0 at rest to 1 hanging, and its turn in degrees.
    pub wheels: [(f32, f32); 4],
    /// -1 left to 1 right.
    pub steer: f32,
    pub gun: GunAim,
}

impl CarLooks {
    pub fn apply(&self, rig: &Rig, params: &mut [f32]) {
        for (name, value) in self.values() {
            rig.set_pose(params, name, value);
        }
    }

    pub fn values(&self) -> impl Iterator<Item = (&'static str, f32)> + '_ {
        let heights = HEIGHTS.into_iter().zip(self.wheels.iter().map(|w| w.0));
        let spins = SPINS.into_iter().zip(self.wheels.iter().map(|w| w.1));
        let rest = [
            (STEER, self.steer),
            (apc::YAW, self.gun.yaw),
            (apc::PITCH, self.gun.pitch),
        ];
        heights.chain(spins).chain(rest)
    }
}

/// One car.
#[derive(Clone)]
pub struct Driven {
    script: VehicleScript,
    wheels: Vec<Wheel>,
    /// How far each wheel hangs below its resting height without a load.
    drops: [f32; 4],
    frictions: Vec<TireFriction>,
    /// Since its body exists.
    car: Option<Car>,
    /// HandBrakeOn. A driver's own feet count instead of it.
    handbrake: bool,
    /// TurnOff.
    locked: bool,
    pub driver: Option<usize>,
    hands: Hands,
    looks: CarLooks,
    noise: EngineSound,
}

/// Each wheel with its spring unloaded, and how far that is below its height at rest
/// (CalcWheelData). It can go up as far as it hangs down.
fn read_wheels(rig: &Rig) -> Result<(Vec<Wheel>, [f32; 4])> {
    let at = |height: f32| -> Result<[Vec3; 4]> {
        let mut params = rig.default_pose_values();
        for name in HEIGHTS {
            rig.set_pose(&mut params, name, height);
        }
        let mut pose = rig.local_pose_of(REST, 0., &params, None);
        (rig.accumulate_autoplay(&mut pose, 0., &params)).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let bones = rig.local_matrices(&pose);
        let mut points = [Vec3::ZERO; 4];
        for (point, name) in points.iter_mut().zip(WHEELS) {
            *point = super::attachment_at(rig, &bones, name)?;
        }
        Ok(points)
    };
    let (rest, hanging) = (at(0.)?, at(1.)?);
    let drops = std::array::from_fn(|i| match rest[i].z - hanging[i].z {
        drop if drop > 0. => drop,
        _ => 1.,
    });
    let wheels = rest.iter().zip(drops);
    let wheels = wheels.map(|(rest, drop)| Wheel::new(*rest - Vec3::Z * drop, drop * 2.));
    Ok((wheels.collect(), drops))
}

impl Driven {
    fn load(world: &World, id: usize, vfs: &Vfs) -> Result<Self> {
        let Parts { script, rig, .. } = Parts::read(world, id, vfs)?;
        let (wheels, drops) = read_wheels(rig)?;
        let axles = &script.params.axles;
        ensure!(
            axles.len() * script.params.wheels_per_axle == wheels.len(),
            "not four wheels"
        );
        let friction = |name: &str| world.surface_materials.get(name).map(|m| m.friction);
        let tires = |axle: &source_assets::vehicle_script::VehicleAxle| {
            let wheel = &axle.wheel;
            let normal = friction(&wheel.material).unwrap_or(DEFAULT_FRICTION);
            let other = |name: &str| friction(name).unwrap_or(normal);
            TireFriction([
                normal,
                other(&wheel.brake_material),
                other(&wheel.skid_material),
            ])
        };
        Ok(Self {
            frictions: axles.iter().map(tires).collect(),
            script,
            wheels,
            drops,
            car: None,
            handbrake: true,
            locked: false,
            driver: None,
            hands: Hands::default(),
            looks: CarLooks::default(),
            noise: EngineSound::default(),
        })
    }

    /// Its body gets the script's mass and its wheels.
    fn set_up(&self, id: usize, physics: &mut Physics) -> Option<Car> {
        let params = &self.script.params;
        let own = match params.body.mass {
            mass if mass > 0. => mass,
            _ => physics.entity_mass(id)?,
        };
        let body = VehicleBody {
            mass: own,
            ..params.body.clone()
        };
        if !physics.set_up_vehicle(id, &body, 0.) {
            return None;
        }
        let weight = |wheel: usize| {
            params.axles[wheel / params.wheels_per_axle.max(1)]
                .wheel
                .mass
        };
        let wheels = self.wheels.iter().enumerate();
        physics.add_wheels(id, wheels.map(|(index, w)| (w.anchor, weight(index))));
        Some(Car::new(
            physics.entity_body(id)?,
            params.clone(),
            own,
            self.wheels.clone(),
            self.frictions.clone(),
        ))
    }

    /// NPC_DriveVehicle: what its driver does; without one its own handbrake holds it.
    fn controls(&self) -> Controls {
        let driven = self.driver.is_some();
        let pedal = if driven {
            self.hands.pedal
        } else {
            Pedal::None
        };
        Controls {
            throttle: match pedal {
                Pedal::Forward => 1.,
                Pedal::Reverse => -1.,
                Pedal::None | Pedal::Brake => 0.,
            },
            steering: if driven { self.hands.steering } else { 0. },
            handbrake: match driven {
                true => pedal == Pedal::Brake || self.locked,
                false => self.handbrake,
            },
            ..Controls::default()
        }
    }

    /// How its driver feels it.
    fn ride(&self, id: usize, physics: &Physics) -> Option<Ride> {
        let (motion, _) = physics.vehicle_motion(id)?;
        let params = &self.script.params;
        Some(Ride {
            center: physics.bounds_center(physics.entity_body(id)?)?,
            rotation: motion.rotation,
            velocity: motion.velocity,
            top_speed: params.engine.max_speed * INCHES_PER_MILE_PER_HOUR,
            steering: params.steering.degrees_slow,
        })
    }

    /// CheckForTeleport.
    fn jump(id: usize, physics: &mut Physics, to: Vec3, rotation: Quat) {
        let Some((motion, _)) = physics.vehicle_motion(id) else {
            return;
        };
        let bounds = physics
            .entity_body(id)
            .and_then(|b| physics.bounds_center(b));
        let middle = motion.rotation.inverse() * (bounds.unwrap_or(motion.origin) - motion.origin);
        let height = physics.entity_extents(id).map_or(0., |size| size.z);
        let there = super::airboat::Motion {
            origin: to - middle + Vec3::Z * (height * 0.5 + DROP),
            rotation,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            ..motion
        };
        physics.place_vehicle(id, &there);
    }

    /// One tick of its body, its looks and its engine. A car at rest sleeps until somebody
    /// gives gas.
    fn step(
        &mut self,
        id: usize,
        physics: &mut Physics,
        (time, dt): (f64, f32),
        out: &mut Vec<SoundRequest>,
    ) {
        let runs = self.driver.is_some() && !self.locked;
        if !runs {
            self.noise.stop(id, &self.script.sounds, out);
        }
        if self.car.is_none() {
            self.car = self.set_up(id, physics);
        }
        let controls = self.controls();
        let gas = runs && controls.throttle != 0.;
        let Some((_, asleep)) = physics.vehicle_motion(id) else {
            return;
        };
        let Some(car) = &mut self.car else { return };
        if gas || !asleep {
            car.engine_disabled = self.locked;
            car.update(physics, &controls, dt, gas);
            let steering = &self.script.params.steering;
            let turned = car.operating.steering_angle / steering.degrees_slow.max(1.);
            self.looks.steer += (turned - self.looks.steer) * STEER_FOLLOWS;
            for (i, wheel) in car.wheels.iter().enumerate().take(4) {
                self.looks.wheels[i] = (1. - wheel.lift / self.drops[i], wheel.spin);
            }
        }
        if runs {
            let speed = car.operating.speed;
            let mph = (speed.abs() / INCHES_PER_MILE_PER_HOUR).floor();
            let top = self.script.params.engine.max_speed.max(1.);
            let heard = Heard {
                time,
                dt,
                throttle: controls.throttle != 0.,
                reverse: controls.throttle < 0.,
                share: (mph / top).min(1.),
                speed,
                skid: car.operating.skid_speed,
            };
            self.noise.update(id, &self.script.sounds, heard, out);
        }
    }
}

/// A car with a driver, for a replay's samples.
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub entity: usize,
    pub driver: usize,
    pub origin: [f32; 3],
    /// Along the car, inches per second.
    pub speed: f32,
    pub hands: Hands,
    /// Each wheel's height, and whether it stands on something.
    pub wheels: Vec<(f32, bool)>,
}

/// The cars of the map and who drives them.
#[derive(Default)]
pub struct Cars {
    all: BTreeMap<usize, Driven>,
    drivers: BTreeMap<usize, Driver>,
    /// What the map told drivers since the last tick: (driver, input, parameter).
    orders: Vec<(usize, String, String)>,
    /// How many of the world's entities it has looked at for drivers: more come at runtime.
    known: usize,
    /// Drivers without a seat yet: a point_template may still bring them into the world.
    waiting: Vec<usize>,
}

impl Cars {
    pub fn get(&self, id: usize) -> Option<&Driven> {
        self.all.get(&id)
    }

    /// A template's or a maker's copy.
    pub(super) fn copy(&mut self, source: usize, id: usize) -> bool {
        let car = self.all.get(&source).cloned();
        let known = car.is_some();
        self.all.extend(car.map(|car| {
            let driver = None;
            let car = Driven {
                car: None,
                driver,
                ..car
            };
            (id, car)
        }));
        known
    }

    /// Who sits in a car.
    pub fn driver_of(&self, car: usize) -> Option<usize> {
        self.all.get(&car)?.driver
    }

    /// An enemy wakes a driver who waits (NPC_STATE_COMBAT).
    pub fn rouse(&mut self, driver: usize) {
        if let Some(driver) = self.drivers.get_mut(&driver) {
            driver.awake = true;
        }
    }

    #[cfg(test)]
    pub fn is_awake(&self, driver: usize) -> bool {
        self.drivers.get(&driver).is_some_and(|driver| driver.awake)
    }

    pub fn turn_gun(&mut self, car: usize, aim: GunAim) {
        if let Some(car) = self.all.get_mut(&car) {
            car.looks.gun = aim;
        }
    }

    /// Every sound of their scripts and weapons, for the host to prepare.
    pub fn sound_names(&self) -> impl Iterator<Item = &str> {
        self.all.values().flat_map(|car| {
            let sounds = &car.script.sounds;
            let states = sounds.states.values().map(|s| s.sound.as_str());
            let crashes = sounds.crashes.iter().map(|c| c.sound.as_str());
            let others = sounds.others.values().map(String::as_str);
            let own = apc::SOUNDS.iter().copied();
            let all = states.chain(crashes).chain(others).chain(own);
            all.filter(|name| !name.is_empty())
        })
    }

    /// The cars with somebody at the wheel.
    pub fn reports(&self, physics: &Physics) -> Vec<Report> {
        let driven = self.all.iter().filter_map(|(id, car)| {
            let (motion, _) = physics.vehicle_motion(*id)?;
            let wheels = car.car.iter().flat_map(|c| &c.wheels);
            Some(Report {
                entity: *id,
                driver: car.driver?,
                origin: motion.origin.to_array(),
                speed: motion.speed(),
                hands: car.hands,
                wheels: (wheels.zip(car.looks.wheels))
                    .map(|(wheel, (height, _))| (height, wheel.contact.is_some()))
                    .collect(),
            })
        });
        driven.collect()
    }
}

impl Scene {
    /// Reads the script and model of a car; one whose script does not load stays without
    /// wheels, as `CPropVehicle::Spawn` removes it.
    pub(super) fn load_car(&mut self, world: &World, id: usize, vfs: &Vfs) -> Result<()> {
        let car = Driven::load(world, id, vfs)?;
        self.parts.cars.insert(id, car.looks);
        self.vehicles.cars.all.insert(id, car);
        Ok(())
    }

    /// CPropAPC::Use: it is locked. False for anything else.
    pub(crate) fn try_car(&mut self, id: usize) -> bool {
        let known = self.vehicles.cars.all.contains_key(&id);
        if known {
            self.sounds.push(SoundRequest {
                emitter: Some(entity_emitter(id)),
                origin: Some(self.states[id].origin),
                ..apc::LOCKED.into()
            });
        }
        known
    }

    /// One tick of every car and its driver.
    pub(super) fn drive_cars(&mut self, world: &World, physics: &mut Physics, dt: f32) {
        let mut cars = std::mem::take(&mut self.vehicles.cars);
        self.seat_drivers(world, &mut cars);
        let orders = std::mem::take(&mut cars.orders);
        for (id, input, parameter) in &orders {
            if let Some(driver) = cars.drivers.get_mut(id) {
                driver.input(world, input, parameter);
            }
        }
        let Cars { all, drivers, .. } = &mut cars;
        drivers.retain(|&id, driver| {
            let stays = self.let_drive(world, physics, all, (id, driver));
            if let Some(car) = all.get_mut(&driver.vehicle).filter(|_| !stays) {
                car.driver = None;
            }
            stays
        });
        let mut heard = Vec::new();
        for (&id, car) in all.iter_mut() {
            if !self.states[id].collides() {
                car.noise.stop(id, &car.script.sounds, &mut heard);
                continue;
            }
            car.step(id, physics, (self.time, dt), &mut heard);
            let origin = Some(self.states[id].origin);
            let placed = heard.drain(..).map(|r| SoundRequest { origin, ..r });
            self.sounds.extend(placed);
            if self.parts.cars.get(&id) != Some(&car.looks) {
                self.parts.cars.insert(id, car.looks);
            }
        }
        self.sounds.append(&mut heard);
        self.vehicles.cars = cars;
    }

    /// New drivers take their cars. One without a car leaves the world
    /// (CNPC_VehicleDriver::Activate).
    fn seat_drivers(&mut self, world: &World, cars: &mut Cars) {
        let new = world.entities.iter().enumerate().skip(cars.known);
        let new = new.filter(|(_, e)| driver::CLASSES.contains(&e.class()));
        cars.waiting.extend(new.map(|(id, _)| id));
        cars.known = world.entities.len();
        let Cars {
            all,
            drivers,
            waiting,
            ..
        } = cars;
        waiting.retain(|&id| {
            if self.states[id].killed {
                return true;
            }
            let entity = &world.entities[id];
            let name = entity.get("vehicle").unwrap_or_default();
            let vehicle = all.iter_mut().find(|(car, _)| {
                world.entities[**car].is_named(name) && !self.states[**car].killed
            });
            if let Some((&vehicle, car)) = vehicle {
                car.driver = Some(id);
                drivers.insert(id, Driver::new(world, entity, vehicle));
            } else {
                let state = &mut self.states[id];
                (state.killed, state.visible) = (true, false);
            }
            false
        });
    }

    /// A driver's tick; false once he or his car is gone.
    fn let_drive(
        &mut self,
        world: &World,
        physics: &mut Physics,
        cars: &mut BTreeMap<usize, Driven>,
        (id, driver): (usize, &mut Driver),
    ) -> bool {
        if self.states[driver.vehicle].killed {
            // PrescheduleThink takes him along.
            let state = &mut self.states[id];
            (state.killed, state.visible) = (true, false);
        }
        if self.states[id].killed {
            return false;
        }
        if self.time + 1e-6 < driver.next_think {
            return true;
        }
        let car = cars.get_mut(&driver.vehicle);
        let Some((car, ride)) = car.and_then(|car| {
            let ride = car.ride(driver.vehicle, physics)?;
            Some((car, ride))
        }) else {
            return true;
        };
        let state = &mut self.states[id];
        (state.origin, state.rotation) = (ride.center, ride.rotation);
        for passing in driver.think(world, &ride, self.time) {
            match passing {
                Passing::Corner(corner) => self.fire(corner, "OnPass", id),
                Passing::Jump { to, rotation } => {
                    Driven::jump(driver.vehicle, physics, to, rotation);
                }
            }
        }
        car.hands = driver.hands;
        true
    }

    /// The inputs of a car; false for any other.
    pub(crate) fn car_input(
        &mut self,
        world: &World,
        id: usize,
        (input, parameter): (&str, &str),
    ) -> bool {
        let Some(car) = self.vehicles.cars.all.get_mut(&id) else {
            return false;
        };
        match input {
            "destroy" => return self.parts.apcs.destroy(id, self.time),
            "firemissileat" => {
                let target = crate::entities::named(world, parameter);
                if let Some(apc) = self.parts.apcs.cars.get_mut(&id) {
                    apc.next_target = target.or(apc.next_target);
                }
            }
            "handbrakeon" => car.handbrake = true,
            "handbrakeoff" => car.handbrake = false,
            "turnon" => car.locked = false,
            "turnoff" => car.locked = true,
            _ => return false,
        }
        true
    }

    /// The inputs of an NPC at the wheel, which he takes at his next tick.
    pub(crate) fn driver_input(&mut self, id: usize, input: &str, parameter: &str) -> bool {
        if let Some(gunner) = self.parts.apcs.gunners.get_mut(&id) {
            if matches!(input, "enablefiring" | "disablefiring") {
                gunner.holds_fire = input == "disablefiring";
                return true;
            }
        }
        let known = driver::INPUTS.contains(&input);
        if known {
            let order = (id, input.to_owned(), parameter.to_owned());
            self.vehicles.cars.orders.push(order);
        }
        known
    }
}

#[cfg(test)]
pub(crate) mod tests;
