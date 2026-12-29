//! A place's light in layers, as the retail light cache keeps it (engine.dll 0x101d8b60, reviewed
//! privately): the steady lights (0x101d5a40), then the lamps with a light style as that is worth
//! now (0x101d7070), then the dynamic lights. A light of the later layers takes a local slot from
//! the weakest one there, which goes into the ambient cube (0x101d5cf0).
use super::{
    add_to_cube, angular, dynamic_reaches, luminance, shader_light, styles, EmitType, LightState,
    LightingData, ShaderLight, WorldLight, DWL_FLAGS_INAMBIENTCUBE, DYNAMIC_SOURCE,
    MAX_LOCAL_LIGHTS, WORLD_LIGHT_MIN,
};
use glam::Vec3;

/// A light of the map as it arrives at a place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Arrival {
    light: usize,
    /// How much of its brightness is left there.
    ratio: f32,
    toward: Vec3,
}

/// The strongest lights of a layer, and the others in a cube.
#[derive(Default)]
struct Layer {
    cube: [Vec3; 6],
    kept: [(Arrival, f32); MAX_LOCAL_LIGHTS],
    count: usize,
}

impl Layer {
    fn add(&mut self, lights: &[WorldLight], arrival: Arrival) {
        let light = &lights[arrival.light];
        let strength = luminance(light.intensity) * arrival.ratio;
        let mut rest = arrival;
        if light.kind == EmitType::Surface || strength >= WORLD_LIGHT_MIN {
            if self.count < MAX_LOCAL_LIGHTS {
                self.kept[self.count] = (arrival, strength);
                self.count += 1;
                return;
            }
            let weaker = self.kept.iter_mut().filter(|(_, held)| *held < strength);
            if let Some(weakest) = weaker.min_by(|a, b| a.1.total_cmp(&b.1)) {
                rest = std::mem::replace(weakest, (arrival, strength)).0;
            }
        }
        let light = &lights[rest.light];
        let scale = angular(light, rest.toward) * rest.ratio;
        add_to_cube(&mut self.cube, light.intensity, rest.toward, scale);
    }

    fn kept(&self) -> &[(Arrival, f32)] {
        &self.kept[..self.count]
    }
}

/// What reaches a place, traced once: the light of the steady lights, and the lamps with a light
/// style, on or off.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reach {
    point: Vec3,
    steady: LightState,
    lamps: Vec<Arrival>,
    /// The lamps' styles, a bit for each.
    styles: u64,
}

impl Reach {
    /// The light there without the lamps.
    pub fn steady(&self) -> &LightState {
        &self.steady
    }
    /// The lamps, by their number in [`LightingData::lights`].
    pub fn lamps(&self) -> impl Iterator<Item = usize> + '_ {
        self.lamps.iter().map(|lamp| lamp.light)
    }
}

/// The light of a place, kept: the way to its lights is traced once, and the light made anew from
/// that when a style of its lamps changes.
#[derive(Clone, Debug, Default)]
pub struct KeptLight {
    /// Empty where no lamp reaches: nothing changes there.
    reach: Reach,
    state: LightState,
}

impl KeptLight {
    pub fn new(data: &LightingData, point: Vec3) -> Self {
        let mut reach = data.reach(point);
        if reach.lamps.is_empty() {
            return Self {
                state: std::mem::take(&mut reach.steady),
                reach: Reach::default(),
            };
        }
        let mut state = reach.steady.clone();
        data.add_lamps(&mut state, &reach);
        Self { reach, state }
    }
    /// The light there now.
    pub fn now(&mut self, data: &LightingData) -> &LightState {
        if data.styles.changed_since(self.state.mark) {
            self.state.clone_from(&self.reach.steady);
            data.add_lamps(&mut self.state, &self.reach);
        }
        &self.state
    }
}

impl LightingData {
    /// The light of the map's lights at `point` as their styles are worth now.
    pub fn state_at(&self, point: Vec3) -> LightState {
        let mut reach = self.reach(point);
        let mut state = std::mem::take(&mut reach.steady);
        self.add_lamps(&mut state, &reach);
        state
    }

    /// Finds the lights that reach `point`.
    pub fn reach(&self, point: Vec3) -> Reach {
        self.reach_with_ambient(point, None)
    }

    /// A static prop can have a cube gathered at its exact origin. Such a cube does not include
    /// the world lights that the map compiler folded into the leaf samples for moving models.
    pub fn reach_with_ambient(&self, point: Vec3, ambient: Option<[Vec3; 6]>) -> Reach {
        let point = self.open_sample(point);
        let leaf = ambient.is_none().then(|| self.leaf_at(point)).flatten();
        let mut steady = Layer::default();
        if let Some(cube) = ambient {
            steady.cube = cube;
        } else if let Some(leaf) = leaf {
            steady.cube = self.leaf_ambient(leaf, point);
        }
        let mut reach = Reach {
            point,
            ..Default::default()
        };
        let mut sky_seen = false;
        let mut arrive = |index: usize| {
            let light = &self.lights[index];
            let sky = light.kind == EmitType::Sky;
            if sky && sky_seen {
                return;
            }
            let Some((ratio, toward)) = self.intensity_at(light, point) else {
                return;
            };
            sky_seen |= sky;
            let arrival = Arrival {
                light: index,
                ratio,
                toward,
            };
            match styles::changing(light.style) {
                Some(style) if shader_light(light).is_some() => {
                    reach.styles |= 1 << style;
                    reach.lamps.push(arrival);
                }
                Some(_) => {}
                None => steady.add(&self.lights, arrival),
            }
        };
        match &self.index {
            Some(index) => {
                let candidates = match leaf {
                    Some(_) => &index.active_lights,
                    None => &index.all_lights,
                };
                candidates
                    .iter()
                    .filter(|c| c.is_sky || (c.origin - point).length_squared() <= c.max_dist_sq)
                    .for_each(|c| arrive(c.index));
            }
            None => (0..self.lights.len())
                .filter(|&i| leaf.is_none() || self.lights[i].flags & DWL_FLAGS_INAMBIENTCUBE == 0)
                .for_each(arrive),
        }
        reach.steady = self.steady_state(&steady);
        reach
    }

    fn steady_state(&self, layer: &Layer) -> LightState {
        let mut state = LightState {
            ambient: layer.cube,
            lights: Vec::with_capacity(layer.count),
            sources: Vec::with_capacity(layer.count),
            importance: Vec::with_capacity(layer.count),
            ..Default::default()
        };
        for (arrival, strength) in layer.kept() {
            if let Some(shader) = shader_light(&self.lights[arrival.light]) {
                state.lights.push(shader);
                state.sources.push(arrival.light);
                state.importance.push(*strength);
            }
        }
        state
    }

    /// How much of its brightness the light behind a [`LightState::sources`] entry gives now.
    pub(super) fn strength(&self, source: usize) -> f32 {
        let light = self.lights.get(source);
        light.map_or(1., |light| self.styles.value(light.style))
    }

    /// A light of the map as it shines now.
    pub(super) fn lamp_light(&self, light: usize) -> Option<ShaderLight> {
        Some(ShaderLight {
            strength: self.strength(light),
            ..shader_light(self.lights.get(light)?)?
        })
    }

    /// Adds the lamps of `reach` as they are now to the steady light there.
    fn add_lamps(&self, state: &mut LightState, reach: &Reach) {
        state.mark = self.styles.mark(reach.styles);
        if reach.lamps.is_empty() {
            return;
        }
        let mut layer = Layer::default();
        for lamp in &reach.lamps {
            let light = &self.lights[lamp.light];
            let ratio = lamp.ratio * self.styles.value(light.style);
            let seen = light.kind == EmitType::Surface
                || light.intensity.max_element() * ratio >= WORLD_LIGHT_MIN;
            if ratio > 0. && seen {
                layer.add(&self.lights, Arrival { ratio, ..*lamp });
            }
        }
        for (lamp, strength) in layer.kept() {
            if let Some(shader) = self.lamp_light(lamp.light) {
                self.take_slot(state, reach.point, (shader, lamp.light, *strength));
            }
        }
        for (face, more) in state.ambient.iter_mut().zip(layer.cube) {
            *face += more;
        }
    }

    /// Retail ComputeDynamicLighting for one entity light (engine.dll 0x101d54a0 ->
    /// 0x101d5cf0 with the dynamic flags): skipped when the light is farther than its
    /// radius from the 32 x 32 x 128 light-cache cell around `point`; the ratio at
    /// `point` is the bare falloff (no radius test, no visibility trace); the light
    /// always takes a local slot, evicting the weakest light into the ambient cube.
    pub fn add_dynamic(&self, state: &mut LightState, point: Vec3, light: &WorldLight) {
        if !dynamic_reaches(point, light) {
            return;
        }
        let distance_squared = (light.origin - point).length_squared();
        let [c, l, q] = light.attenuation;
        let ratio = 1. / (q * distance_squared + l * distance_squared.sqrt() + c);
        if !ratio.is_finite()
            || ratio <= 0.
            || light.intensity.max_element() * ratio < WORLD_LIGHT_MIN
        {
            return;
        }
        if let Some(shader) = shader_light(light) {
            let importance = luminance(light.intensity) * ratio;
            self.take_slot(state, point, (shader, DYNAMIC_SOURCE, importance));
        }
    }

    /// Gives a light, with its source and importance, a local slot at `point`: a free one, or that
    /// of the weakest light, which goes into the cube. Only lights of importance below 100000 give
    /// way, however weak the new one is.
    fn take_slot(
        &self,
        state: &mut LightState,
        point: Vec3,
        (shader, source, importance): (ShaderLight, usize, f32),
    ) {
        if state.lights.len() < MAX_LOCAL_LIGHTS {
            state.lights.push(shader);
            state.sources.push(source);
            state.importance.push(importance);
            return;
        }
        let Some(weakest) = state
            .importance
            .iter()
            .enumerate()
            .filter(|(_, i)| **i < 100_000.)
            .min_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)
        else {
            return;
        };
        let old = std::mem::replace(&mut state.lights[weakest], shader);
        let old_source = std::mem::replace(&mut state.sources[weakest], source);
        let old_importance = std::mem::replace(&mut state.importance[weakest], importance);
        let ratio = old_importance / luminance(old.intensity).max(f32::MIN_POSITIVE);
        let world = self.lights.get(old_source);
        let toward = match world {
            Some(world) if world.kind == EmitType::Sky => -world.normal,
            _ => (old.position - point).normalize_or_zero(),
        };
        let angle = world.map_or(1., |world| angular(world, toward));
        add_to_cube(&mut state.ambient, old.intensity, toward, angle * ratio);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{point_light, split_world};
    use super::*;

    /// Lamps over a place, each with its style and brightness.
    fn lamps(lamps: &[(i32, f32)]) -> (LightingData, Vec3) {
        let mut data = split_world();
        data.lights = lamps
            .iter()
            .map(|&(style, brightness)| WorldLight {
                style,
                ..point_light(Vec3::new(10., 0., 100.), brightness * 10_000.)
            })
            .collect();
        (data, Vec3::new(10., 0., 0.))
    }
    fn styles(of: &[(usize, f32)]) -> [f32; 64] {
        let mut values = [1.; 64];
        for &(style, value) in of {
            values[style] = value;
        }
        values
    }
    fn up(state: &LightState) -> f32 {
        state.vertex_light(Vec3::new(10., 0., 0.), Vec3::Z, false).x
    }

    #[test]
    fn a_lamp_lights_as_much_as_its_style_is_worth() {
        let (data, at) = lamps(&[(0, 1.), (36, 2.)]);
        let steady = lamps(&[(0, 1.), (0, 2.)]).0;
        // On, it is as any other light.
        assert!((up(&data.state_at(at)) - up(&steady.state_at(at))).abs() < 1e-5);
        assert!((up(&data.state_at(at)) - 3.).abs() < 1e-4);
        for (value, light, sources) in [(0.5, 2., vec![0, 1]), (0., 1., vec![0])] {
            data.styles.set(&styles(&[(36, value)]));
            let state = data.state_at(at);
            assert!((up(&state) - light).abs() < 1e-4, "at {value}");
            assert_eq!(state.sources, sources);
        }
        // What the others make there has no part of the lamp.
        assert!((up(data.reach(at).steady()) - 1.).abs() < 1e-4);
        assert_eq!(data.reach(at).lamps().collect::<Vec<_>>(), [1]);
    }

    #[test]
    fn kept_light_follows_its_own_lamps_without_new_traces() {
        let (mut data, at) = lamps(&[(0, 1.), (36, 2.), (40, 4.)]);
        data.lights[2].origin = Vec3::new(-10., 0., 0.);
        let mut kept = KeptLight::new(&data, at);
        assert!((up(kept.now(&data)) - 3.).abs() < 1e-4);
        // Moving the lamps' records shows whether the way to them is looked up again.
        let origin = std::mem::replace(&mut data.lights[1].origin, Vec3::new(-10., 0., 100.));
        data.styles.set(&styles(&[(40, 0.)]));
        assert!((up(kept.now(&data)) - 3.).abs() < 1e-4, "behind the wall");
        data.styles.set(&styles(&[(36, 0.)]));
        assert!((up(kept.now(&data)) - 1.).abs() < 1e-4);
        data.styles.set(&styles(&[]));
        data.lights[1].origin = origin;
        assert!((up(kept.now(&data)) - 3.).abs() < 1e-4);
    }

    #[test]
    fn a_lamp_takes_the_slot_of_the_weakest_steady_light() {
        let (data, at) = lamps(&[(0, 5.), (0, 4.), (0, 3.), (0, 2.), (36, 1.)]);
        let state = data.state_at(at);
        assert_eq!(state.sources, [0, 1, 2, 4]);
        // Straight above, the evicted light is as bright in the cube.
        assert!((state.ambient[4].x - 2.).abs() < 1e-4);
        assert!((up(&state) - 15.).abs() < 1e-3);
        data.styles.set(&styles(&[(36, 0.)]));
        assert_eq!(data.state_at(at).sources, [0, 1, 2, 3]);
        // More lamps than slots: the weakest of them light through the cube.
        let (data, at) = lamps(&[(33, 1.), (34, 2.), (35, 3.), (36, 4.), (37, 5.)]);
        let state = data.state_at(at);
        assert_eq!(state.sources, [4, 1, 2, 3]);
        assert!((state.ambient[4].x - 1.).abs() < 1e-4);
        data.styles.set(&styles(&[(35, 0.)]));
        assert_eq!(data.state_at(at).sources, [0, 1, 3, 4]);
    }
}
