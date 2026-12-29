//! A dynamic model's light over time (retail r_lightinterp): what a model shows approaches the
//! light at its place instead of jumping to it, so one that walks from shade into the sun, or is
//! lit by a muzzle flash, changes over a fraction of a second. Only the brightness of the lights
//! themselves is averaged: a lamp that flickers does so on the model as everywhere, and one that
//! is switched off is dark at once.
use super::{LightState, LightingData, ShaderLight, DYNAMIC_SOURCE, MAX_LOCAL_LIGHTS};
use glam::Vec3;

/// r_lightinterp's default: the difference that is left shrinks by e this many times a second.
const RATE: f64 = 5.;
/// The brightest an averaged ambient cube face gets.
const BRIGHTEST: f32 = 8.;
/// Below this color length a local light that no longer reaches the model is dropped.
const FADED: f32 = 1.;

#[derive(Clone, Debug)]
pub struct LightAverage {
    target: LightState,
    shown: LightState,
    at: f64,
    settled: bool,
}

impl LightAverage {
    /// A model's first light is shown at once.
    pub fn new(target: LightState, now: f64) -> Self {
        Self {
            shown: target.clone(),
            target,
            at: now,
            settled: true,
        }
    }
    pub fn follow(&mut self, target: &LightState) {
        if self.target != *target {
            self.target = target.clone();
            self.settled = false;
        }
    }
    pub fn shown(&self) -> &LightState {
        &self.shown
    }
    /// Whether the model shows its light in full, so another step changes nothing.
    pub fn settled(&self) -> bool {
        self.settled
    }
    /// Shows the light as of `now`. A model that was not drawn for a while catches up at once.
    pub fn advance(&mut self, now: f64, data: &LightingData) {
        let elapsed = (now - self.at).max(0.);
        if self.settled || elapsed == 0. {
            self.at = self.at.max(now);
            return;
        }
        self.at = now;
        let keep = (-RATE * elapsed).exp() as f32;
        let mut near = true;
        let mut toward = |to: Vec3, from: Vec3| {
            let left = (from - to) * keep;
            near &= left.abs().cmple(to.abs() * 0.01 + 1e-4).all();
            to + left
        };
        for (face, to) in self.shown.ambient.iter_mut().zip(self.target.ambient) {
            *face = toward(to, *face).clamp(Vec3::ZERO, Vec3::splat(BRIGHTEST));
        }
        let mut old = std::mem::take(&mut self.shown.lights);
        let mut sources = std::mem::take(&mut self.shown.sources);
        for (light, source) in self.target.lights.iter().zip(&self.target.sources) {
            let held = sources
                .iter()
                .zip(&old)
                .position(|(s, o)| s == source && same_place(*s, light, o));
            let from = held.map_or(Vec3::ZERO, |i| {
                sources.remove(i);
                old.remove(i).intensity
            });
            let intensity = toward(light.intensity, from);
            self.shown.lights.push(ShaderLight {
                intensity,
                ..light.clone()
            });
            self.shown.sources.push(*source);
        }
        for (light, source) in old.into_iter().zip(sources) {
            if light.intensity.length_squared() < FADED
                || self.shown.lights.len() == MAX_LOCAL_LIGHTS
            {
                continue;
            }
            near = false;
            self.shown.lights.push(ShaderLight {
                intensity: light.intensity * keep,
                strength: data.strength(source),
                ..light
            });
            self.shown.sources.push(source);
        }
        if near {
            self.shown = self.target.clone();
            self.settled = true;
        }
    }
}

/// Retail knows a light by its slot. Dynamic lights share one source here: what tells two of them
/// apart is their place, and one that moves between two frames moves a little.
fn same_place(source: usize, a: &ShaderLight, b: &ShaderLight) -> bool {
    source != DYNAMIC_SOURCE || a.position.distance_squared(b.position) < 64. * 64.
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lighting::{ShaderLightKind, WorldLight};

    fn state(ambient: f32, lights: &[(usize, f32)]) -> LightState {
        LightState {
            ambient: [Vec3::splat(ambient); 6],
            lights: lights
                .iter()
                .map(|(_, brightness)| ShaderLight {
                    kind: ShaderLightKind::Point,
                    intensity: Vec3::splat(*brightness),
                    strength: 1.,
                    position: Vec3::ZERO,
                    direction: Vec3::X,
                    attenuation: [0., 0., 1.],
                    exponent: 0.,
                    inner: 0.,
                    outer: 0.,
                })
                .collect(),
            sources: lights.iter().map(|(source, _)| *source).collect(),
            importance: vec![1.; lights.len()],
            ..Default::default()
        }
    }

    #[test]
    fn a_models_light_approaches_the_light_at_its_place() {
        let data = LightingData::default();
        let mut light = LightAverage::new(state(1., &[(3, 100.), (4, 50.)]), 10.);
        assert!(light.settled());
        light.follow(&state(0., &[(3, 200.), (7, 80.)]));
        light.advance(10., &data);
        assert_eq!(light.shown().ambient[0], Vec3::ONE, "no time has passed");
        light.advance(10.2, &data);
        let left = (-1f32).exp();
        let shown = light.shown();
        assert!((shown.ambient[5].x - left).abs() < 1e-5);
        let color = |source| {
            let at = shown.sources.iter().position(|s| *s == source).unwrap();
            shown.lights[at].color().x
        };
        assert!((color(3) - (200. - 100. * left)).abs() < 1e-3);
        // A new light comes up from nothing and one out of reach fades.
        assert!((color(7) - 80. * (1. - left)).abs() < 1e-3);
        assert!((color(4) - 50. * left).abs() < 1e-3);
        assert!(!light.settled());
        for step in 1..=200 {
            light.advance(10.2 + f64::from(step) * 0.015, &data);
        }
        assert!(light.settled());
        assert_eq!(*light.shown(), state(0., &[(3, 200.), (7, 80.)]));
        // Not drawn for a while: at its new place it shows that light at once.
        light.follow(&state(2., &[]));
        light.advance(60., &data);
        assert!((light.shown().ambient[0].x - 2.).abs() < 1e-3);
    }

    #[test]
    fn a_lamp_that_is_switched_off_is_dark_at_once_and_comes_up_when_it_is_on_again() {
        let mut data = crate::lighting::tests::split_world();
        let at = Vec3::new(10., 0., 0.);
        let lamp = crate::lighting::tests::point_light(Vec3::new(10., 0., 100.), 10_000.);
        data.lights = vec![WorldLight { style: 36, ..lamp }];
        let mut light = LightAverage::new(data.state_at(at), 10.);
        let mut shows = |value: f32, now: f64| {
            let mut values = [1.; 64];
            values[36] = value;
            data.styles.set(&values);
            light.follow(&data.state_at(at));
            light.advance(now, &data);
            light.shown().vertex_light(at, Vec3::Z, false).x
        };
        assert!(
            (shows(0.5, 10.015) - 0.5).abs() < 1e-3,
            "a flicker is not averaged"
        );
        assert_eq!([shows(0., 10.03), shows(0., 13.)], [0., 0.]);
        let first = shows(1., 13.1);
        assert!((first - 0.393).abs() < 1e-2, "{first}");
        assert!((shows(1., 15.) - 1.).abs() < 1e-2);
    }
}
