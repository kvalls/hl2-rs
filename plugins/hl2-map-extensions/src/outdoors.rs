//! What a map file says of the outdoors: the 2D sky, the disc of the sun, fog, and which way
//! shadows fall. The map's own entities say it to the game, so they are what is changed here; no
//! light is made anew.

use crate::fixtures::set;
use crate::live::Check;
use glam::Vec3;
use modkit_core::{Entity, World, lighting::EmitType, parse_vec3};
use serde::{Deserialize, Deserializer, de::Error};
use serde_json::{Map, Value};

/// The keys of a map file and of a style.
pub(crate) const KEYS: [&str; 3] = ["skybox", "sun", "fog"];
/// Farther from the light in the map than this many degrees, the sun is seen to be elsewhere.
const APART: f32 = 15.;
/// The flattest shadows of the installed maps, in degrees; flatter ones would leave the ground.
const LOWEST: f32 = 15.;

/// These keys as a file or a style has them: `null` takes one back to what the map has.
pub(crate) type Keys = Map<String, Value>;

/// Lays `over` on `keys`: what it names counts, inside of `{ }` too.
pub(crate) fn lay(keys: &mut Keys, over: &Keys) {
    for (key, value) in over {
        match value {
            Value::Null => {
                keys.remove(key);
            }
            Value::Object(inner) => {
                let under = keys.entry(key.clone()).or_insert(Value::Null);
                if !under.is_object() {
                    *under = Value::Object(Map::new());
                }
                lay(under.as_object_mut().expect("just made one"), inner);
            }
            _ => {
                keys.insert(key.clone(), value.clone());
            }
        }
    }
}

/// What the keys come to.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Outdoors {
    skybox: Option<String>,
    #[serde(default)]
    sun: Option<Sun>,
    #[serde(default)]
    fog: Part<Fog>,
}

/// A thing that a file changes, takes out with `false`, or does not name.
#[derive(Clone, Debug, Default, PartialEq)]
enum Part<T> {
    #[default]
    Same,
    Out,
    Set(T),
}

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for Part<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        match Value::deserialize(from)? {
            Value::Null => Ok(Self::Same),
            Value::Bool(false) => Ok(Self::Out),
            keys @ Value::Object(_) => serde_json::from_value(keys)
                .map(Self::Set)
                .map_err(D::Error::custom),
            other => Err(D::Error::custom(format!(
                "{other} is neither false nor {{ }}"
            ))),
        }
    }
}

/// Where the sun is: the yaw its light goes to and its height, both in degrees, as a
/// `light_environment` has them.
type Position = [f32; 2];

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sun {
    position: Option<Position>,
    #[serde(default)]
    disc: Part<Disc>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Disc {
    material: Option<String>,
    color: Option<[u8; 3]>,
    size: Option<f32>,
    brightness: Option<f32>,
    position: Option<Position>,
    #[serde(default)]
    glare: Part<Glare>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Glare {
    material: Option<String>,
    color: Option<[u8; 3]>,
    size: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fog {
    color: Option<[u8; 3]>,
    /// What it is looking the other way; the way itself stays that of the map.
    color2: Option<[u8; 3]>,
    start: Option<f32>,
    end: Option<f32>,
    density: Option<f32>,
    /// That of the 3D skybox.
    #[serde(default)]
    sky: Part<Box<Fog>>,
}

fn within(what: &str, value: Option<f32>, low: f32, high: f32) -> Result<(), String> {
    match value.is_none_or(|v| (low..=high).contains(&v)) {
        true => Ok(()),
        false => Err(format!("{what}: from {low} to {high}")),
    }
}

impl Outdoors {
    /// Reads keys, and refuses values that mean nothing.
    pub(crate) fn read(keys: &Keys) -> Result<Self, String> {
        for (key, value) in keys {
            // One at a time, so that an error names where it is.
            let one = Map::from_iter([(key.clone(), value.clone())]);
            let one: Self =
                serde_json::from_value(one.into()).map_err(|e| format!("{key}: {e}"))?;
            one.check().map_err(|e| format!("{key}: {e}"))?;
        }
        serde_json::from_value(keys.clone().into()).map_err(|e| e.to_string())
    }

    fn check(&self) -> Result<(), String> {
        if self.skybox.as_ref().is_some_and(|s| s.trim().is_empty()) {
            return Err("no name".into());
        }
        let height = |at: Option<Position>| within("height", at.map(|at| at[1]), -90., 90.);
        if let Some(sun) = &self.sun {
            height(sun.position)?;
            if let Part::Set(disc) = &sun.disc {
                height(disc.position)?;
                within("size", disc.size, 0., 255.)?;
                within("brightness", disc.brightness, 0., 100.)?;
                if let Part::Set(glare) = &disc.glare {
                    within("glare: size", glare.size, 0., 255.)?;
                }
            }
        }
        if let Part::Set(fog) = &self.fog {
            within("density", fog.density, 0., 1.)?;
            if let Part::Set(sky) = &fog.sky {
                within("sky: density", sky.density, 0., 1.)?;
                if sky.sky != Part::Same {
                    return Err("sky: it has no sky of its own".into());
                }
            }
        }
        Ok(())
    }

    /// Refuses a sky and sprites that are not there.
    pub(crate) fn check_materials(&self, check: &Check) -> Result<(), String> {
        if let Some(sky) = &self.skybox {
            let (kind, first) = match is_material(sky) {
                true => ("material", sky.clone()),
                false => ("sky", format!("skybox/{sky}rt")),
            };
            check(&first).map_err(|_| format!("skybox: there is no {kind} {sky}"))?;
        }
        let disc = self.sun.iter().filter_map(|sun| match &sun.disc {
            Part::Set(disc) => Some(disc),
            _ => None,
        });
        for disc in disc {
            let glare = match &disc.glare {
                Part::Set(glare) => glare.material.as_deref(),
                _ => None,
            };
            for sprite in disc.material.as_deref().into_iter().chain(glare) {
                let name = sprite.trim_end_matches(".spr").trim_end_matches(".vmt");
                check(name).map_err(|e| format!("sun: disc: {e}"))?;
            }
        }
        Ok(())
    }

    /// Changes the entities of a map; counts them, and says what is odd about it.
    pub(crate) fn apply(&self, world: &mut World) -> (usize, Vec<String>) {
        let (mut edits, mut notes) = (0, Vec::new());
        if let Some(sky) = &self.skybox {
            let key = match is_material(sky) {
                true => "skymaterial",
                false => "skyname",
            };
            for own in of_class(world, "worldspawn") {
                set(own, key, sky);
                edits += 1;
            }
        }
        if let Some(sun) = &self.sun {
            edits += sun.apply(world, &mut notes);
        }
        edits += self.fog.apply(world, &mut notes);
        (edits, notes)
    }

    /// Where the file says the sun is.
    #[cfg(feature = "bevy")]
    pub(crate) fn position(&self) -> Option<Position> {
        self.sun.as_ref()?.position
    }
}

/// Whether a sky is one material for all six sides: those stand in a folder, skies are names.
fn is_material(sky: &str) -> bool {
    sky.contains(['/', '\\'])
}

fn of_class<'a>(world: &'a mut World, class: &'a str) -> impl Iterator<Item = &'a mut Entity> {
    let entities = world.entities.iter_mut();
    entities.filter(move |e| e.class() == class)
}

fn color([r, g, b]: [u8; 3]) -> String {
    format!("{r} {g} {b}")
}

/// Sets those of the values that are named.
fn put(entity: &mut Entity, values: &[(&str, Option<String>)]) {
    for (key, value) in values {
        if let Some(value) = value {
            set(entity, key, value);
        }
    }
}

fn text(value: Option<f32>) -> Option<String> {
    value.map(|v| v.to_string())
}

/// The way to a sun there.
fn towards([yaw, height]: Position) -> Vec3 {
    let (rise, flat) = height.to_radians().sin_cos();
    let (y, x) = yaw.to_radians().sin_cos();
    Vec3::new(-flat * x, -flat * y, rise)
}

fn position(towards: Vec3) -> Position {
    let round = |degrees: f32| (degrees * 10.).round() / 10. + 0.;
    let yaw = (-towards.y).atan2(-towards.x).to_degrees();
    [
        round(yaw).rem_euclid(360.),
        round(towards.z.clamp(-1., 1.).asin().to_degrees()),
    ]
}

/// The ways to the suns whose light was compiled into the map.
fn lights(world: &World) -> impl Iterator<Item = Vec3> {
    let lights = world.lighting.iter().flat_map(|l| &l.lights);
    let suns = lights.filter(|l| l.kind == EmitType::Sky);
    suns.map(|l| -l.normal.normalize_or_zero())
}

impl Sun {
    fn apply(&self, world: &mut World, notes: &mut Vec<String>) -> usize {
        let mut edits = 0;
        if let Some(at) = self.position {
            let way = towards(at);
            let apart = lights(world).map(|light| light.angle_between(way).to_degrees());
            let apart = apart.fold(f32::INFINITY, f32::min);
            if apart.is_finite() && apart > APART {
                notes.push(format!(
                    "map_ext: the sun is {apart:.0} degrees from where the light in the map comes from, which stays as it is"
                ));
            }
            edits += turn_shadows(world, at, notes);
        }
        let mut at = self.position;
        if let Part::Set(disc) = &self.disc {
            at = disc.position.or(at);
            if of_class(world, "env_sun").next().is_none() {
                at = at.or_else(|| lights(world).next().map(position));
                at = at.or(Some([0., 45.]));
                let own = [("classname", "env_sun"), ("overlaysize", "-1")];
                world.entities.push(Entity {
                    properties: own.map(|(k, v)| (k.to_owned(), v.to_owned())).into(),
                });
            }
        }
        for sun in of_class(world, "env_sun") {
            if let Some([yaw, height]) = at {
                sun.properties
                    .retain(|(key, _)| !key.eq_ignore_ascii_case("angle"));
                set(sun, "use_angles", "1");
                set(sun, "angles", &format!("{} {yaw} 0", -height));
                set(sun, "pitch", &(-height).to_string());
            }
            match &self.disc {
                Part::Same => {}
                Part::Out => ["size", "overlaysize"]
                    .iter()
                    .for_each(|key| set(sun, key, "0")),
                Part::Set(disc) => disc.apply(sun),
            }
            edits += 1;
        }
        edits
    }
}

/// Has shadows fall away from a sun there. Maps let them fall steeper than their light, so that
/// they stay on the ground beside what casts them: such a slant is kept, and one that is that of
/// the light follows the sun. Where the sun is that of the map, so are its shadows.
fn turn_shadows(world: &mut World, at: Position, notes: &mut Vec<String>) -> usize {
    let way = towards(at);
    if lights(world).any(|light| light.angle_between(way) < 1f32.to_radians()) {
        return 0;
    }
    let [yaw, height] = at;
    let lights: Vec<Position> = lights(world).map(position).collect();
    let mut turned = 0;
    for shadows in of_class(world, "shadow_control") {
        let slant = shadows.get("angles").and_then(parse_vec3).map(|a| a.x);
        // Without angles, or with none but zeros, it is one of the engine's own.
        let slant = slant.filter(|slant| *slant != 0.).unwrap_or(80.);
        let of_light = lights.iter().any(|light| (light[1] - slant).abs() < 1.);
        let slant = if of_light { height.max(LOWEST) } else { slant };
        set(shadows, "angles", &format!("{slant} {yaw} 0"));
        turned += 1;
    }
    if turned == 0 {
        notes.push("map_ext: sun: this map sets no shadows (shadow_control), so theirs stay straight below things".into());
    }
    turned
}

impl Disc {
    fn apply(&self, sun: &mut Entity) {
        put(
            sun,
            &[
                ("material", self.material.clone()),
                ("rendercolor", self.color.map(color)),
                ("size", text(self.size)),
                ("HDRColorScale", text(self.brightness)),
            ],
        );
        match &self.glare {
            Part::Same => {}
            Part::Out => set(sun, "overlaysize", "0"),
            Part::Set(glare) => put(
                sun,
                &[
                    ("overlaymaterial", glare.material.clone()),
                    ("overlaycolor", glare.color.map(color)),
                    ("overlaysize", text(glare.size)),
                ],
            ),
        }
    }
}

impl Part<Fog> {
    fn apply(&self, world: &mut World, notes: &mut Vec<String>) -> usize {
        let (near, sky) = match self {
            Self::Same => return 0,
            Self::Out => (Self::Out, Self::Out),
            Self::Set(fog) => (
                Self::Set(fog.clone()),
                match &fog.sky {
                    Part::Same => Self::Same,
                    Part::Out => Self::Out,
                    Part::Set(sky) => Self::Set((**sky).clone()),
                },
            ),
        };
        const NEAR: &str = "env_fog_controller";
        let sets = matches!(&near, Self::Set(fog) if fog.is_some());
        if sets && of_class(world, NEAR).next().is_none() {
            world.entities.push(Entity {
                properties: vec![("classname".into(), NEAR.into())],
            });
        }
        let mut edits = 0;
        for (class, fog) in [(NEAR, near), ("sky_camera", sky)] {
            let mut own = of_class(world, class).peekable();
            if class != NEAR && own.peek().is_none() && matches!(fog, Self::Set(_)) {
                notes.push("map_ext: fog: this map has no 3D skybox, so sky does nothing".into());
            }
            edits += own.map(|e| usize::from(fog.fill(e))).sum::<usize>();
        }
        edits
    }

    fn fill(&self, entity: &mut Entity) -> bool {
        match self {
            Self::Set(fog) if fog.is_some() => {
                // One colour alone is that whichever way one looks.
                let blend = fog.color2.map(|_| "1").or(fog.color.map(|_| "0"));
                set(entity, "fogenable", "1");
                put(
                    entity,
                    &[
                        ("fogcolor", fog.color.map(color)),
                        ("fogcolor2", fog.color2.map(color)),
                        ("fogblend", blend.map(str::to_owned)),
                        ("fogstart", text(fog.start)),
                        ("fogend", text(fog.end)),
                        ("fogmaxdensity", text(fog.density)),
                    ],
                );
            }
            Self::Out => set(entity, "fogenable", "0"),
            _ => return false,
        }
        true
    }
}

impl Fog {
    /// Whether it says anything of itself, and not of the skybox alone.
    fn is_some(&self) -> bool {
        self.color.is_some()
            || self.color2.is_some()
            || self.start.is_some()
            || self.end.is_some()
            || self.density.is_some()
    }
}

/// The lines of `map_ext style`: the sky, sun and fog of the running map as keys to start from;
/// `at` is where the file has the sun.
#[cfg(feature = "bevy")]
pub(crate) fn report(world: &World, at: Option<Position>) -> Vec<String> {
    let of = |class: &str| world.entities.iter().find(|e| e.class() == class);
    let number = |e: &Entity, key: &str, default: f32| {
        let value = e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
        value.unwrap_or(default)
    };
    let rgb = |e: &Entity, key: &str| {
        let own = e.get(key).unwrap_or("255 255 255").split_whitespace();
        format!("[{}]", own.take(3).collect::<Vec<_>>().join(", "))
    };
    let sprite = |e: &Entity, key: &str| {
        let own = e.get(key).filter(|m| !m.is_empty());
        let own = own.unwrap_or("sprites/light_glow02_add_noz");
        format!(
            "{:?}",
            own.trim_end_matches(".spr").trim_end_matches(".vmt")
        )
    };
    let mut lines = vec!["map_ext style: this map as keys of its file or of a style".to_owned()];
    let sky = of("worldspawn").and_then(|e| e.get("skymaterial").or(e.get("skyname")));
    if let Some(sky) = sky {
        lines.push(format!("  \"skybox\": {sky:?},"));
    }
    let light = at.or_else(|| lights(world).next().map(position));
    let light = light.map(|at| format!("\"position\": {at:?}"));
    let disc = of("env_sun").map(|e| {
        let size = number(e, "size", 16.);
        let outer = number(e, "overlaysize", -1.);
        let glare = match outer == 0. {
            true => "false".to_owned(),
            false => format!(
                "{{ \"material\": {}, \"color\": {}, \"size\": {} }}",
                sprite(e, "overlaymaterial"),
                rgb(e, match e.get("overlaycolor") {
                    None | Some("0 0 0" | "") => "rendercolor",
                    Some(_) => "overlaycolor",
                }),
                if outer < 0. { size } else { outer },
            ),
        };
        let own = |key: &str| e.get(key).and_then(parse_vec3).unwrap_or_default();
        let either = |a: f32, b: f32| if a == 0. { b } else { a };
        let yaw = either(number(e, "angle", 0.), own("angles").y);
        let height = 0. - either(number(e, "pitch", 0.), own("angles").x);
        format!(
            "\"disc\": {{ \"position\": [{yaw:?}, {height:?}], \"material\": {}, \"color\": {}, \"size\": {size}, \"brightness\": {}, \"glare\": {glare} }}",
            sprite(e, "material"),
            rgb(e, "rendercolor"),
            number(e, "HDRColorScale", 1.),
        )
    });
    let sun: Vec<String> = light.into_iter().chain(disc).collect();
    if !sun.is_empty() {
        lines.push(format!("  \"sun\": {{ {} }},", sun.join(", ")));
    }
    let fog = |e: &Entity| {
        let second = match number(e, "fogblend", 0.) != 0. {
            true => format!(" \"color2\": {},", rgb(e, "fogcolor2")),
            false => String::new(),
        };
        format!(
            "\"color\": {},{second} \"start\": {}, \"end\": {}, \"density\": {}",
            rgb(e, "fogcolor"),
            number(e, "fogstart", 500.),
            number(e, "fogend", 2000.),
            number(e, "fogmaxdensity", 1.),
        )
    };
    let on = |e: &&Entity| number(e, "fogenable", 0.) != 0.;
    let near = of("env_fog_controller").filter(on).map(&fog);
    let sky = of("sky_camera")
        .filter(on)
        .map(|e| format!("\"sky\": {{ {} }}", fog(e)));
    let fog: Vec<String> = near.into_iter().chain(sky).collect();
    lines.push(match fog.is_empty() {
        true => "  \"fog\": false".to_owned(),
        false => format!("  \"fog\": {{ {} }}", fog.join(", ")),
    });
    lines
}
