//! The optional effects of a lamp, made of what the map's own lamps use: a light shaft
//! (`point_spotlight`), a glow (`env_sprite`), a halo (`env_lightglow`), sparks as it breaks
//! (`env_spark`), a flicker pattern and light in a cone (`light_spot`).

use crate::circuits;
use glam::Vec3;
use modkit_core::Entity;
use serde::de::{DeserializeOwned, Error};
use serde::{Deserialize, Deserializer};

/// The key of a light whose pattern gives it a layer of its own.
pub(crate) const PATTERNED: &str = "_patterned";
/// The colour a halo has while lit.
pub(crate) const COLOR: &str = "_color";
/// The map's own flicker, style 1 (Source SDK `game/server/world.cpp`).
const FLICKER: &str = "mmnmmommommnonmmonqnmmo";
const GLOW_SPRITE: &str = "sprites/light_glow03.spr";

/// An effect as written: `true` for its defaults, `false` for none, or its settings.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect<T> {
    Off,
    On(T),
}

impl<T> Effect<T> {
    fn get(&self) -> Option<&T> {
        match self {
            Self::Off => None,
            Self::On(own) => Some(own),
        }
    }
}

impl<'de, T: DeserializeOwned + Default> Deserialize<'de> for Effect<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        match serde_json::Value::deserialize(from)? {
            serde_json::Value::Bool(false) => Ok(Self::Off),
            serde_json::Value::Bool(true) => Ok(Self::On(T::default())),
            own @ serde_json::Value::Object(_) => {
                T::deserialize(own).map(Self::On).map_err(D::Error::custom)
            }
            _ => Err(D::Error::custom("an effect is true, false or its settings")),
        }
    }
}

/// A light shaft from the lamp, along the normal of its surface unless `angles` says otherwise.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Beam {
    pub color: Option<[f32; 3]>,
    pub brightness: Option<f32>,
    pub length: Option<f32>,
    pub width: Option<f32>,
    pub angles: Option<[f32; 3]>,
}

/// A sprite on the lamp; `brightness` 0 to 255, `size` a scale of its picture.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Glow {
    pub color: Option<[f32; 3]>,
    pub brightness: Option<f32>,
    pub size: Option<f32>,
}

/// A halo around the lamp that keeps its size on screen.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Halo {
    pub color: Option<[f32; 3]>,
    /// As strong as this share of `color`.
    pub brightness: Option<f32>,
    pub size: Option<f32>,
}

/// What flies as the lamp breaks.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sparks {
    pub magnitude: Option<u32>,
    pub trail: Option<u32>,
}

/// Light in a cone about the normal of the lamp's surface, or `angles`; `inner` and `outer` are
/// degrees from its middle.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Cone {
    pub inner: Option<f32>,
    pub outer: Option<f32>,
    pub exponent: Option<f32>,
    pub angles: Option<[f32; 3]>,
}

/// `true` for the map's flicker, or a pattern of letters, `a` dark to `z` twice as bright.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern(pub Option<String>);

impl<'de> Deserialize<'de> for Pattern {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let letters = |p: &str| !p.is_empty() && p.bytes().all(|c| c.is_ascii_lowercase());
        match serde_json::Value::deserialize(from)? {
            serde_json::Value::Bool(false) => Ok(Self(None)),
            serde_json::Value::Bool(true) => Ok(Self(Some(FLICKER.to_owned()))),
            serde_json::Value::String(own) if letters(&own) => Ok(Self(Some(own))),
            _ => Err(D::Error::custom(
                "pattern: true, false or letters a to z, a dark and m normal",
            )),
        }
    }
}

/// The effects of a lamp, in its descriptor and where it is placed; the placed ones win, each
/// as a whole.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Effects {
    pub beam: Option<Effect<Beam>>,
    pub glow: Option<Effect<Glow>>,
    pub halo: Option<Effect<Halo>>,
    pub sparks: Option<Effect<Sparks>>,
    pub pattern: Option<Pattern>,
    pub cone: Option<Effect<Cone>>,
}

/// What a lamp's effects are built from.
pub(crate) struct Lamp<'a> {
    pub name: &'a str,
    pub origin: Vec3,
    /// The colour of its light.
    pub color: [f32; 3],
    /// Out of its surface.
    pub normal: Vec3,
}

impl Effects {
    pub(crate) fn under(&self, placed: &Effects) -> Effects {
        macro_rules! own {
            ($($key:ident),*) => {
                Effects { $($key: placed.$key.clone().or_else(|| self.$key.clone())),* }
            };
        }
        own!(beam, glow, halo, sparks, pattern, cone)
    }

    pub(crate) fn pattern(&self) -> Option<&str> {
        self.pattern.as_ref()?.0.as_deref()
    }

    /// Whether it asks for anything.
    pub(crate) fn any(&self) -> bool {
        self.beam.as_ref().is_some_and(|e| e.get().is_some())
            || self.glow.as_ref().is_some_and(|e| e.get().is_some())
            || self.halo.as_ref().is_some_and(|e| e.get().is_some())
            || self.sparks()
            || self.pattern().is_some()
            || self.cone.as_ref().is_some_and(|e| e.get().is_some())
    }

    pub(crate) fn sparks(&self) -> bool {
        self.sparks.as_ref().is_some_and(|e| e.get().is_some())
    }

    /// Makes the lamp's `light` and `light_dynamic` what the cone and the pattern say.
    pub(crate) fn shape(&self, lights: &mut [Entity; 2], normal: Vec3) {
        let [light, dynamic] = lights;
        if let Some(cone) = self.cone.as_ref().and_then(Effect::get) {
            let outer = cone.outer.unwrap_or(45.).clamp(1., 89.);
            let inner = cone.inner.unwrap_or(outer * 2. / 3.).clamp(0., outer);
            let angles = cone.angles.map_or_else(|| angles(normal), text);
            set(light, "classname", "light_spot".into());
            for entity in [light, dynamic] {
                set(entity, "angles", angles.clone());
                set(entity, "_inner_cone", inner.to_string());
                set(entity, "_cone", outer.to_string());
                set(entity, "_exponent", cone.exponent.unwrap_or(1.).to_string());
            }
        }
        let [light, _] = lights;
        if let Some(pattern) = self.pattern() {
            set(light, "pattern", pattern.to_owned());
            set(light, PATTERNED, "1".into());
        }
    }

    /// The entities of its effects, each named as a part of the lamp.
    pub(crate) fn entities(&self, lamp: &Lamp) -> Vec<Entity> {
        let origin = text(lamp.origin.to_array());
        let part = |part: circuits::Part, class: &str, keys: Vec<(&str, String)>| {
            let own = [
                ("classname", class.to_owned()),
                ("targetname", part.name(lamp.name)),
                ("origin", origin.clone()),
            ];
            let own = own.into_iter().chain(keys);
            Entity {
                properties: own.map(|(k, v)| (k.to_owned(), v)).collect(),
            }
        };
        let color = |own: Option<[f32; 3]>| own.unwrap_or(lamp.color).map(f32::round);
        let mut all = Vec::new();
        if let Some(beam) = self.beam.as_ref().and_then(Effect::get) {
            let keys = vec![
                ("rendercolor", text(color(beam.color))),
                ("HDRColorScale", beam.brightness.unwrap_or(0.7).to_string()),
                ("SpotlightLength", beam.length.unwrap_or(256.).to_string()),
                ("SpotlightWidth", beam.width.unwrap_or(64.).to_string()),
                (
                    "angles",
                    beam.angles.map_or_else(|| angles(lamp.normal), text),
                ),
                ("spawnflags", "1".into()),
            ];
            all.push(part(circuits::BEAM, "point_spotlight", keys));
        }
        if let Some(glow) = self.glow.as_ref().and_then(Effect::get) {
            let brightness = glow.brightness.unwrap_or(200.).clamp(0., 255.);
            let keys = vec![
                ("model", GLOW_SPRITE.to_owned()),
                // kRenderGlow: its size follows the distance, hidden behind walls.
                ("rendermode", "3".into()),
                ("renderfx", "14".into()),
                ("rendercolor", text(color(glow.color))),
                ("renderamt", brightness.to_string()),
                ("scale", glow.size.unwrap_or(0.5).to_string()),
                ("spawnflags", "1".into()),
            ];
            all.push(part(circuits::GLOW, "env_sprite", keys));
        }
        if let Some(halo) = self.halo.as_ref().and_then(Effect::get) {
            let strength = halo.brightness.unwrap_or(0.5).max(0.);
            let own = color(halo.color).map(|c| (c * strength).round().min(255.));
            let size = halo.size.unwrap_or(30.).to_string();
            let keys = vec![
                ("rendercolor", text(own)),
                (COLOR, text(own)),
                ("HorizontalGlowSize", size.clone()),
                ("VerticalGlowSize", size),
                ("MinDist", "64".into()),
                ("MaxDist", "384".into()),
                ("OuterMaxDist", "4000".into()),
                ("HDRColorScale", "0.5".into()),
                ("GlowProxySize", "8".into()),
            ];
            all.push(part(circuits::HALO, "env_lightglow", keys));
        }
        if let Some(sparks) = self.sparks.as_ref().and_then(Effect::get) {
            let keys = vec![
                ("Magnitude", sparks.magnitude.unwrap_or(2).to_string()),
                ("TrailLength", sparks.trail.unwrap_or(2).to_string()),
                ("MaxDelay", "0".into()),
                // Glows as it sparks.
                ("spawnflags", "128".into()),
            ];
            all.push(part(circuits::SPARKS, "env_spark", keys));
        }
        all
    }
}

fn set(entity: &mut Entity, key: &str, value: String) {
    crate::fixtures::set(entity, key, &value);
}

fn text([x, y, z]: [f32; 3]) -> String {
    format!("{x} {y} {z}")
}

/// The pitch, yaw and roll that face along `normal`.
fn angles(normal: Vec3) -> String {
    let pitch = (-normal.z.clamp(-1., 1.)).asin().to_degrees();
    let yaw = match normal.truncate().length_squared() > 1e-6 {
        true => normal.y.atan2(normal.x).to_degrees(),
        false => 0.,
    };
    text([pitch.round(), yaw.round(), 0.])
}

#[cfg(test)]
mod tests;
