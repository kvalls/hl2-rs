//! `prop_scalable`: a model that map logic stretches along the world's axes over time (Source SDK
//! server/episodic/prop_scalable.cpp, client/episodic/c_prop_scalable.cpp): the middle of the
//! portal over the Citadel and the shells of shock waves.
use crate::entities::Scene;
use glam::Vec3;
use std::collections::BTreeMap;

pub const CLASS: &str = "prop_scalable";
/// The ball in the Citadel's core (client/episodic/c_prop_coreball.cpp), which is the same prop
/// with a model of its own.
pub const CORE_BALL: &str = "prop_coreball";

/// The props a `SetScale` input has reached; the others keep their size.
#[derive(Clone, Debug, Default)]
pub struct ScalableProps(BTreeMap<usize, [Stretch; 3]>);

/// One axis on its way from a scale to another.
#[derive(Clone, Copy, Debug)]
struct Stretch {
    from: f32,
    to: f32,
    start: f64,
    duration: f32,
}

impl Stretch {
    const NONE: Self = Self {
        from: 1.,
        to: 1.,
        start: 0.,
        duration: 0.,
    };

    fn at(self, time: f64) -> f32 {
        let t = (time - self.start) as f32 / self.duration;
        // No duration is there at once; NaN is that in the tick of the input.
        if t.is_nan() || t >= 1. {
            return self.to;
        }
        let t = t.max(0.);
        self.from + (self.to - self.from) * t * t * (3. - 2. * t)
    }
}

impl Scene {
    /// SetScaleX, SetScaleY and SetScaleZ: a scale and the seconds to reach it from the current
    /// one, as a vector whose missing parts are 0. False for any other input.
    pub(crate) fn scalable_prop_input(&mut self, id: usize, input: &str, value: &str) -> bool {
        let axis = match input {
            "setscalex" => 0,
            "setscaley" => 1,
            "setscalez" => 2,
            _ => return false,
        };
        let mut parts = value.split_whitespace();
        let mut part = || {
            parts
                .next()
                .and_then(|v| v.parse::<f32>().ok())
                .unwrap_or(0.)
        };
        let (to, duration) = (part(), part());
        let time = self.time;
        let stretch = &mut self
            .scalable_props
            .0
            .entry(id)
            .or_insert([Stretch::NONE; 3])[axis];
        *stretch = Stretch {
            from: stretch.at(time),
            to,
            start: time,
            duration,
        };
        true
    }

    /// The scale of entity `id` along its own axes at a time; `None` when nothing scales it. The
    /// original scales along the world's axes, which is the same for the props of the installed
    /// maps: they stand at right angles or have one scale across the turn.
    pub fn prop_scale(&self, id: usize, time: f64) -> Option<Vec3> {
        let world = Vec3::from_array(self.scalable_props.0.get(&id)?.map(|s| s.at(time)));
        let rotation = self.states.get(id)?.rotation;
        let along = |axis: Vec3| (world * (rotation * axis)).length();
        Some(Vec3::new(along(Vec3::X), along(Vec3::Y), along(Vec3::Z)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::{Entity, World};

    fn scene(angles: &str) -> Scene {
        let keys = [("classname", CLASS), ("angles", angles)];
        Scene::new(&World {
            entities: vec![Entity {
                properties: (keys.iter())
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
            }],
            ..Default::default()
        })
    }

    #[test]
    fn a_scale_is_reached_over_its_time_from_the_current_one() {
        let mut scene = scene("0 0 0");
        assert_eq!(scene.prop_scale(0, 0.), None);
        assert!(!scene.scalable_prop_input(0, "break", ""));
        // At once, with the stray space the maps have.
        assert!(scene.scalable_prop_input(0, "setscalex", ".5 0 0 "));
        assert_eq!(scene.prop_scale(0, 0.), Some(Vec3::new(0.5, 1., 1.)));
        assert!(scene.scalable_prop_input(0, "setscalex", "2.5 4"));
        assert_eq!(scene.prop_scale(0, 1.).unwrap().x, 0.5 + 2. * 0.15625);
        assert_eq!(scene.prop_scale(0, 9.).unwrap().x, 2.5);
        // Half way there: the next one starts from here.
        scene.time = 2.;
        assert!(scene.scalable_prop_input(0, "setscalex", "0 1 0"));
        assert_eq!(scene.prop_scale(0, 2.).unwrap().x, 1.5);
        assert_eq!(scene.prop_scale(0, 3.).unwrap().x, 0.);
    }

    #[test]
    fn a_turned_prop_scales_along_the_worlds_axes() {
        let mut scene = scene("0 90 0");
        assert!(scene.scalable_prop_input(0, "setscalex", "3"));
        let scale = scene.prop_scale(0, 0.).unwrap();
        assert!(scale.abs_diff_eq(Vec3::new(1., 3., 1.), 1e-5), "{scale}");
    }
}
