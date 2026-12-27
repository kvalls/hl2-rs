//! What shines: the lights the map's compiler recorded and the `light` entities an extension
//! adds, with the falloff the compiler gives them (Source SDK `utils/vrad/lightmap.cpp`).

use crate::circuits;
use glam::Vec3;
use modkit_core::lighting::{EmitType, WorldLight};
use modkit_core::{Entity, World};

/// Light too faint to look for.
const FAINT: f32 = 1e-4;

#[derive(Clone)]
enum Shape {
    /// Parallel light from the sky, its rays spread by up to this much.
    Sun {
        spread: f32,
    },
    /// A lit face.
    Area,
    Point(Falloff),
    Spot {
        falloff: Falloff,
        inner: f32,
        outer: f32,
        exponent: f32,
    },
}

/// One over a quadratic of the distance, which stops growing at `cap`; with a `fade`, it goes
/// from all to nothing between two distances.
#[derive(Clone, Copy, Debug)]
struct Falloff {
    /// Constant, linear and quadratic.
    terms: [f32; 3],
    cap: f32,
    fade: Option<(f32, f32)>,
}

impl Falloff {
    /// Half at `half`, 1/256 at `none`, as the compiler solves it.
    fn between(half: f32, none: f32) -> Self {
        let none = if none < half { 2. * half } else { none };
        let mut terms = [1., 0., 0.];
        // Where the curve would first grow brighter, the middle point moves to the straight line.
        for step in 0..=20 {
            let toward = step as f32 * 0.05;
            let line = 1. + 255. * half / none;
            let middle = 2. + (line - 2.) * toward;
            let quadratic = ((256. - 1.) / none - (middle - 1.) / half) / (none - half).max(1e-3);
            let linear = (middle - 1.) / half - quadratic * half;
            terms = [1., linear, quadratic];
            if 2. * quadratic + linear >= 0. {
                break;
            }
        }
        // Half stays at half, whatever the curve needed.
        let at_half = terms[0] + half * (terms[1] + half * terms[2]);
        let terms = terms.map(|t| t * 2. / at_half);
        let turns = -terms[1] / (2. * terms[2]);
        match terms[2] != 0. && turns > 0. {
            true => Self {
                terms,
                cap: turns,
                fade: Some((turns, 10. * turns)),
            },
            false => Self {
                terms,
                cap: f32::MAX,
                fade: None,
            },
        }
    }
    fn at(&self, distance: f32) -> f32 {
        let d = distance.max(1.).min(self.cap);
        let [constant, linear, quadratic] = self.terms;
        let light = 1. / (constant + d * (linear + d * quadratic));
        let Some((from, to)) = self.fade else {
            return light;
        };
        let t = 1. - ((distance - from) / (to - from)).clamp(0., 1.);
        light * t * t * t * (t * (t * 6. - 15.) + 10.)
    }
}

#[derive(Clone)]
pub(super) struct Light {
    shape: Shape,
    pub(super) origin: Vec3,
    /// The way it shines.
    normal: Vec3,
    color: Vec3,
    /// It ends here; 0: nowhere.
    radius: f32,
    /// An extension's: the map's own light has none of it.
    pub(super) added: bool,
    /// The style that scales it, of an extension's that can be switched; else 0.
    pub(super) style: u16,
}

/// Light arriving at a point: the way to its source and its strength square on.
pub(super) struct Ray {
    pub(super) toward: Vec3,
    pub(super) color: Vec3,
    /// Where it comes from; `None`: the sky.
    pub(super) source: Option<Vec3>,
}

impl Light {
    /// A light of the compiler's record; switchable ones are not part of the plain light.
    fn recorded(light: &WorldLight, spread: f32) -> Option<Self> {
        let falloff = Falloff {
            terms: light.attenuation,
            cap: f32::MAX,
            fade: None,
        };
        let shape = match light.kind {
            EmitType::Sky => Shape::Sun { spread },
            EmitType::Surface => Shape::Area,
            EmitType::Point => Shape::Point(falloff),
            EmitType::Spot => Shape::Spot {
                falloff,
                inner: light.stopdot,
                outer: light.stopdot2,
                exponent: light.exponent,
            },
            EmitType::Quake | EmitType::SkyAmbient => return None,
        };
        (light.style == 0).then_some(Self {
            shape,
            origin: light.origin,
            normal: light.normal,
            color: light.intensity,
            radius: light.radius,
            added: false,
            style: 0,
        })
    }

    /// A `light` entity with distances for half and for no light.
    fn of_entity(entity: &Entity) -> Option<Self> {
        let number = |key: &str| entity.get(key)?.trim().parse::<f32>().ok();
        if !circuits::is_light(entity) {
            return None;
        }
        let mut light = entity
            .get("_light")?
            .split_whitespace()
            .map(str::parse::<f32>);
        let mut next = || light.next()?.ok();
        let (color, strength) = ([next()?, next()?, next()?], next()?);
        let half = number("_fifty_percent_distance").filter(|&d| d > 0.)?;
        let none = number("_zero_percent_distance").unwrap_or(0.);
        let falloff = Falloff::between(half, none);
        let (shape, normal) = match entity.class() {
            "light_spot" => cone(entity, falloff),
            _ => (Shape::Point(falloff), Vec3::NEG_Z),
        };
        Some(Self {
            shape,
            origin: entity.origin(),
            normal,
            color: Vec3::from(color.map(|c| (c / 255.).powf(2.2))) * strength / 255.,
            radius: 0.,
            added: true,
            style: circuits::style(entity).unwrap_or(0),
        })
    }

    pub(super) fn is_sun(&self) -> bool {
        matches!(self.shape, Shape::Sun { .. })
    }

    /// The most light it gives at `p`, on a face turned to it with nothing in the way.
    pub(super) fn brightest(&self, p: Vec3) -> f32 {
        let arrives = self.arrive(p, (0., 0.));
        arrives.map_or(0., |ray| ray.color.max_element())
    }

    /// The light at `p`, if any would arrive there with nothing in the way. `part` (0 to 1 each)
    /// picks a point of a sun that has a size.
    pub(super) fn arrive(&self, p: Vec3, part: (f32, f32)) -> Option<Ray> {
        if let Shape::Sun { spread } = self.shape {
            let (a, b) = self.normal.any_orthonormal_pair();
            let (sin, cos) = (part.1 * std::f32::consts::TAU).sin_cos();
            let off = (a * cos + b * sin) * spread * part.0.sqrt();
            return Some(Ray {
                toward: (off - self.normal).normalize(),
                color: self.color,
                source: None,
            });
        }
        let way = self.origin - p;
        let distance = way.length();
        if self.radius > 0. && distance > self.radius {
            return None;
        }
        let toward = way / distance.max(1e-3);
        let facing = -toward.dot(self.normal);
        let strength = match &self.shape {
            Shape::Sun { .. } => return None,
            Shape::Area => facing / (distance * distance).max(1.),
            Shape::Point(falloff) => falloff.at(distance),
            Shape::Spot {
                falloff,
                inner,
                outer,
                exponent,
            } => {
                if facing <= *outer {
                    return None;
                }
                let edge = ((facing - outer) / (inner - outer).max(1e-6)).min(1.);
                let edge = match *exponent {
                    0. | 1. => edge,
                    e => edge.powf(e),
                };
                falloff.at(distance) * facing * edge
            }
        };
        let color = self.color * strength;
        (color.max_element() > FAINT).then_some(Ray {
            toward,
            color,
            source: Some(self.origin),
        })
    }
}

/// The shape and way of a `light_spot`: its pitch, yaw and roll, and the degrees from the
/// middle where it starts to fade and ends.
fn cone(entity: &Entity, falloff: Falloff) -> (Shape, Vec3) {
    let number = |key: &str| entity.get(key).and_then(|v| v.trim().parse::<f32>().ok());
    let cos = |key: &str, own: f32| number(key).unwrap_or(own).to_radians().cos();
    let angles = entity.get("angles").and_then(modkit_core::parse_vec3);
    let angles = angles.unwrap_or(Vec3::new(90., 0., 0.));
    let (pitch, yaw) = (angles.x.to_radians(), angles.y.to_radians());
    let way = Vec3::new(
        pitch.cos() * yaw.cos(),
        pitch.cos() * yaw.sin(),
        -pitch.sin(),
    );
    let shape = Shape::Spot {
        falloff,
        inner: cos("_inner_cone", 30.),
        outer: cos("_cone", 45.),
        exponent: number("_exponent").unwrap_or(1.),
    };
    (shape, way)
}

/// The lights of the map, of the files before and of the entities from `added` on, and the light
/// of the open sky.
pub(super) fn all(world: &World, added: usize) -> (Vec<Light>, Vec3) {
    let sun = world
        .entities
        .iter()
        .find(|e| e.class() == "light_environment");
    let spread = sun.and_then(|e| e.get("SunSpreadAngle")?.trim().parse::<f32>().ok());
    let spread = spread.unwrap_or(0.).to_radians().sin();
    let recorded = world.lighting.as_deref().map_or(&[][..], |l| &l.lights);
    let sky = recorded.iter().filter(|l| l.kind == EmitType::SkyAmbient);
    let sky = sky.map(|l| l.intensity).sum();
    let lights = recorded.iter().filter_map(|l| Light::recorded(l, spread));
    // Those the compiler knew are in its record, or are switched and not part of the plain light.
    let known = |e: &Entity| {
        let style = e.get("style").is_some_and(|s| s.trim() != "0");
        style
            || recorded
                .iter()
                .any(|l| l.origin.distance_squared(e.origin()) < 1.)
    };
    let entities = world.entities.iter().enumerate();
    let entities = entities.filter(|(i, e)| *i >= added || circuits::is_light(e) && !known(e));
    let entities = entities.filter_map(|(i, e)| {
        Some(Light {
            added: i >= added,
            ..Light::of_entity(e)?
        })
    });
    (
        lights.chain(entities.filter(|l| l.style == 0)).collect(),
        sky,
    )
}

/// The lights that extensions' styles switch, by style: those there before `added` too.
pub(super) fn switched(world: &World, added: usize) -> Vec<Light> {
    let entities = world.entities.iter().enumerate();
    let own = entities.filter(|(_, e)| circuits::style(e).is_some());
    let lights = own.filter_map(|(i, e)| {
        Some(Light {
            added: i >= added,
            ..Light::of_entity(e)?
        })
    });
    let mut lights: Vec<_> = lights.collect();
    lights.sort_by_key(|l| l.style);
    lights
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lamp_is_half_as_bright_at_one_distance_and_almost_out_at_the_other() {
        for (half, none) in [(96., 280.), (160., 420.), (100., 4000.)] {
            let falloff = Falloff::between(half, none);
            assert!(
                (falloff.at(half) - 0.5).abs() < 0.01,
                "{half} {none}: {falloff:?}"
            );
            assert!(
                falloff.at(none) < 0.1,
                "{half} {none}: {}",
                falloff.at(none)
            );
            let steps = (1..200).map(|d| falloff.at(d as f32 * none / 100.));
            assert!(steps.is_sorted_by(|a, b| a >= b), "{half} {none}");
        }
    }
}
