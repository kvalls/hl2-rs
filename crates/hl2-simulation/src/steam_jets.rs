//! env_steam / env_steamjet (Source SDK `game/server/steamjet.cpp`, `game/client/c_steamjet.cpp`)
//! and env_smokestack (`game/server/smokestack.cpp`, `game/client/c_smokestack.cpp`): the
//! entities' settings and inputs. Their particles live with the host ([`particles`]).
//!
//! Steam puffs leave the origin along the entity's forward (env_steamjet: its -right) at
//! `Speed` plus ±`SpreadSpeed` on the other two axes, live `JetLength` / `Speed` s, roll at
//! ±`RollSpeed`, and fade in and out as sin(π age / life) × renderamt. Their colour is the
//! world light along the jet (five samples), times rendercolor, or plus it with
//! SF_EMISSIVE (1). A smoke stack's puffs start on a `BaseSpread` circle, rise at `Speed`
//! plus ±`SpreadSpeed` across, drift with the wind (`WindAngle`, `WindSpeed`), turn
//! about the stack at `Twist` degrees/s and fade as the client's cosine curve × renderamt;
//! their colour is rendercolor (no installed map has an env_particlelight).
//!
//! Both start on with `InitialState`; TurnOn, TurnOff and Toggle switch them, and JetLength,
//! SpreadSpeed, Speed and Rate set the value. As in the client, the emission rate is fixed when
//! the effect starts and each steam puff keeps the life it left with. The retail client is the
//! episodic build: smoke puffs start at a random angle and drift with the wind without
//! accelerating. Not modeled: Type 1 heatwave steam
//! (a refraction sprite), steam's Use, smoke stack particle lights, and resampling the steam light ramp when a jet moves.
pub mod particles;

use crate::entities::number;
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

/// g_Mat_DustPuff[0] (client `c_impact_effects.cpp`).
pub const STEAM_MATERIAL: &str = "particle/particle_smokegrenade";
pub const SMOKESTACK_MATERIAL: &str = "particle/smokestack";
const EMISSIVE: u32 = 1;
const HEATWAVE: i32 = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Steam { emissive: bool, face_left: bool },
    SmokeStack,
}

#[derive(Clone, Debug)]
pub struct Jet {
    pub kind: Kind,
    pub material: String,
    pub emit: bool,
    pub spread_speed: f32,
    pub speed: f32,
    pub start_size: f32,
    pub end_size: f32,
    pub rate: f32,
    pub jet_length: f32,
    pub roll_speed: f32,
    pub base_spread: f32,
    /// Degrees per second about the stack's vertical axis.
    pub twist: f32,
    pub wind: Vec3,
    /// rendercolor / 255.
    pub color: Vec3,
    /// renderamt / 255.
    pub alpha: f32,
    /// The map origin: particles are reset when a new map reuses the id.
    pub spawn_origin: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct SteamJets {
    pub jets: BTreeMap<usize, Jet>,
}

fn smoke_material(value: Option<&str>) -> String {
    let name = value
        .unwrap_or(SMOKESTACK_MATERIAL)
        .to_ascii_lowercase()
        .replace('\\', "/");
    let name = name.strip_prefix("materials/").unwrap_or(&name);
    name.strip_suffix(".vmt").unwrap_or(name).to_owned()
}

fn spawn_one(e: &modkit_core::Entity) -> Option<Jet> {
    let class = e.class();
    let steam = class == "env_steam" || class == "env_steamjet";
    if !steam && class != "env_smokestack" {
        return None;
    }
    if steam && number(e, "Type", 0.) as i32 == HEATWAVE {
        return None;
    }
    // CSmokeStack sets rendercolor 0 0 0 before the keys; steam keeps the white default.
    let default_color = if steam { "255 255 255" } else { "0 0 0" };
    let color = modkit_core::parse_vec3(e.get("rendercolor").unwrap_or(default_color))
        .unwrap_or(Vec3::ZERO)
        / 255.;
    let wind_angle = (number(e, "WindAngle", 0.) as i32 as f32).to_radians();
    let wind_speed = number(e, "WindSpeed", 0.) as i32 as f32;
    Some(Jet {
        kind: if steam {
            Kind::Steam {
                emissive: number(e, "spawnflags", 0.) as u32 & EMISSIVE != 0,
                face_left: class == "env_steamjet",
            }
        } else {
            Kind::SmokeStack
        },
        material: if steam {
            STEAM_MATERIAL.to_owned()
        } else {
            smoke_material(e.get("SmokeMaterial"))
        },
        emit: number(e, "InitialState", 0.) != 0.,
        spread_speed: number(e, "SpreadSpeed", 0.),
        speed: number(e, "Speed", 0.),
        start_size: number(e, "StartSize", 0.),
        end_size: number(e, "EndSize", 0.),
        rate: number(e, "Rate", 0.),
        jet_length: number(e, "JetLength", 0.),
        roll_speed: number(
            e,
            if steam { "RollSpeed" } else { "Roll" },
            if steam { 8. } else { 0. },
        ),
        base_spread: number(e, "BaseSpread", 0.),
        twist: number(e, "Twist", 0.),
        wind: Vec3::new(wind_angle.cos(), wind_angle.sin(), 0.) * wind_speed,
        color,
        alpha: number(e, "renderamt", 255.).clamp(0., 255.) / 255.,
        spawn_origin: modkit_core::parse_vec3(e.get("origin").unwrap_or("0 0 0"))
            .unwrap_or(Vec3::ZERO),
    })
}

impl SteamJets {
    pub fn spawn(&mut self, world: &World) {
        self.jets = world
            .entities
            .iter()
            .enumerate()
            .filter_map(|(id, e)| Some((id, spawn_one(e)?)))
            .collect();
    }

    /// The materials the map's jets draw with, for loading with the map.
    pub fn map_materials(world: &World) -> impl Iterator<Item = String> + '_ {
        world
            .entities
            .iter()
            .filter_map(spawn_one)
            .map(|jet| jet.material)
    }

    pub fn input(&mut self, id: usize, input: &str, parameter: &str) -> bool {
        let Some(jet) = self.jets.get_mut(&id) else {
            return false;
        };
        let value = || parameter.trim().parse::<f32>().ok();
        match input {
            "turnon" => jet.emit = true,
            "turnoff" => jet.emit = false,
            "toggle" => jet.emit = !jet.emit,
            "jetlength" => jet.jet_length = value().unwrap_or(jet.jet_length),
            "spreadspeed" => jet.spread_speed = value().unwrap_or(jet.spread_speed),
            "speed" => jet.speed = value().unwrap_or(jet.speed),
            "rate" => jet.rate = value().unwrap_or(jet.rate),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use modkit_core::Entity;

    pub(crate) fn world(class: &str, keys: &[(&str, &str)]) -> World {
        World {
            entities: vec![Entity {
                properties: [("classname", class)]
                    .iter()
                    .chain(keys)
                    .map(|&(k, v)| (k.into(), v.into()))
                    .collect(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn spawn_reads_keys_with_server_defaults() {
        let mut jets = SteamJets::default();
        jets.spawn(&world(
            "env_steam",
            &[("Speed", "120"), ("spawnflags", "1")],
        ));
        let jet = &jets.jets[&0];
        assert_eq!(
            jet.kind,
            Kind::Steam {
                emissive: true,
                face_left: false
            }
        );
        assert!(!jet.emit);
        assert_eq!((jet.speed, jet.rate, jet.roll_speed), (120., 0., 8.));
        assert_eq!(jet.color, Vec3::ONE);
        jets.spawn(&world(
            "env_smokestack",
            &[
                ("InitialState", "1"),
                ("WindAngle", "90"),
                ("WindSpeed", "10"),
                ("SmokeMaterial", "particle/SmokeStack.vmt"),
            ],
        ));
        let stack = &jets.jets[&0];
        assert!(stack.emit && stack.color == Vec3::ZERO);
        assert_eq!(stack.material, SMOKESTACK_MATERIAL);
        assert!(stack.wind.distance(Vec3::new(0., 10., 0.)) < 1e-4);
        jets.spawn(&world("env_steam", &[("Type", "1")]));
        assert!(jets.jets.is_empty(), "heatwave steam is not drawn");
        jets.spawn(&world("env_steamjet", &[]));
        assert!(matches!(
            jets.jets[&0].kind,
            Kind::Steam {
                face_left: true,
                ..
            }
        ));
    }

    #[test]
    fn inputs_switch_and_set_values() {
        let mut jets = SteamJets::default();
        jets.spawn(&world("env_steam", &[]));
        assert!(jets.input(0, "turnon", ""));
        assert!(jets.jets[&0].emit);
        assert!(jets.input(0, "toggle", ""));
        assert!(!jets.jets[&0].emit);
        assert!(jets.input(0, "speed", "64"));
        assert!(jets.input(0, "jetlength", "128"));
        assert_eq!((jets.jets[&0].speed, jets.jets[&0].jet_length), (64., 128.));
        assert!(!jets.input(0, "bogus", ""));
        assert!(!jets.input(1, "turnon", ""));
    }
}
