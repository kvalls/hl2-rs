//! Vehicles the player drives (`CPropVehicleDriveable` with its `CBaseServerVehicle`), and the
//! cars that NPCs drive.
//!
//! `seat` holds the rules of getting in and out, `ride` puts the player into the seat and out of
//! it (`exits`), `view` is what he sees from there, and `airboat` moves the airboat. `driven` are
//! the cars, with a `driver` at the wheel, `wheels` under them and their `engine_sounds`.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use glam::{Mat4, Quat, Vec3};
use modkit_core::{animation::Rig, Entity, World};
use serde::Serialize;
use source_assets::{
    vehicle_models::VehicleModel,
    vehicle_script::{self, VehicleScript},
    vpk::Vfs,
};

use crate::{
    entities::Scene,
    physics::{vehicles::Around, Physics},
};
use airboat::{gun::Gun, looks, looks::Looks, sounds::Heard, sounds::Noise, Boat, Hull, Keys};
use seat::{Seat, SeatRules, Stand};

pub mod airboat;
mod crash;
pub mod crossing;
pub mod driven;
pub mod driver;
mod engine_sounds;
mod exits;
pub mod ride;
pub mod seat;
pub mod view;
pub mod wheels;

pub use airboat::sounds::SOUNDS;

pub const AIRBOAT: &str = "prop_vehicle_airboat";
/// The buggy's class. Maps also put an armored car on it that only an npc_vehicledriver drives
/// (d1_trainstation_04); the player cannot get in yet.
pub const JEEP: &str = "prop_vehicle_jeep";
/// The attachments of the driver's eyes and feet.
const EYES: &str = "vehicle_driver_eyes";
const FEET: &str = "vehicle_feet_passenger0";
const START_WAVE: &str = "sound/vehicles/airboat/fan_motor_start1.wav";

/// Vehicle speeds are written in miles per hour; the world counts inches per second.
pub const INCHES_PER_MILE_PER_HOUR: f32 = 17.6;

/// Moves `value` toward `target` by at most `step` (`Approach`).
pub fn approach(target: f32, value: f32, step: f32) -> f32 {
    value + (target - value).clamp(-step.abs(), step.abs())
}

/// Maps `value` from one range into another and stops at both ends (`RemapValClamped`).
pub fn remap_clamped(value: f32, from: (f32, f32), to: (f32, f32)) -> f32 {
    if from.0 == from.1 {
        return if value >= from.1 { to.1 } else { to.0 };
    }
    let part = ((value - from.0) / (from.1 - from.0)).clamp(0., 1.);
    to.0 + (to.1 - to.0) * part
}

/// The files a vehicle is made from.
struct Parts<'a> {
    script: VehicleScript,
    /// Its model's path and skeleton.
    model: &'a str,
    rig: &'a Rig,
}

fn read(vfs: &Vfs, path: &str) -> Result<Vec<u8>> {
    vfs.read(path)?
        .with_context(|| format!("{path} is missing"))
}

impl<'a> Parts<'a> {
    fn read(world: &'a World, id: usize, vfs: &Vfs) -> Result<Self> {
        let path = world.entities[id].get("vehiclescript");
        let script = read(vfs, path.context("no vehicle script")?)?;
        let instance = (world.model_instances.iter())
            .find(|i| i.entity == Some(id))
            .context("no model")?;
        Ok(Self {
            script: vehicle_script::read(&String::from_utf8_lossy(&script))?,
            model: &instance.model,
            rig: (world.rigs.get(&instance.asset_key())).context("no skeleton")?,
        })
    }
}

/// Where an attachment is while the model's bones are at `bones`.
fn attachment_at(rig: &Rig, bones: &[Mat4], name: &str) -> Result<Vec3> {
    let attachment = rig.attachment(name).with_context(|| format!("no {name}"))?;
    let frame = rig.attachment_matrix(bones, attachment);
    Ok(frame.context("no such bone")?.w_axis.truncate())
}

/// An airboat of the map.
#[derive(Clone)]
pub struct Vehicle {
    script: VehicleScript,
    model: VehicleModel,
    pub seat: Seat,
    hull: Hull,
    boat: Boat,
    looks: Looks,
    noise: Noise,
    /// How long the start sound is, seconds.
    start_length: f32,
    pub gun: Gun,
    /// Until then no crash hurts the driver.
    spared_until: f64,
    /// The physics has given its body the script's mass.
    ready: bool,
    /// Along the vehicle, inches per second.
    speed: f32,
}

impl Vehicle {
    fn load(world: &World, id: usize, entity: &Entity, vfs: &Vfs) -> Result<Self> {
        let Parts { script, model, rig } = Parts::read(world, id, vfs)?;
        let rest = rig.matrices("idle", 0.);
        let point = |name: &str| attachment_at(rig, &rest, name);
        let points = [
            point("raytrace_fl")?,
            point("raytrace_fr")?,
            point("raytrace_rl")?,
            point("raytrace_rr")?,
        ];
        let flag = |key: &str| entity.get(key).is_some_and(|v| v.trim() == "1");
        let rules = SeatRules {
            max_speed: airboat::LOCK_SPEED,
            starts_at_once: true,
        };
        let start = vfs.read(START_WAVE)?.and_then(|wave| wave_seconds(&wave));
        Ok(Self {
            hull: Hull::new(&script, points),
            script,
            model: VehicleModel::read(&read(vfs, model)?)?,
            seat: Seat::new(rules, flag("VehicleLocked")),
            boat: Boat::default(),
            looks: Looks::default(),
            noise: Noise::default(),
            start_length: start.unwrap_or(2.),
            gun: Gun::new(flag("EnableGun")),
            spared_until: 0.,
            ready: false,
            speed: 0.,
        })
    }

    /// How it stands for somebody who wants to get in or out.
    fn stand(&self, rotation: Quat) -> Stand {
        Stand {
            speed: self.miles_per_hour(),
            up: (rotation * Vec3::Z).z,
        }
    }

    /// `m_nSpeed`: whole miles per hour, without a direction.
    pub fn miles_per_hour(&self) -> f32 {
        (self.speed.abs() / INCHES_PER_MILE_PER_HOUR).floor()
    }

    pub fn throttle(&self) -> f32 {
        self.boat.controls.throttle
    }

    /// Speed as a part of the top speed, both in whole miles per hour.
    fn speed_part(&self) -> f32 {
        let top = (self.hull.top_speed / INCHES_PER_MILE_PER_HOUR).floor();
        (self.miles_per_hour() / top.max(1.)).min(1.)
    }

    /// The controls and forces of one step, and the sound of a crash in the last one. An empty
    /// vehicle that has come to rest sleeps.
    fn step(
        &mut self,
        id: usize,
        world: &World,
        physics: &mut Physics,
        input: Input,
    ) -> Option<&str> {
        if !self.ready {
            let body = &self.script.params.body;
            self.ready = physics.set_up_vehicle(id, body, airboat::GRAVITY);
        }
        let (motion, asleep) = physics.vehicle_motion(id).filter(|_| self.ready)?;
        let before = std::mem::replace(&mut self.speed, motion.speed());
        if self.seat.drives() {
            let keys = input.keys;
            (self.boat.controls).drive(keys, self.speed, &self.script, input.dt);
        } else {
            self.boat.controls.reset();
        }
        if asleep && !self.seat.occupied() {
            return None;
        }
        let around = Around { physics, world, id };
        let clock = (input.time, input.dt);
        let push = self.boat.step(&self.hull, &motion, &around, clock);
        physics.push_vehicle(id, &push, self.seat.occupied());
        let drives = self.seat.drives();
        // The boat's few gears are within every limit.
        drives.then(|| crash::crash_sound(&self.script.sounds, 0, before, self.speed))?
    }
}

/// The vehicle the player is in, for a replay's samples.
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub entity: usize,
    pub origin: [f32; 3],
    /// Along the vehicle, inches per second.
    pub speed: f32,
    /// He sits in it with the engine on.
    pub drives: bool,
}

/// What a step of a vehicle starts from.
#[derive(Clone, Copy)]
struct Input {
    keys: Keys,
    time: f64,
    dt: f32,
}

/// The drivable vehicles of the map, and who is in one.
#[derive(Default)]
pub struct Vehicles {
    all: BTreeMap<usize, Vehicle>,
    /// What the driver's keys ask for; the host writes them before each step.
    pub keys: Keys,
    /// The vehicle the player used, until his next tick.
    boarding: Option<usize>,
    leaving: bool,
    ride: Option<ride::Riding>,
    /// The vehicle he comes in from the last map, until his first tick here.
    arriving: Option<crossing::Crossing>,
    shots: Shots,
    /// The ones NPCs drive.
    pub cars: driven::Cars,
}

/// What its gun hit since the host last asked, and its flashes (muzzle frames).
#[derive(Default)]
pub struct Shots {
    pub bullets: crate::gameplay::NpcBullets,
    pub flashes: Vec<glam::Mat4>,
}

impl Vehicles {
    /// The player sits in a vehicle, or gets in or out (his weapon is holstered).
    pub fn occupied(&self) -> bool {
        self.ride.is_some()
    }

    /// While he is in a vehicle, the rounds of its gun, below zero without one (m_nAmmoCount).
    pub fn rounds(&self) -> Option<i32> {
        let (_, vehicle) = self.driven()?;
        let gun = &vehicle.gun;
        Some(if gun.mounted { gun.charge() } else { -1 })
    }

    /// He is in one, or the next tick puts him there.
    pub fn takes_player(&self) -> bool {
        self.occupied() || self.boarding.is_some() || self.arriving.is_some()
    }

    /// The vehicle he is in.
    pub fn driven(&self) -> Option<(usize, &Vehicle)> {
        let id = self.ride?.vehicle;
        Some((id, self.all.get(&id)?))
    }

    pub fn get(&self, id: usize) -> Option<&Vehicle> {
        self.all.get(&id)
    }

    pub fn take_shots(&mut self) -> Shots {
        std::mem::take(&mut self.shots)
    }

    /// Where NPCs get out of his way, and how far around it (`CreateDangerSounds`): 0.7 s ahead,
    /// toward where he steers.
    pub fn danger(&self, physics: &Physics) -> Option<(Vec3, f32)> {
        let (id, vehicle) = self.driven()?;
        let (motion, _) = physics.vehicle_motion(id)?;
        let speed = motion.speed();
        let aside = motion.rotation * Vec3::X * vehicle.boat.controls.steering * 0.5;
        let ahead = (motion.forward() + aside).normalize_or_zero();
        (speed > 120.).then(|| (motion.origin + ahead * speed * 0.7, speed * 0.4))
    }

    /// For replays: what he is in and how it goes.
    pub fn report(&self, physics: &Physics) -> Option<Report> {
        let (id, vehicle) = self.driven()?;
        let (motion, _) = physics.vehicle_motion(id)?;
        Some(Report {
            entity: id,
            origin: motion.origin.to_array(),
            speed: motion.speed(),
            drives: vehicle.seat.drives(),
        })
    }

    /// +USE on a vehicle; false when `id` is none.
    pub(crate) fn board(&mut self, id: usize) -> bool {
        let known = self.all.contains_key(&id);
        if known {
            self.boarding = Some(id);
        }
        known
    }

    /// +USE in a vehicle asks to get out; false when the player is in none.
    pub fn use_from_seat(&mut self) -> bool {
        self.leaving = self.occupied();
        self.leaving
    }
}

impl Scene {
    /// Reads the scripts and models of the map's vehicles. One whose script does not load is
    /// not drivable, as `CPropVehicle::Spawn` removes it.
    pub fn load_vehicles(&mut self, world: &World, vfs: &Vfs) {
        for (id, entity) in world.entities.iter().enumerate() {
            let loaded = match entity.class() {
                AIRBOAT => Vehicle::load(world, id, entity, vfs).map(|vehicle| {
                    self.set_bodygroup(world, id, looks::GUN, i32::from(vehicle.gun.mounted));
                    self.set_bodygroup(world, id, looks::PROPELLER, 1);
                    self.vehicles.all.insert(id, vehicle);
                }),
                crate::apc::CLASS | JEEP => self.load_car(world, id, vfs),
                _ => continue,
            };
            if let Err(error) = loaded {
                let what = format!("{} {id}: {error:#}", entity.class());
                *self.diagnostics.unsupported.entry(what).or_default() += 1;
            }
        }
    }

    /// A maker's copy `id` of a vehicle drives like the one it is made from: a new game's boat
    /// is such a copy.
    pub fn copy_vehicle(&mut self, world: &World, source: usize, id: usize) {
        if self.vehicles.cars.copy(source, id) {
            return;
        }
        let Some(vehicle) = self.vehicles.all.get(&source).cloned() else {
            return;
        };
        self.set_bodygroup(world, id, looks::GUN, i32::from(vehicle.gun.mounted));
        self.set_bodygroup(world, id, looks::PROPELLER, 1);
        let ready = false;
        self.vehicles.all.insert(id, Vehicle { ready, ..vehicle });
    }

    /// One step of every vehicle, right before the physics moves it.
    pub fn drive_vehicles(&mut self, world: &World, physics: &mut Physics, dt: f32) {
        self.drive_cars(world, physics, dt);
        if self.vehicles.all.is_empty() {
            return;
        }
        let mut vehicles = std::mem::take(&mut self.vehicles);
        let input = Input {
            keys: vehicles.keys,
            time: self.time,
            dt,
        };
        for (&id, vehicle) in &mut vehicles.all {
            if self.states[id].collides() {
                let crash = vehicle.step(id, world, physics, input);
                self.sounds.extend(crash.map(Into::into));
                self.present_vehicle(world, physics, id, vehicle, dt);
            }
        }
        self.vehicles = vehicles;
    }

    /// The propeller, the gauges and what the driver hears.
    fn present_vehicle(
        &mut self,
        world: &World,
        physics: &Physics,
        id: usize,
        vehicle: &mut Vehicle,
        dt: f32,
    ) {
        let (throttle, speed) = (vehicle.throttle(), vehicle.speed_part());
        if vehicle.seat.occupied() {
            let motion = physics.vehicle_motion(id).map(|(motion, _)| motion);
            let bounds = physics.entity_world_bounds(id);
            let in_water = bounds.is_some_and(|(mins, maxs)| {
                let center = (mins + maxs) * 0.5;
                let (top, bottom) = (center.with_z(maxs.z), center.with_z(mins.z));
                physics.meets_liquid(top, bottom)
            });
            let heard = Heard {
                time: self.time,
                speed,
                throttle,
                velocity: motion.map_or(Vec3::ZERO, |motion| motion.velocity),
                in_water,
            };
            vehicle.noise.update(id, heard, &mut self.sounds);
        }
        if vehicle.seat.moving() {
            return;
        }
        let before = vehicle.looks;
        let (driven, steering) = (vehicle.seat.occupied(), vehicle.boat.controls.steering);
        (vehicle.looks).step(driven, throttle, steering, speed, dt);
        if vehicle.looks.propeller() != before.propeller() {
            let (propeller, blur) = vehicle.looks.propeller();
            self.set_bodygroup(world, id, looks::PROPELLER, i32::from(propeller));
            self.set_bodygroup(world, id, looks::BLUR, i32::from(blur));
        }
        // The sequence runs at the propeller's rate: its start moves along.
        let state = &mut self.states[id];
        if state.animation != looks::SPINNING {
            state.animation = looks::SPINNING.to_owned();
        }
        let turned = f64::from(vehicle.looks.turned.rem_euclid(30.));
        state.animation_started = self.time - turned;
        if vehicle.looks != before {
            self.parts.vehicles.insert(id, vehicle.looks);
        }
    }

    /// The inputs only drivable vehicles take, in lower case; false for any other.
    pub(crate) fn vehicle_input(
        &mut self,
        world: &World,
        id: usize,
        input: &str,
        on: bool,
    ) -> bool {
        let Some(vehicle) = self.vehicles.all.get_mut(&id) else {
            return false;
        };
        if vehicle.seat.input(input) {
            return true;
        }
        match input {
            "handbrakeon" => vehicle.boat.controls.handbrake = true,
            "handbrakeoff" => vehicle.boat.controls.handbrake = false,
            "use" => self.vehicles.boarding = Some(id),
            "exitvehicle" => {
                // m_bForcedExit: only who is in this one.
                let inside = self.vehicles.ride.is_some_and(|ride| ride.vehicle == id);
                self.vehicles.leaving |= inside;
            }
            "enablegun" => {
                vehicle.gun.enable(on);
                self.set_bodygroup(world, id, looks::GUN, i32::from(on));
            }
            "wake" => {
                let wake = crate::object_orders::Order::Wake;
                self.trains.object_orders.push((id, wake));
            }
            // Nothing blows it about here yet.
            "startrotorwashforces" | "stoprotorwashforces" => {}
            _ => return false,
        }
        true
    }

    /// func_vehicleclip's Enable and Disable.
    pub(crate) fn vehicle_clip_input(&mut self, id: usize, input: &str) -> bool {
        match input {
            "enable" => self.states[id].visible = true,
            "disable" => self.states[id].visible = false,
            _ => return false,
        }
        true
    }
}

/// The length of an uncompressed or ADPCM wave by its header: bytes of sound by bytes a second.
fn wave_seconds(wave: &[u8]) -> Option<f32> {
    let word = |at: usize| {
        let bytes = wave.get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
    };
    let (mut at, mut rate) = (12, None);
    loop {
        let (tag, size) = (wave.get(at..at + 4)?, word(at + 4)?);
        match tag {
            b"fmt " => rate = word(at + 16),
            b"data" => return rate.filter(|r| *r > 0).map(|r| size as f32 / r as f32),
            _ => {}
        }
        at += 8 + size + (size & 1);
    }
}

#[cfg(test)]
mod tests;
