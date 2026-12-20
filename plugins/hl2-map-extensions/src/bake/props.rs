//! The map's static props as what stops light: the pieces of their collision models, as the map
//! compiler takes them (Source SDK `utils/vrad/vradstaticprops.cpp`).

use super::scene::Solid;
use crate::geometry::Aabb;
use glam::{Mat3, Vec3};
use modkit_core::world_extension::ModelShapes;
use modkit_core::{ConvexPiece, ModelInstance, World};
use std::collections::{BTreeMap, BTreeSet};

/// The pieces of every static prop that casts a shadow, by its place in
/// `World::model_instances`.
pub(super) struct Props(BTreeMap<usize, Vec<(Solid, Aabb)>>);

impl Props {
    pub(super) fn new(world: &World, models: &dyn ModelShapes) -> Self {
        let mut read = BTreeMap::<String, Vec<ConvexPiece>>::new();
        let props = world.model_instances.iter().enumerate();
        let props = props.filter(|(i, p)| {
            p.kind == "static_prop" && !p.background && !world.shadowless_static_props.contains(i)
        });
        let props = props.map(|(i, prop)| {
            let model = prop.model.to_ascii_lowercase();
            let pieces = read
                .entry(model)
                .or_insert_with_key(|model| models.pieces(model));
            let pieces = pieces.iter().filter_map(|piece| stand(piece, prop));
            (i, pieces.collect())
        });
        Self(props.collect())
    }

    /// The pieces of all but `gone`.
    pub(super) fn without<'a>(
        &'a self,
        gone: &'a BTreeSet<usize>,
    ) -> impl Iterator<Item = (Solid, Aabb)> + 'a {
        let standing = self.0.iter().filter(|(i, _)| !gone.contains(i));
        standing.flat_map(|(_, pieces)| pieces.iter().cloned())
    }

    /// The room one takes.
    pub(super) fn boxes(&self, prop: usize) -> impl Iterator<Item = Aabb> + '_ {
        self.0.get(&prop).into_iter().flatten().map(|(_, b)| *b)
    }
}

/// A piece where its prop stands.
fn stand(piece: &ConvexPiece, prop: &ModelInstance) -> Option<(Solid, Aabb)> {
    let turn = prop.angles * std::f32::consts::PI / 180.;
    let turn = Mat3::from_rotation_z(turn.y)
        * Mat3::from_rotation_y(turn.x)
        * Mat3::from_rotation_x(turn.z);
    let at = |p: &Vec3| turn * (*p * prop.scale) + prop.origin;
    let corners: Vec<Vec3> = piece.vertices.iter().map(at).collect();
    let middle = corners.iter().sum::<Vec3>() / corners.len().max(1) as f32;
    let mut sides: Vec<(Vec3, f32)> = Vec::new();
    for triangle in &piece.indices {
        let [a, b, c] = triangle.map(|i| corners[i as usize]);
        let Some(normal) = (b - a).cross(c - a).try_normalize() else {
            continue;
        };
        let normal = match normal.dot(a - middle) < 0. {
            true => -normal,
            false => normal,
        };
        let side = (normal, normal.dot(a));
        let same = |s: &(Vec3, f32)| s.0.dot(normal) > 0.9999 && (s.1 - side.1).abs() < 0.01;
        if !sides.iter().any(same) {
            sides.push(side);
        }
    }
    let bounds = corners.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
        (lo.min(*p), hi.max(*p))
    });
    let bounds = Aabb {
        min: bounds.0,
        max: bounds.1,
    };
    (sides.len() > 3).then(|| (Solid::prop(sides), bounds.expanded(0.1)))
}
