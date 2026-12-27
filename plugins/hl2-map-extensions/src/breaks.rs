//! Lamps that break: an unseen box of glass around the lamp's model takes the damage. When it
//! breaks, the lamp goes dark for good and shows its unlit model, if it has one.

use crate::circuits::{LAMP, Part};
use crate::geometry::Aabb;
use crate::placed::{WINDOW, spawn_model};
use glam::{Mat3, Vec3};
use modkit_core::world_extension::ModelShapes;
use modkit_core::{Entity, World};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The damage a lamp takes, on all its parts.
pub(crate) const HEALTH: &str = "_health";
/// The class of the box.
pub(crate) const CLASS: &str = "func_breakable";
/// Tells a lamp from what it was before: a live map keeps the entities that are equal, and a lamp
/// stays or is made anew as a whole.
const WHOLE: &str = "_whole";
/// How far the box is around the model, and from the middle of one that has no shape.
const AROUND: f32 = 1.;
const NO_SHAPE: f32 = 8.;

/// Puts the box around each lamp that breaks among the entities from `from` on. Returns what is
/// wrong: lamps of like-named buildings, which would break or go dark together.
pub(crate) fn guard(world: &mut World, from: usize, models: &dyn ModelShapes) -> Vec<String> {
    let mut lamps = BTreeMap::<String, Vec<usize>>::new();
    for (id, entity) in world.entities.iter().enumerate() {
        if let Some(lamp) = entity.get(LAMP) {
            lamps.entry(lamp.to_owned()).or_default().push(id);
        }
    }
    let mut problems = Vec::new();
    for (lamp, ids) in lamps {
        let own = ids.iter().filter(|id| **id >= from);
        let own: Vec<usize> = own.copied().collect();
        let lights = ids
            .iter()
            .filter(|id| crate::circuits::is_light(&world.entities[**id]));
        problems.extend(twin(world, (&lamp, &ids), from));
        if own.is_empty() {
            continue;
        }
        if lights.count() > 1 {
            problems.push(format!(
                "lamp {lamp} does not break: two buildings have its name"
            ));
            continue;
        }
        surround(world, (&lamp, &own), models);
    }
    problems
}

/// Reports a lamp that cannot break but has the name of one that does, in either order of files.
fn twin(world: &World, (lamp, ids): (&str, &[usize]), from: usize) -> Option<String> {
    let name = |id: usize| world.entities[id].get("targetname").unwrap_or_default();
    let new = ids.iter().any(|id| *id >= from);
    let mut others = world.entities.iter().enumerate().filter(|(id, e)| {
        (new || *id >= from) && e.get(LAMP).is_none() && e.get("targetname").is_some()
    });
    let shared = |id: usize| {
        ids.iter()
            .any(|own| name(*own).eq_ignore_ascii_case(name(id)))
    };
    others
        .any(|(id, _)| shared(id))
        .then(|| format!("lamp {lamp} darkens another when it breaks: two buildings have its name"))
}

fn surround(world: &mut World, (lamp, own): (&str, &[usize]), models: &dyn ModelShapes) {
    let parts = own.iter().map(|id| &world.entities[*id]);
    let boxes = parts.clone().filter_map(|e| bounds(e, models));
    let around = boxes.reduce(Aabb::union);
    let Some(around) = around.map(|b| b.expanded(AROUND)) else {
        return;
    };
    let origin = (around.min + around.max) / 2.;
    let local = Aabb {
        min: around.min - origin,
        max: around.max - origin,
    };
    let health = parts.clone().find_map(|e| e.get(HEALTH)).unwrap_or("1");
    let keyvalues = [
        (LAMP, lamp),
        ("health", health),
        // Glass.
        ("material", "0"),
        ("spawnflags", "0"),
    ];
    let keyvalues = keyvalues.map(|(k, v)| (k.to_owned(), v.to_owned())).into();
    let outputs = parts.clone().flat_map(|e| {
        let inputs = Part::of(e).into_iter().flat_map(|part| part.breaking(e));
        let name = e.get("targetname").unwrap_or_default();
        inputs.map(move |input| ("OnBreak".to_owned(), format!("{name},{input},,0,-1")))
    });
    let outputs: Vec<_> = outputs.collect();
    let brush = local.brush(WINDOW);
    let name = format!("{lamp}_glass");
    let shape = (Vec::new(), vec![brush], local);
    spawn_model(world, (CLASS, &name, origin), shape, &keyvalues);
    let guard = world.entities.len() - 1;
    world.entities[guard].properties.extend(outputs);
    let own = own.iter().copied().chain([guard]);
    let mut whole = DefaultHasher::new();
    for id in own.clone() {
        let keys = world.entities[id].properties.iter();
        // The numbers of its brush model and of its light's style depend on those before it.
        let keys = keys.filter(|(k, v)| k != "style" && !(k == "model" && v.starts_with('*')));
        keys.collect::<Vec<_>>().hash(&mut whole);
    }
    let whole = format!("{:016x}", whole.finish());
    for id in own {
        let keys = &mut world.entities[id].properties;
        keys.push((WHOLE.to_owned(), whole.clone()));
    }
}

/// The room a lamp's model takes where it stands.
pub(crate) fn bounds(entity: &Entity, models: &dyn ModelShapes) -> Option<Aabb> {
    // A glow's sprite is no part of the lamp's body.
    let body = Part::of(entity).is_some() && entity.class() != "env_sprite";
    let model = entity.get("model").filter(|_| body)?;
    let (origin, turn) = place(entity);
    let shape = own_bounds(points(entity, model, models).map(|p| origin + turn * p));
    Some(shape.unwrap_or(Aabb {
        min: origin - NO_SHAPE,
        max: origin + NO_SHAPE,
    }))
}

/// Where an entity stands and how it is turned.
pub(crate) fn place(entity: &Entity) -> (Vec3, Mat3) {
    let numbers = |key: &str| {
        let own = entity.get(key).unwrap_or_default().split_whitespace();
        let mut own = own.map(|n| n.parse::<f32>().unwrap_or(0.));
        Vec3::from_array(std::array::from_fn(|_| own.next().unwrap_or(0.)))
    };
    let turn = numbers("angles") * std::f32::consts::PI / 180.;
    let turn = Mat3::from_rotation_z(turn.y)
        * Mat3::from_rotation_y(turn.x)
        * Mat3::from_rotation_x(turn.z);
    (numbers("origin"), turn)
}

/// The corners of a model's shape as the entity scales it.
pub(crate) fn points(
    entity: &Entity,
    model: &str,
    models: &dyn ModelShapes,
) -> impl Iterator<Item = Vec3> + use<> {
    let scale = crate::placed::model_scale(entity);
    let pieces = models.pieces(&model.to_ascii_lowercase());
    let corners: Vec<Vec3> = pieces.iter().flat_map(|p| p.vertices.clone()).collect();
    corners.into_iter().map(move |p| p * scale)
}

pub(crate) fn own_bounds(points: impl Iterator<Item = Vec3>) -> Option<Aabb> {
    points.map(|p| Aabb { min: p, max: p }).reduce(Aabb::union)
}
