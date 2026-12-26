//! Vehicle scripts (`scripts/vehicles/*.txt`): the "vehicle" block for the car controller of
//! VPhysics (vehicleparams_t, public/vphysics/vehicles.h) and the "vehicle_sounds" block of the
//! server vehicle (CVehicleSoundsParser). Numbers stay in the script's units: speeds in mph,
//! lengths in inches, masses in kg; the controller converts them.
use crate::keyvalues::{parse, Entry};
use anyhow::{Context, Result};
use glam::Vec3;
use std::collections::BTreeMap;

/// VEHICLE_MAX_AXLE_COUNT and VEHICLE_MAX_GEAR_COUNT: further blocks are ignored.
const MAX_AXLES: usize = 4;
const MAX_GEARS: usize = 6;

/// vehicle_bodyparams_t.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleBody {
    /// Zero keeps the model's own center of mass.
    pub mass_center: Vec3,
    /// 0 keeps the model's own mass.
    pub mass: f32,
    /// Extra gravity on the body, in shares of its weight.
    pub add_gravity: f32,
    pub tilt_force: f32,
    pub tilt_force_height: f32,
    pub counter_torque_factor: f32,
    pub keep_upright_torque: f32,
    /// Degrees/s; 0 has no limit.
    pub max_angular_velocity: f32,
}
/// vehicle_wheelparams_t, one for both wheels of an axle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleWheel {
    pub radius: f32,
    pub mass: f32,
    pub inertia: f32,
    pub damping: f32,
    pub rotdamping: f32,
    pub friction_scale: f32,
    pub material: String,
    pub skid_material: String,
    pub brake_material: String,
}
/// vehicle_suspensionparams_t: all of them count per kg of the body.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleSuspension {
    pub spring_constant: f32,
    pub spring_damping: f32,
    pub stabilizer_constant: f32,
    pub spring_damping_compression: f32,
    pub max_body_force: f32,
}
/// vehicle_axleparams_t; the model's attachments replace the offsets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleAxle {
    pub offset: Vec3,
    pub wheel_offset: Vec3,
    pub wheel: VehicleWheel,
    pub suspension: VehicleSuspension,
    pub torque_factor: f32,
    pub brake_factor: f32,
}
/// vehicle_engineparams_t.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleEngine {
    pub horsepower: f32,
    pub max_speed: f32,
    pub max_reverse_speed: f32,
    pub max_rpm: f32,
    pub axle_ratio: f32,
    /// Seconds to full throttle.
    pub throttle_time: f32,
    pub gears: Vec<f32>,
    pub auto_transmission: bool,
    pub shift_up_rpm: f32,
    pub shift_down_rpm: f32,
    pub autobrake_speed_gain: f32,
    pub autobrake_speed_factor: f32,
    pub boost_force: f32,
    pub boost_duration: f32,
    pub boost_delay: f32,
    pub boost_max_speed: f32,
    /// The boost turns the engine up instead of pushing the body.
    pub torque_boost: bool,
}
/// vehicle_steeringparams_t.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleSteering {
    pub degrees_slow: f32,
    pub degrees_fast: f32,
    pub degrees_boost: f32,
    pub exponent: f32,
    pub speed_slow: f32,
    pub speed_fast: f32,
    pub rate_slow: f32,
    pub rate_fast: f32,
    pub rest_rate_slow: f32,
    pub rest_rate_fast: f32,
    pub turn_throttle_reduce_slow: f32,
    pub turn_throttle_reduce_fast: f32,
    pub brake_rate_factor: f32,
    pub throttle_rest_rate_factor: f32,
    pub boost_rest_rate_factor: f32,
    pub boost_rate_factor: f32,
    pub power_slide_accel: f32,
    pub skid_allowed: bool,
    pub dust_cloud: bool,
}
/// vehicleparams_t.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleParams {
    pub wheels_per_axle: usize,
    pub body: VehicleBody,
    pub axles: Vec<VehicleAxle>,
    pub engine: VehicleEngine,
    pub steering: VehicleSteering,
}
/// vehicle_gear_t: a gear of the engine's sound, by shares of the top speed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundGear {
    pub min_speed: f32,
    pub max_speed: f32,
    pub approach_factor: f32,
}
/// The sound of one sound state (sound_states) and the least time it stays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StateSound {
    pub sound: String,
    pub min_time: f32,
}
/// vehicle_crashsound_t: in/s.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CrashSound {
    pub min_speed: f32,
    pub min_speed_change: f32,
    pub gear_limit: i32,
    pub sound: String,
}
/// vehiclesounds_t.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleSounds {
    pub gears: Vec<SoundGear>,
    /// By the state's name in capitals ("SS_IDLE").
    pub states: BTreeMap<String, StateSound>,
    pub crashes: Vec<CrashSound>,
    /// The single sounds by their key ("skid_normalfriction").
    pub others: BTreeMap<String, String>,
}
/// One script file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleScript {
    pub params: VehicleParams,
    pub sounds: VehicleSounds,
}

/// The last value under a key: the parsers write each one over the one before.
fn text<'a>(block: &'a [Entry], key: &str) -> Option<&'a str> {
    block
        .iter()
        .rev()
        .filter(|e| e.key.eq_ignore_ascii_case(key))
        .find_map(Entry::text)
}
/// atof: the leading number of a value, 0 without one.
fn leading_number(value: &str) -> f32 {
    let value = value.trim();
    (0..=value.len())
        .rev()
        .filter(|end| value.is_char_boundary(*end))
        .find_map(|end| value[..end].parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.)
}
fn number(block: &[Entry], key: &str) -> f32 {
    text(block, key).map_or(0., leading_number)
}
fn flag(block: &[Entry], key: &str) -> bool {
    number(block, key) as i32 != 0
}
fn name(block: &[Entry], key: &str) -> String {
    text(block, key).unwrap_or_default().to_lowercase()
}
fn vector(block: &[Entry], key: &str) -> Vec3 {
    let mut parts = text(block, key)
        .unwrap_or_default()
        .split_whitespace()
        .map(leading_number);
    let mut next = || parts.next().unwrap_or(0.);
    Vec3::new(next(), next(), next())
}
fn blocks<'a>(block: &'a [Entry], key: &'a str) -> impl Iterator<Item = &'a [Entry]> + 'a {
    block
        .iter()
        .filter(move |e| e.key.eq_ignore_ascii_case(key) && e.text().is_none())
        .map(Entry::children)
}
fn child<'a>(block: &'a [Entry], key: &'a str) -> &'a [Entry] {
    blocks(block, key).last().unwrap_or(&[])
}

fn body(block: &[Entry]) -> VehicleBody {
    VehicleBody {
        mass_center: vector(block, "massCenterOverride"),
        mass: number(block, "massOverride"),
        add_gravity: number(block, "addgravity"),
        tilt_force: number(block, "tiltforce"),
        tilt_force_height: number(block, "tiltforceheight"),
        counter_torque_factor: number(block, "countertorquefactor"),
        keep_upright_torque: number(block, "keepuprighttorque"),
        max_angular_velocity: number(block, "maxAngularVelocity"),
    }
}
fn axle(block: &[Entry]) -> VehicleAxle {
    let (wheel, springs) = (child(block, "wheel"), child(block, "suspension"));
    VehicleAxle {
        offset: vector(block, "offset"),
        wheel_offset: vector(block, "wheeloffset"),
        wheel: VehicleWheel {
            radius: number(wheel, "radius"),
            mass: number(wheel, "mass"),
            inertia: number(wheel, "inertia"),
            damping: number(wheel, "damping"),
            rotdamping: number(wheel, "rotdamping"),
            friction_scale: number(wheel, "frictionscale"),
            material: name(wheel, "material"),
            skid_material: name(wheel, "skidmaterial"),
            brake_material: name(wheel, "brakematerial"),
        },
        suspension: VehicleSuspension {
            spring_constant: number(springs, "springConstant"),
            spring_damping: number(springs, "springDamping"),
            stabilizer_constant: number(springs, "stabilizerConstant"),
            spring_damping_compression: number(springs, "springDampingCompression"),
            max_body_force: number(springs, "maxBodyForce"),
        },
        torque_factor: number(block, "torquefactor"),
        brake_factor: number(block, "brakefactor"),
    }
}
fn engine(block: &[Entry]) -> VehicleEngine {
    let boost = child(block, "boost");
    VehicleEngine {
        horsepower: number(block, "horsepower"),
        max_speed: number(block, "maxSpeed"),
        max_reverse_speed: number(block, "maxReverseSpeed"),
        max_rpm: number(block, "maxRPM"),
        axle_ratio: number(block, "axleratio"),
        throttle_time: number(block, "throttleTime"),
        gears: block
            .iter()
            .filter(|e| e.key.eq_ignore_ascii_case("gear"))
            .filter_map(Entry::text)
            .take(MAX_GEARS)
            .map(leading_number)
            .collect(),
        auto_transmission: flag(block, "AutoTransmission"),
        shift_up_rpm: number(block, "shiftUpRPM"),
        shift_down_rpm: number(block, "shiftDownRPM"),
        autobrake_speed_gain: number(block, "autobrakeSpeedGain"),
        autobrake_speed_factor: number(block, "autobrakeSpeedFactor"),
        boost_force: number(boost, "force"),
        boost_duration: number(boost, "duration"),
        boost_delay: number(boost, "delay"),
        boost_max_speed: number(boost, "maxspeed"),
        torque_boost: flag(boost, "torqueboost"),
    }
}
fn steering(block: &[Entry]) -> VehicleSteering {
    VehicleSteering {
        degrees_slow: number(block, "degreesSlow"),
        degrees_fast: number(block, "degreesFast"),
        degrees_boost: number(block, "degreesBoost"),
        exponent: number(block, "steeringExponent"),
        speed_slow: number(block, "slowcarspeed"),
        speed_fast: number(block, "fastcarspeed"),
        rate_slow: number(block, "slowSteeringRate"),
        rate_fast: number(block, "fastSteeringRate"),
        rest_rate_slow: number(block, "steeringRestRateSlow"),
        rest_rate_fast: number(block, "steeringRestRateFast"),
        turn_throttle_reduce_slow: number(block, "turnThrottleReduceSlow"),
        turn_throttle_reduce_fast: number(block, "turnThrottleReduceFast"),
        brake_rate_factor: number(block, "brakeSteeringRateFactor"),
        throttle_rest_rate_factor: number(block, "throttleSteeringRestRateFactor"),
        boost_rest_rate_factor: number(block, "boostSteeringRestRateFactor"),
        boost_rate_factor: number(block, "boostSteeringRateFactor"),
        power_slide_accel: number(block, "powerSlideAccel"),
        skid_allowed: flag(block, "skidallowed"),
        dust_cloud: flag(block, "dustcloud"),
    }
}
fn sounds(block: &[Entry]) -> VehicleSounds {
    let mut out = VehicleSounds::default();
    for gear in blocks(block, "gear") {
        // A gear starts where the one before it ends.
        out.gears.push(SoundGear {
            min_speed: out.gears.last().map_or(0., |g| g.max_speed),
            max_speed: number(gear, "max_speed"),
            approach_factor: text(gear, "speed_approach_factor").map_or(1., leading_number),
        });
    }
    for state in blocks(block, "state") {
        let sound = StateSound {
            sound: text(state, "sound").unwrap_or_default().to_owned(),
            min_time: number(state, "min_time"),
        };
        out.states.insert(name(state, "name").to_uppercase(), sound);
    }
    for crash in blocks(block, "crashsound") {
        out.crashes.push(CrashSound {
            min_speed: number(crash, "min_speed"),
            min_speed_change: number(crash, "min_speed_change"),
            gear_limit: number(crash, "gear_limit") as i32,
            sound: text(crash, "sound").unwrap_or_default().to_owned(),
        });
    }
    for entry in block {
        if let Some(sound) = entry.text() {
            out.others.insert(entry.key.to_lowercase(), sound.into());
        }
    }
    out
}

/// Reads a vehicle script; an error if it has no "vehicle" block.
pub fn read(script: &str) -> Result<VehicleScript> {
    let file = parse(script)?;
    let vehicle = blocks(&file, "vehicle")
        .next()
        .context("vehicle script without a \"vehicle\" block")?;
    Ok(VehicleScript {
        params: VehicleParams {
            wheels_per_axle: number(vehicle, "wheelsperaxle") as usize,
            body: body(child(vehicle, "body")),
            axles: blocks(vehicle, "axle").take(MAX_AXLES).map(axle).collect(),
            engine: engine(child(vehicle, "engine")),
            steering: steering(child(vehicle, "steering")),
        },
        sounds: sounds(child(&file, "vehicle_sounds")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_gives_axles_gears_boost_and_sounds() {
        let script = read(
            r#"
            "vehicle" {
                "wheelsperaxle" "2"
                "body" { "massCenterOverride" "1 -20 3.5" "massoverride" "900" }
                "engine" {
                    "maxspeed" "31" // mph
                    "gear" "3" "gear" "2"
                    "autotransmission" "1"
                    "boost" { "maxspeed" "44" "torqueboost" "1" }
                }
                "steering" { "degreesSlow" "40" "skidallowed" "1" }
                "axle" { "wheel" { "radius" "17" "material" "Rubber" } "torquefactor" "0.4" }
                "axle" { "suspension" { "springConstant" "33" } "brakefactor" "0.6" }
            }
            "vehicle_sounds" {
                "gear" { "max_speed" "0.3" }
                "gear" { "max_speed" "0.6" "speed_approach_factor" "0.05" }
                "state" { "name" "SS_IDLE" "sound" "Idle.Loop" "min_time" "0.75" }
                "crashsound" { "min_speed" "350" "sound" "Bang" "gear_limit" "1" }
                "skid_normalfriction" "Skid"
            }"#,
        )
        .unwrap();
        let p = &script.params;
        assert_eq!(p.wheels_per_axle, 2);
        assert_eq!(p.body.mass_center, Vec3::new(1., -20., 3.5));
        assert_eq!(p.body.mass, 900.);
        assert_eq!(p.engine.max_speed, 31.);
        assert_eq!(p.engine.gears, [3., 2.]);
        assert!(p.engine.auto_transmission && p.engine.torque_boost);
        assert_eq!(p.engine.boost_max_speed, 44.);
        assert_eq!(p.steering.degrees_slow, 40.);
        assert!(p.steering.skid_allowed && !p.steering.dust_cloud);
        assert_eq!(p.axles.len(), 2);
        assert_eq!(p.axles[0].wheel.radius, 17.);
        assert_eq!(p.axles[0].wheel.material, "rubber");
        assert_eq!(p.axles[1].suspension.spring_constant, 33.);
        assert_eq!(
            (p.axles[0].torque_factor, p.axles[1].brake_factor),
            (0.4, 0.6)
        );
        let s = &script.sounds;
        assert_eq!((s.gears[1].min_speed, s.gears[1].max_speed), (0.3, 0.6));
        assert_eq!((s.gears[0].approach_factor, s.gears.len()), (1., 2));
        assert_eq!(s.states["SS_IDLE"].sound, "Idle.Loop");
        assert_eq!(s.states["SS_IDLE"].min_time, 0.75);
        assert_eq!((s.crashes[0].min_speed, s.crashes[0].gear_limit), (350., 1));
        assert_eq!(s.others["skid_normalfriction"], "Skid");
    }
    #[test]
    fn numbers_read_like_atof_and_later_keys_win() {
        assert_eq!(leading_number(" 12.5mph"), 12.5);
        assert_eq!(leading_number("fast"), 0.);
        let script = read(r#""vehicle" { "engine" { "maxrpm" "4000" "maxrpm" "4200" } }"#).unwrap();
        assert_eq!(script.params.engine.max_rpm, 4200.);
        assert!(read(r#""vehicle_sounds" { }"#).is_err());
    }
}
