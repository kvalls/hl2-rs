//! The lamps with a light style that light static props. A static prop's vertices hold its steady
//! light only; what these lamps give it is added when it is drawn (retail engine.dll 0x101d8f40 and
//! 0x101d55d0, reviewed privately; the SDK's vrad leaves them out of the light it bakes, too).
use super::{styles, LightingData, Reach, ShaderLight, StyleMark};
use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PropLamps {
    /// The lamps, by their number in `LightingData::lights`.
    pub lamps: Vec<usize>,
    /// The props' lists of lamps, one after the other, by the place in `lamps`. Props with the same
    /// lamps share a list.
    pub lists: Vec<usize>,
}

impl PropLamps {
    /// The lamps and the numbers in lists that a map can have; props do not get more. The installed
    /// map with the most, ep1_citadel_01, has 86 and 1,534, Half-Life 2 itself 19 and 132.
    pub const LAMPS: usize = 128;
    pub const NUMBERS: usize = 2048;

    /// Takes in the lamps that reach a prop's place. The answer is for its vertices: where its
    /// list starts and how long it is. They carry it as light map coordinates, for which a prop has
    /// no other use.
    pub fn list(&mut self, reach: &Reach) -> Vec2 {
        let list: Vec<usize> = reach.lamps().filter_map(|lamp| self.place(lamp)).collect();
        if list.is_empty() {
            return Vec2::ZERO;
        }
        let known = self.lists.windows(list.len()).position(|l| l == list);
        let start = known.unwrap_or(self.lists.len());
        if known.is_none() {
            if start + list.len() > Self::NUMBERS {
                return Vec2::ZERO;
            }
            self.lists.extend(&list);
        }
        Vec2::new(start as f32, list.len() as f32)
    }

    fn place(&mut self, lamp: usize) -> Option<usize> {
        let known = self.lamps.iter().position(|l| *l == lamp);
        known.or_else(|| {
            let free = self.lamps.len() < Self::LAMPS;
            free.then(|| {
                self.lamps.push(lamp);
                self.lamps.len() - 1
            })
        })
    }

    /// The lamps as they shine now, by the numbers in the lists.
    pub fn lights(&self, data: &LightingData) -> Vec<ShaderLight> {
        let lamps = self.lamps.iter();
        lamps.filter_map(|&lamp| data.lamp_light(lamp)).collect()
    }

    /// By which the data's styles tell whether one of these lamps has changed since.
    pub fn mark(&self, data: &LightingData) -> StyleMark {
        let style = |lamp: &usize| styles::changing(data.lights.get(*lamp)?.style);
        let styles = self.lamps.iter().filter_map(style);
        data.styles
            .mark(styles.fold(0, |bits, style| bits | 1 << style))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{point_light, split_world};
    use super::*;
    use glam::Vec3;

    #[test]
    fn props_name_their_lamps_by_a_shared_list() {
        let mut data = split_world();
        // Three rooms' worth of lamps: a steady one, two beside each other and one far off.
        data.lights = [(0, 10.), (33, 10.), (34, 20.), (35, 5000.)]
            .map(|(style, x)| {
                let mut light = point_light(Vec3::new(x, 0., 50.), 1000.);
                (light.style, light.radius) = (style, 200.);
                light
            })
            .to_vec();
        let mut lamps = PropLamps::default();
        let mut list = |x: f32| lamps.list(&data.reach(Vec3::new(x, 0., 0.)));
        let near = list(10.);
        assert_eq!(near, Vec2::new(0., 2.));
        assert_eq!(list(5000.), Vec2::new(2., 1.));
        assert_eq!(list(15.), near, "the same lamps");
        assert_eq!(list(2000.), Vec2::ZERO, "none");
        assert_eq!(lamps.lamps, [1, 2, 3]);
        assert_eq!(lamps.lists, [0, 1, 2]);
        // What the table has no more room for lights no prop.
        lamps.lists = vec![9; PropLamps::NUMBERS - 1];
        assert_eq!(lamps.list(&data.reach(Vec3::new(10., 0., 0.))), Vec2::ZERO);
        assert_eq!(lamps.lists.len(), PropLamps::NUMBERS - 1);
        lamps.lamps = vec![0; PropLamps::LAMPS];
        assert_eq!(lamps.list(&data.reach(Vec3::new(10., 0., 0.))), Vec2::ZERO);
    }

    #[test]
    fn the_lamps_shine_as_their_styles_say() {
        let mut data = split_world();
        data.lights = vec![point_light(Vec3::X, 6.); 3];
        for (light, style) in data.lights.iter_mut().zip([0, 33, 34]) {
            light.style = style;
        }
        let lamps = PropLamps {
            lamps: vec![1, 2],
            lists: vec![0, 1],
        };
        let mark = lamps.mark(&data);
        let mut values = [1.; 64];
        values[35] = 0.;
        data.styles.set(&values);
        assert!(!data.styles.changed_since(mark), "not one of them");
        values[34] = 0.5;
        data.styles.set(&values);
        assert!(data.styles.changed_since(mark));
        let light = |l: &ShaderLight| l.color().x;
        let lights: Vec<f32> = lamps.lights(&data).iter().map(light).collect();
        assert_eq!(lights, [6., 3.]);
    }
}
