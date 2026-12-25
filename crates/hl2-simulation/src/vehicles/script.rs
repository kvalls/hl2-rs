//! The installed vehicle scripts (`scripts/vehicles/*.txt`): body, engine, steering, axles and sounds.
//! Values stay in the units of the files: miles per hour, kilograms, degrees and inches.

use anyhow::{Context, Result};
use glam::Vec3;
use source_assets::keyvalues::{self, Entry};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleScript {
    pub wheels_per_axle: u32,
    pub body: Body,
    pub engine: Engine,
    pub steering: Steering,
    /// Front axle first.
    pub axles: Vec<Axle>,
    pub sounds: VehicleSounds,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    /// Center of mass in the vehicle's space, instead of the collision model's.
    pub mass_center: Option<Vec3>,
    /// Kilograms, instead of the collision model's.
    pub mass: Option<f32>,
    pub counter_torque: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Engine {
    pub horsepower: f32,
    pub max_rpm: f32,
    pub max_speed: f32,
    pub max_reverse_speed: f32,
    pub axle_ratio: f32,
    /// Lowest gear first.
    pub gears: Vec<f32>,
    pub automatic: bool,
    pub shift_up_rpm: f32,
    pub shift_down_rpm: f32,
}

/// Every rate is given for the slow and for the fast speed; in between it is mixed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steering {
    pub slow_speed: f32,
    pub fast_speed: f32,
    pub degrees: (f32, f32),
    pub rate: (f32, f32),
    pub rest_rate: (f32, f32),
    pub throttle_reduce: (f32, f32),
    pub brake_rate_factor: f32,
    pub throttle_rate_factor: f32,
    pub exponent: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Axle {
    pub wheel_radius: f32,
    pub wheel_mass: f32,
    pub wheel_inertia: f32,
    pub wheel_damping: f32,
    pub material: String,
    pub spring_constant: f32,
    pub spring_damping: f32,
    pub spring_damping_compression: f32,
    pub stabilizer: f32,
    pub max_body_force: f32,
    pub torque_factor: f32,
    pub brake_factor: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleSounds {
    pub crashes: Vec<CrashSound>,
    pub skid_low: Option<String>,
    pub skid_normal: Option<String>,
    pub skid_high: Option<String>,
    /// `start_idle`, `shutdown` and the like, by their script name.
    pub states: Vec<(String, String)>,
}

/// Played when the vehicle is this fast and loses this much speed at once.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CrashSound {
    pub min_speed: f32,
    pub min_speed_change: f32,
    pub sound: String,
    pub gear_limit: u32,
}

impl VehicleScript {
    /// The top speed in inches per second.
    pub fn max_speed(&self) -> f32 {
        self.engine.max_speed * super::INCHES_PER_MILE_PER_HOUR
    }

    pub fn max_reverse_speed(&self) -> f32 {
        self.engine.max_reverse_speed * super::INCHES_PER_MILE_PER_HOUR
    }
}

pub fn parse(text: &str) -> Result<VehicleScript> {
    let entries = keyvalues::parse(text)?;
    let vehicle = block(&entries, "vehicle").context("The vehicle script has no vehicle block")?;
    let sounds = block(&entries, "vehicle_sounds").map(sounds);
    Ok(VehicleScript {
        wheels_per_axle: number(vehicle, "wheelsperaxle").unwrap_or(2.) as u32,
        body: vehicle.get("body").map(body).unwrap_or_default(),
        engine: vehicle.get("engine").map(engine).unwrap_or_default(),
        steering: vehicle.get("steering").map(steering).unwrap_or_default(),
        axles: named(vehicle, "axle").map(axle).collect(),
        sounds: sounds.unwrap_or_default(),
    })
}

fn block<'a>(entries: &'a [Entry], name: &str) -> Option<&'a Entry> {
    entries
        .iter()
        .find(|entry| entry.key.eq_ignore_ascii_case(name))
}

fn named<'a>(entry: &'a Entry, name: &'a str) -> impl Iterator<Item = &'a Entry> {
    entry
        .children()
        .iter()
        .filter(move |child| child.key.eq_ignore_ascii_case(name))
}

fn text(entry: &Entry, key: &str) -> Option<String> {
    entry.get(key).and_then(Entry::text).map(str::to_owned)
}

/// Like `atof`: the number at the start of the value.
fn number(entry: &Entry, key: &str) -> Option<f32> {
    let text = entry.get(key)?.text()?;
    text.split_whitespace().next()?.parse().ok()
}

fn vector(entry: &Entry, key: &str) -> Option<Vec3> {
    let mut parts = entry.get(key)?.text()?.split_whitespace();
    let mut next = || parts.next()?.parse().ok();
    Some(Vec3::new(next()?, next()?, next()?))
}

fn body(entry: &Entry) -> Body {
    Body {
        mass_center: vector(entry, "massCenterOverride"),
        mass: number(entry, "massoverride").filter(|mass| *mass > 0.),
        counter_torque: number(entry, "countertorquefactor").unwrap_or(0.),
    }
}

fn engine(entry: &Entry) -> Engine {
    let value = |key| number(entry, key).unwrap_or(0.);
    let gears = named(entry, "gear").filter_map(|gear| gear.text()?.trim().parse().ok());
    Engine {
        horsepower: value("horsepower"),
        max_rpm: value("maxrpm"),
        max_speed: value("maxspeed"),
        max_reverse_speed: value("maxReverseSpeed"),
        axle_ratio: value("axleratio"),
        gears: gears.collect(),
        automatic: value("autotransmission") != 0.,
        shift_up_rpm: value("shiftuprpm"),
        shift_down_rpm: value("shiftdownrpm"),
    }
}

fn steering(entry: &Entry) -> Steering {
    let or = |key, default| number(entry, key).unwrap_or(default);
    Steering {
        slow_speed: or("slowcarspeed", 0.),
        fast_speed: or("fastcarspeed", 0.),
        degrees: (or("degreesSlow", 0.), or("degreesFast", 0.)),
        rate: (or("slowSteeringRate", 0.), or("fastSteeringRate", 0.)),
        rest_rate: (
            or("steeringRestRateSlow", 0.),
            or("steeringRestRateFast", 0.),
        ),
        throttle_reduce: (
            or("turnThrottleReduceSlow", 0.),
            or("turnThrottleReduceFast", 0.),
        ),
        brake_rate_factor: or("brakeSteeringRateFactor", 1.),
        throttle_rate_factor: or("throttleSteeringRestRateFactor", 1.),
        exponent: or("steeringExponent", 1.),
    }
}

fn axle(entry: &Entry) -> Axle {
    let inner = |group: &str, key: &str| entry.get(group).and_then(|g| number(g, key));
    let wheel = |key| inner("wheel", key).unwrap_or(0.);
    let spring = |key| inner("suspension", key).unwrap_or(0.);
    Axle {
        wheel_radius: wheel("radius"),
        wheel_mass: wheel("mass"),
        wheel_inertia: wheel("inertia"),
        wheel_damping: wheel("damping"),
        material: entry
            .get("wheel")
            .and_then(|wheel| text(wheel, "material"))
            .unwrap_or_default(),
        spring_constant: spring("springConstant"),
        spring_damping: spring("springDamping"),
        spring_damping_compression: spring("springDampingCompression"),
        stabilizer: spring("stabilizerConstant"),
        max_body_force: spring("maxBodyForce"),
        torque_factor: number(entry, "torquefactor").unwrap_or(0.),
        brake_factor: number(entry, "brakefactor").unwrap_or(0.),
    }
}

fn sounds(entry: &Entry) -> VehicleSounds {
    let crash = |crash: &Entry| CrashSound {
        min_speed: number(crash, "min_speed").unwrap_or(0.),
        min_speed_change: number(crash, "min_speed_change").unwrap_or(0.),
        sound: text(crash, "sound").unwrap_or_default(),
        gear_limit: number(crash, "gear_limit").unwrap_or(0.) as u32,
    };
    let known = [
        "skid_lowfriction",
        "skid_normalfriction",
        "skid_highfriction",
    ];
    let states = entry.children().iter().filter_map(|child| {
        let known = known.iter().any(|key| child.key.eq_ignore_ascii_case(key));
        (!known).then_some((child.key.to_ascii_lowercase(), child.text()?.to_owned()))
    });
    VehicleSounds {
        crashes: named(entry, "crashsound").map(crash).collect(),
        skid_low: text(entry, known[0]),
        skid_normal: text(entry, known[1]),
        skid_high: text(entry, known[2]),
        states: states.collect(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A small script of our own in the format of the installed ones.
    pub(crate) const BOAT: &str = r#"
        "vehicle"
        {
            "wheelsperaxle" "2"
            "body" { "massCenterOverride" "0 4 -8" "massoverride" "400" }
            "engine" { "maxspeed" "30" "maxReverseSpeed" "20" "gear" "3" "gear" "2" "autotransmission" "1" }
            "steering"
            {
                "slowcarspeed" "0" "fastcarspeed" "30" "degreesSlow" "60" "slowSteeringRate" "8" "fastSteeringRate" "4"
                "steeringRestRateSlow" "6" "steeringRestRateFast" "6"
            }
            "axle"
            {
                "wheel" { "radius" "10" "material" "tire" }
                "suspension" { "springConstant" "60" "springDamping" "4" "springDampingCompression" "5" }
                "torquefactor" "0.5"
            }
            "axle" { "wheel" { "radius" "11" } "suspension" { "springConstant" "50" } }
        }
        "vehicle_sounds"
        {
            "shutdown" "Boat.Stop"
            "crashsound" { "min_speed" "400" "min_speed_change" "300" "sound" "Boat.Crash" "gear_limit" "1" }
            "skid_lowfriction" "Boat.Skid"
        }
    "#;

    #[test]
    fn every_block_of_a_script_is_read() {
        let script = parse(BOAT).unwrap();
        assert_eq!(script.wheels_per_axle, 2);
        assert_eq!(script.body.mass_center, Some(Vec3::new(0., 4., -8.)));
        assert_eq!(script.body.mass, Some(400.));
        assert_eq!(script.engine.gears, [3., 2.]);
        assert!(script.engine.automatic);
        assert_eq!(script.max_speed(), 528.);
        assert_eq!(script.max_reverse_speed(), 352.);
        assert_eq!(script.steering.rate, (8., 4.));
        assert_eq!(script.steering.brake_rate_factor, 1.);
        let radii: Vec<f32> = script.axles.iter().map(|axle| axle.wheel_radius).collect();
        assert_eq!(radii, [10., 11.]);
        assert_eq!(script.axles[0].material, "tire");
        assert_eq!(script.axles[0].spring_damping_compression, 5.);
        assert_eq!(script.sounds.crashes[0].sound, "Boat.Crash");
        assert_eq!(script.sounds.crashes[0].gear_limit, 1);
        assert_eq!(script.sounds.skid_low.as_deref(), Some("Boat.Skid"));
        assert_eq!(
            script.sounds.states,
            [("shutdown".to_owned(), "Boat.Stop".to_owned())]
        );
    }

    #[test]
    fn a_text_without_a_vehicle_is_refused() {
        assert!(parse(r#""other" { "a" "1" }"#).is_err());
    }
}
