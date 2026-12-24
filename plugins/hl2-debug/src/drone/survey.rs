//! The shapes around a drone, without drawing anything: `debug_geometry 2` in numbers, from its
//! place and by kind.
use super::Pose;
use crate::geometry::{Camera, Item, Pose as EntityPose, Survey, tenths};
use glam::Vec3;
use modkit_core::World;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Most things of one kind listed; the counts are of all.
const LIST: usize = 12;
/// The view a thing is tested against, as a picture has it.
const VIEW: [u32; 2] = [1280, 720];

/// Which kinds are asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Kinds {
    pub brushes: bool,
    pub props: bool,
    pub colliders: bool,
    pub decals: bool,
}

impl Kinds {
    const ALL: Self = Self {
        brushes: true,
        props: true,
        colliders: true,
        decals: true,
    };

    /// The kinds of these words; every kind without one.
    pub(super) fn named(words: &[String]) -> Option<Self> {
        if words.is_empty() {
            return Some(Self::ALL);
        }
        let mut kinds = Self {
            brushes: false,
            props: false,
            colliders: false,
            decals: false,
        };
        for word in words {
            match word.to_ascii_lowercase().as_str() {
                "brushes" => kinds.brushes = true,
                "props" => kinds.props = true,
                "colliders" => kinds.colliders = true,
                "decals" => kinds.decals = true,
                "all" => kinds = Self::ALL,
                _ => return None,
            }
        }
        Some(kinds)
    }
}

/// A box in the world with what it is.
pub struct Solid {
    pub what: Value,
    pub bounds: (Vec3, Vec3),
}

/// The camera of a drone's pictures.
pub fn camera(pose: Pose, size: [u32; 2]) -> Camera {
    let rotation = pose.rotation();
    Camera {
        origin: pose.origin,
        forward: rotation * Vec3::X,
        right: rotation * Vec3::NEG_Y,
        up: rotation * Vec3::Z,
        vertical_fov: super::VERTICAL_FOV,
        size,
    }
}

/// What is within `radius` of a drone, nearest first, and what its view's centre meets.
/// `solids` are the physics boxes and `marks` the decals that are not the map's own.
pub fn around(
    survey: &mut Survey,
    world: &World,
    (pose, radius, kinds): (Pose, f32, Kinds),
    entity_pose: EntityPose,
    (solids, marks): (Vec<Solid>, Vec<Solid>),
) -> Value {
    let camera = camera(pose, VIEW);
    let mut found = json!({
        "aim": survey.aim(world, &camera, entity_pose),
    });
    let mut add = |kind: &str, items: Vec<Item>| {
        let list: Vec<Value> = (items.iter().take(LIST))
            .map(|item| {
                let mut value = json!(item);
                let box_of = |[lo, hi]: [[f32; 3]; 2]| (Vec3::from(lo), Vec3::from(hi));
                value["in_view"] = json!(item.bounds.is_some_and(|b| camera.sees(box_of(b))));
                value
            })
            .collect();
        found[kind] = json!({"count": items.len(), "nearest": list});
    };
    if kinds.brushes {
        add(
            "brushes",
            survey.brushes_near(world, pose.origin, radius, entity_pose),
        );
    }
    if kinds.props {
        add(
            "props",
            survey.near(world, pose.origin, radius, entity_pose),
        );
    }
    if kinds.colliders {
        found["colliders"] = boxes(solids, (pose.origin, radius), &camera);
    }
    if kinds.decals {
        let own = world.overlays.iter().filter_map(|s| {
            let points = s.vertices.iter().map(|v| v.position);
            Some(Solid {
                what: json!({"material": s.material, "from": "map"}),
                bounds: bounds(points)?,
            })
        });
        found["decals"] = boxes(own.chain(marks).collect(), (pose.origin, radius), &camera);
    }
    found
}

/// The box around points; `None` without one.
pub fn bounds(points: impl Iterator<Item = Vec3>) -> Option<(Vec3, Vec3)> {
    points.fold(None, |found, p| {
        let (lo, hi) = found.unwrap_or((p, p));
        Some((lo.min(p), hi.max(p)))
    })
}

fn boxes(all: Vec<Solid>, (from, radius): (Vec3, f32), camera: &Camera) -> Value {
    let distance = |(lo, hi): (Vec3, Vec3)| from.clamp(lo, hi).distance(from);
    let mut near: Vec<(f32, Solid)> = all
        .into_iter()
        .map(|solid| (distance(solid.bounds), solid))
        .filter(|(distance, _)| *distance <= radius)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let count = near.len();
    let list = near.into_iter().take(LIST).map(|(distance, solid)| {
        let mut value = solid.what;
        let (lo, hi) = solid.bounds;
        value["bounds"] = json!([tenths(lo), tenths(hi)]);
        value["distance"] = json!(crate::geometry::tenth(distance));
        value["in_view"] = json!(camera.sees(solid.bounds));
        value
    });
    json!({"count": count, "nearest": list.collect::<Vec<_>>()})
}
