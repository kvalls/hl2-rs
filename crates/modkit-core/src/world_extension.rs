//! Map extensions: contributors that edit a freshly decoded world before gameplay, physics and
//! drawing are derived from it (added rooms, cut openings, replaced brushes).

use crate::animation::Rig;
use crate::{ConvexPiece, World};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Baked diffuse light on one fixed model, in Source cube order.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ModelAmbient {
    pub cube: [Vec3; 6],
    pub profile: Option<VerticalLight>,
    pub suppress_self_illum: bool,
    /// What each light style adds to the cube, as the styles of a lightmapped face do.
    #[serde(default)]
    pub styles: Vec<(u16, [Vec3; 6])>,
}

impl ModelAmbient {
    /// The cube with its styles at these values.
    pub fn shown(&self, value: impl Fn(u16) -> f32) -> [Vec3; 6] {
        if self.styles.is_empty() {
            return self.cube;
        }
        let mut cube = self.cube;
        for (style, light) in &self.styles {
            let value = value(*style);
            cube.iter_mut()
                .zip(light)
                .for_each(|(sum, l)| *sum += *l * value);
        }
        cube.map(|light| light.max(Vec3::ZERO))
    }
}

/// Baked light in a space the map has no ambient samples for, such as a room an extension adds:
/// models inside are lit by these samples, as a fixed model is by its own, not by the map's.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AmbientVolume {
    pub min: Vec3,
    pub max: Vec3,
    pub samples: Vec<(Vec3, ModelAmbient)>,
}

/// Places for characters to route over that no map file of the game knows of.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct NavSpace {
    /// Points on floors.
    pub points: Vec<Vec3>,
    pub ladders: Vec<NavLadder>,
    /// Characters that climb these ladders with sequences an extension gave them.
    #[serde(default)]
    pub climbers: Vec<NavClimber>,
}

/// A character's way up and down added ladders: the sequences its rig plays, and the speed.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct NavClimber {
    pub entity: usize,
    pub up: String,
    pub down: String,
    pub speed: f32,
}

impl NavSpace {
    pub fn is_empty(&self) -> bool {
        self.points.is_empty() && self.ladders.is_empty()
    }
}

/// A ladder, for characters that can climb: where one stands at its bottom and at its top,
/// where it gets off, and the degrees it faces while climbing.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct NavLadder {
    pub foot: Vec3,
    pub head: Vec3,
    pub exit: Vec3,
    pub yaw: f32,
}

/// The added walk nodes and their links, as they stand now.
pub struct NavAdded {
    /// Where each stands, and whether a walking route from the map's own graph gets to it.
    pub nodes: Vec<(Vec3, bool)>,
    /// Two nodes by their place in `nodes`, or past its end for a node of the map, and whether
    /// the link between them is climbed.
    pub links: Vec<(usize, usize, bool)>,
    /// Whether every link has been tried.
    pub done: bool,
}

impl AmbientVolume {
    pub fn holds(&self, point: Vec3) -> bool {
        point.cmpge(self.min).all() && point.cmple(self.max).all()
    }

    /// The light at `point`: its samples with their styles at these values, each weighted by one
    /// over its distance squared plus one, as the engine blends a leaf's. `None` without samples.
    pub fn at(&self, point: Vec3, value: impl Fn(u16) -> f32) -> Option<ModelAmbient> {
        let mut out = ModelAmbient::default();
        let mut total = 0.;
        for (place, sample) in &self.samples {
            let weight = 1. / (point.distance_squared(*place) + 1.);
            total += weight;
            let shown = sample.shown(&value);
            out.cube
                .iter_mut()
                .zip(shown)
                .for_each(|(sum, light)| *sum += light * weight);
        }
        (total > 0.).then(|| {
            out.cube = out.cube.map(|light| light / total);
            out
        })
    }
}

/// Relative light at evenly spaced world heights, from bottom to top.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct VerticalLight {
    pub base: f32,
    pub step: f32,
    pub levels: [f32; 12],
}

/// The shapes of installed models, read when asked for: a decoded world places models by name and
/// has none of them in yet.
pub trait ModelShapes {
    /// The convex pieces a model's shape is made of, in its own space; empty for one that is not
    /// installed.
    fn pieces(&self, model: &str) -> Vec<ConvexPiece>;
}

/// Shapes by model name.
impl ModelShapes for std::collections::BTreeMap<String, Vec<ConvexPiece>> {
    fn pieces(&self, model: &str) -> Vec<ConvexPiece> {
        self.get(model).cloned().unwrap_or_default()
    }
}

/// The animations of installed models, read when asked for.
pub trait ModelClips {
    /// The model's rig with the named sequences; None for one that cannot be read.
    fn clips(&self, model: &str, names: &BTreeSet<String>) -> Option<Rig>;
}

/// Edits one decoded map. Called on the loading worker once per load, in selection order; a
/// contributor with nothing for `(game, map)` returns without touching the world.
///
/// New surfaces follow the decoded world's conventions (BSP winding, Source units, Z up).
///
/// Edits keep index-keyed data valid: surfaces and brushes may be changed in place or appended,
/// never removed or reordered (`brush_side_materials` stays parallel to `brushes`).
pub trait WorldExtension: Send + Sync {
    /// Stable id for reports and selection.
    fn id(&self) -> &str;
    /// Applies the contributor's edits; returns how many it applied (0 for none). `models` has
    /// the shapes of the models the world places.
    fn extend(&self, game: &str, map: &str, world: &mut World, models: &dyn ModelShapes) -> usize;
    /// Called once the models of the world have their rigs, to add animations to them.
    fn rigged(&self, _world: &mut World, _clips: &dyn ModelClips) {}
}

/// Lets every contributor add animations, once the models of `world` have their rigs.
pub fn rig_world_extensions(
    extensions: &[std::sync::Arc<dyn WorldExtension>],
    world: &mut World,
    clips: &dyn ModelClips,
) {
    for extension in extensions {
        extension.rigged(world, clips);
    }
}

/// Runs every contributor on `world`; returns `(id, edits)` for those that applied any.
pub fn apply_world_extensions(
    extensions: &[std::sync::Arc<dyn WorldExtension>],
    game: &str,
    map: &str,
    world: &mut World,
    models: &dyn ModelShapes,
) -> Vec<(String, usize)> {
    extensions
        .iter()
        .filter_map(|extension| {
            let edits = extension.extend(game, map, world, models);
            (edits > 0).then(|| (extension.id().to_owned(), edits))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Brush, Plane};
    use glam::Vec3;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    struct AddBrush;

    #[test]
    fn model_light_adds_signed_layers_before_clamping_each_direction() {
        let mut cube = [Vec3::ONE; 6];
        cube[1] = Vec3::splat(3.);
        let bake = ModelAmbient {
            cube,
            styles: vec![(64, [-Vec3::splat(2.); 6]), (65, [Vec3::X * 3.; 6])],
            ..Default::default()
        };
        assert_eq!(bake.shown(|_| 0.), cube);
        let shown = bake.shown(|style| if style == 64 { 1. } else { 0.5 });
        assert_eq!(shown[0], Vec3::new(0.5, 0., 0.));
        assert_eq!(shown[1], Vec3::new(2.5, 1., 1.));
    }

    struct Climbs;

    impl WorldExtension for Climbs {
        fn id(&self) -> &str {
            "climbs"
        }
        fn extend(&self, _: &str, _: &str, _: &mut World, _: &dyn ModelShapes) -> usize {
            0
        }
        fn rigged(&self, world: &mut World, clips: &dyn ModelClips) {
            if clips.clips("models/a.mdl", &BTreeSet::new()).is_some() {
                world.nav.climbers.push(NavClimber::default());
            }
        }
    }

    struct AnyRig;

    impl ModelClips for AnyRig {
        fn clips(&self, _: &str, _: &BTreeSet<String>) -> Option<Rig> {
            Some(Rig::default())
        }
    }

    #[test]
    fn a_contributor_adds_to_a_rigged_world() {
        let mut world = World::default();
        rig_world_extensions(&[Arc::new(Climbs), Arc::new(AddBrush)], &mut world, &AnyRig);
        assert_eq!(world.nav.climbers.len(), 1);
    }

    impl WorldExtension for AddBrush {
        fn id(&self) -> &str {
            "fake"
        }
        fn extend(
            &self,
            game: &str,
            map: &str,
            world: &mut World,
            models: &dyn ModelShapes,
        ) -> usize {
            if (game, map) != ("hl2", "m") {
                return 0;
            }
            world.brushes.push(Brush {
                planes: vec![Plane {
                    normal: Vec3::Z,
                    distance: 0.,
                }],
                contents: models.pieces("a.mdl").len() as u32,
            });
            world.brush_side_materials.push(vec![String::new()]);
            world.reflections.insert("metal/a".into(), 0.25);
            1
        }
    }

    #[test]
    fn contributors_edit_only_their_map_and_report_edits() {
        let extensions: Vec<Arc<dyn WorldExtension>> = vec![Arc::new(AddBrush)];
        let piece = ConvexPiece {
            vertices: vec![Vec3::ZERO],
            indices: Vec::new(),
        };
        let models = BTreeMap::from([("a.mdl".to_owned(), vec![piece])]);
        let mut world = World::default();
        assert!(
            apply_world_extensions(&extensions, "hl2", "other", &mut world, &models).is_empty()
        );
        assert!(world.brushes.is_empty());
        assert!(world.reflections.is_empty());
        let report = apply_world_extensions(&extensions, "hl2", "m", &mut world, &models);
        assert_eq!(report, vec![("fake".to_owned(), 1)]);
        assert_eq!(world.brushes[0].contents, 1, "read the model");
        assert_eq!(world.reflections["metal/a"], 0.25);
        assert_eq!(world.brushes.len(), world.brush_side_materials.len());
    }
}

#[cfg(test)]
mod ambient_volume_tests {
    use super::*;

    #[test]
    fn a_volume_blends_the_cubes_of_its_samples_by_nearness() {
        let cube = |value: f32| ModelAmbient {
            cube: [Vec3::splat(value); 6],
            ..ModelAmbient::default()
        };
        let volume = AmbientVolume {
            min: Vec3::ZERO,
            max: Vec3::splat(100.),
            samples: vec![(Vec3::ZERO, cube(1.)), (Vec3::splat(100.), cube(0.))],
        };
        assert!(volume.holds(Vec3::splat(50.)) && !volume.holds(Vec3::splat(101.)));
        let near = volume.at(Vec3::splat(1.), |_| 1.).expect("samples");
        assert!(near.cube[0].x > 0.9, "{:?}", near.cube[0]);
    }
}
