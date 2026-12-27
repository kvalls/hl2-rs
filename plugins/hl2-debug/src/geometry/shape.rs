//! What `debug_geometry` can highlight: the map's brushes, brush entities and props, each with its
//! edges, its box and what a ray meets of it.

use glam::{Mat4, Quat, Vec3};
use hl2_map_edit::{
    brush::{self, VISIBLE},
    command::LOOK_RANGE,
    geometry::Aabb,
    polygon,
};
use hl2_simulation::physics::hitboxes::{NpcBoxes, NpcHitbox};
use modkit_core::{Brush, ModelInstance, Surface, World, trace_brushes};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shape {
    /// A brush of the map, by index.
    Brush(usize),
    /// A brush entity (a door, a window), by entity index.
    Entity(usize),
    /// A prop or an item, by index in `World::model_instances`.
    Prop(usize),
    /// An NPC, by entity index: its collider and hitboxes.
    Npc(usize),
}

/// What a view ray meets first.
#[derive(Clone, Copy, Debug)]
pub struct Met {
    pub shape: Shape,
    pub point: Vec3,
    pub distance: f32,
    /// The side of the map's brush it met.
    pub side: Option<brush::Hit>,
}

/// Where an entity stands now; `None` while it is gone or hidden.
pub type Pose<'a> = &'a dyn Fn(usize) -> Option<(Vec3, Quat)>;

/// The shapes of a world that are not its own brushes, gathered once per map and spawn.
#[derive(Default)]
pub struct Index {
    /// What it was built from: the map and its counts of entities, models and instances.
    stamp: (String, [usize; 4]),
    /// Brush entities with the index of their model.
    entities: BTreeMap<usize, usize>,
    /// Props with their model's box and key.
    props: BTreeMap<usize, (Aabb, String)>,
    /// The NPCs of this frame by entity, when the caller looks at them.
    pub npcs: BTreeMap<usize, NpcBoxes>,
}

impl Index {
    pub fn update(&mut self, world: &World) {
        let counts = [
            world.entities.len(),
            world.brush_models.len(),
            world.model_instances.len(),
            world.model_assets.len(),
        ];
        if self.stamp.0 == world.name && self.stamp.1 == counts {
            return;
        }
        self.stamp = (world.name.clone(), counts);
        let models = world.brush_models.iter().enumerate();
        let models: BTreeMap<String, usize> =
            models.map(|(i, m)| (format!("*{}", m.id), i)).collect();
        let entities = world.entities.iter().enumerate();
        self.entities = entities
            .filter(|(_, e)| !e.class().starts_with("trigger_"))
            .filter_map(|(id, e)| Some((id, *models.get(e.get("model")?)?)))
            .filter(|&(_, m)| {
                let m = &world.brush_models[m];
                !m.surfaces.is_empty() && m.brushes.iter().any(|b| b.contents & VISIBLE != 0)
            })
            .collect();
        let mut boxes: BTreeMap<String, Option<Aabb>> = BTreeMap::new();
        let instances = world.model_instances.iter().enumerate();
        self.props = instances
            .filter(|(_, i)| !i.background && !is_actor(world, i))
            .filter_map(|(n, i)| {
                let key = i.asset_key();
                let b = boxes.entry(key.clone()).or_insert_with(|| {
                    let surfaces = world.model_assets.get(&key)?;
                    let points = surfaces.iter().flat_map(|s| &s.vertices);
                    let points = points.map(|v| v.position);
                    let (min, max) =
                        points.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
                    (min.x <= max.x).then_some(Aabb { min, max })
                });
                b.map(|b| (n, (b, key)))
            })
            .collect();
    }

    /// Every brush entity, prop and NPC.
    pub fn shapes(&self) -> impl Iterator<Item = Shape> {
        let entities = self.entities.keys().map(|&id| Shape::Entity(id));
        let props = self.props.keys().map(|&n| Shape::Prop(n));
        let npcs = self.npcs.keys().map(|&id| Shape::Npc(id));
        entities.chain(props).chain(npcs)
    }

    /// The frame a shape's box and edges are in; `None` when it is not there now.
    pub fn frame(&self, world: &World, shape: Shape, pose: Pose) -> Option<Mat4> {
        match shape {
            // An NPC's collider never turns.
            Shape::Brush(_) | Shape::Npc(_) => Some(Mat4::IDENTITY),
            Shape::Entity(id) => {
                let (origin, rotation) = pose(id)?;
                Some(Mat4::from_rotation_translation(rotation, origin))
            }
            Shape::Prop(n) => {
                let instance = world.model_instances.get(n)?;
                let (origin, rotation) = match instance.entity {
                    Some(id) => pose(id)?,
                    None => {
                        let angles = instance.angles.to_array();
                        let rotation = hl2_simulation::grab::source_angles(angles);
                        (instance.origin, rotation)
                    }
                };
                let scale = Vec3::splat(instance.scale);
                Some(Mat4::from_scale_rotation_translation(
                    scale, rotation, origin,
                ))
            }
        }
    }

    /// Its box in its frame.
    pub fn bounds(&self, world: &World, shape: Shape) -> Option<Aabb> {
        match shape {
            Shape::Brush(i) => Aabb::enclosing(world.brushes.get(i)?),
            Shape::Entity(id) => {
                let model = world.brush_models.get(*self.entities.get(&id)?)?;
                Some(Aabb {
                    min: model.mins,
                    max: model.maxs,
                })
            }
            Shape::Prop(n) => self.props.get(&n).map(|p| p.0),
            Shape::Npc(id) => self.npcs.get(&id).map(|n| Aabb {
                min: n.mins,
                max: n.maxs,
            }),
        }
    }

    /// The edges that outline it, in its frame: those of its brushes, a prop's box or
    /// an NPC's collider.
    pub fn edges(&self, world: &World, shape: Shape) -> Vec<[Vec3; 2]> {
        match shape {
            Shape::Brush(i) => world.brushes.get(i).map_or_else(Vec::new, brush_edges),
            Shape::Entity(id) => {
                let model = self
                    .entities
                    .get(&id)
                    .and_then(|&m| world.brush_models.get(m));
                let brushes = model.into_iter().flat_map(|m| &m.brushes);
                let seen = brushes.filter(|b| b.contents & VISIBLE != 0);
                seen.flat_map(brush_edges).collect()
            }
            Shape::Prop(_) | Shape::Npc(_) => {
                self.bounds(world, shape).map_or_else(Vec::new, box_edges)
            }
        }
    }

    /// The edges of an NPC's hitboxes in the world; none for anything else.
    pub fn hitbox_edges(&self, shape: Shape) -> Vec<[Vec3; 2]> {
        let Shape::Npc(id) = shape else {
            return Vec::new();
        };
        let boxes = self.npcs.get(&id).into_iter().flat_map(|n| &n.hitboxes);
        let edges = boxes.flat_map(|b| {
            let own = box_edges(Aabb {
                min: -b.half,
                max: b.half,
            });
            let place = |p: Vec3| b.center + b.rotation * p;
            own.into_iter().map(move |edge| edge.map(place))
        });
        edges.collect()
    }

    /// The hitbox of an NPC a ray meets first.
    pub fn hitbox(&self, id: usize, (origin, along): (Vec3, Vec3)) -> Option<NpcHitbox> {
        let boxes = self.npcs.get(&id)?.hitboxes.iter().filter_map(|b| {
            let turn = b.rotation.inverse();
            let own = Aabb {
                min: -b.half,
                max: b.half,
            };
            let entry = own.ray_entry(turn * (origin - b.center), turn * along, LOOK_RANGE)?;
            Some((entry, *b))
        });
        let first = boxes.min_by(|a, b| a.0.total_cmp(&b.0));
        first.map(|(_, b)| b)
    }

    /// The materials of a brush entity's or a prop's faces, each once.
    pub fn materials<'a>(&self, world: &'a World, shape: Shape) -> Vec<&'a str> {
        let surfaces = match shape {
            Shape::Brush(_) | Shape::Npc(_) => None,
            Shape::Entity(id) => (self.entities.get(&id))
                .and_then(|&m| world.brush_models.get(m))
                .map(|m| &m.surfaces),
            Shape::Prop(n) => (self.props.get(&n)).and_then(|p| world.model_assets.get(&p.1)),
        };
        let surfaces = surfaces.into_iter().flatten();
        let mut names: Vec<&str> = surfaces.map(|s| s.material.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// The nearest brush, brush entity or prop a ray meets.
    pub fn nearest(
        &self,
        world: &World,
        ray: (Vec3, Vec3),
        pose: Pose,
        picker: &brush::Picker,
    ) -> Option<Met> {
        let side = picker.hit(ray, LOOK_RANGE);
        let limit = side.map_or(LOOK_RANGE, |h| h.distance);
        if let Some((shape, distance)) = self.hit(world, ray, pose, limit) {
            return Some(Met {
                shape,
                point: ray.0 + ray.1 * distance,
                distance,
                side: None,
            });
        }
        side.map(|hit| Met {
            shape: Shape::Brush(hit.brush),
            point: hit.point,
            distance: hit.distance,
            side,
        })
    }

    /// The nearest brush entity or prop a ray meets before `limit`, with the distance.
    pub fn hit(
        &self,
        world: &World,
        (origin, direction): (Vec3, Vec3),
        pose: Pose,
        limit: f32,
    ) -> Option<(Shape, f32)> {
        let mut best = None;
        let mut limit = limit;
        for shape in self.shapes() {
            let (Some(b), Some(frame)) =
                (self.bounds(world, shape), self.frame(world, shape, pose))
            else {
                continue;
            };
            // The same ray in its frame; a distance there is one here divided by the scale.
            let inverse = frame.inverse();
            let from = inverse.transform_point3(origin);
            let along = inverse.transform_vector3(direction);
            let scale = along.length();
            let along = along / scale;
            let entry = b.expanded(0.1).ray_entry(from, along, limit * scale);
            if entry.is_none() {
                continue;
            }
            let ray = (from, along);
            let met = match shape {
                Shape::Prop(n) => {
                    let surfaces = self.props.get(&n).map(|p| &p.1);
                    let surfaces = surfaces.and_then(|key| world.model_assets.get(key));
                    surfaces.and_then(|s| mesh_hit(s, ray, limit * scale))
                }
                Shape::Entity(id) => self.entities.get(&id).and_then(|&m| {
                    let brushes = &world.brush_models[m].brushes;
                    brushes_hit(brushes, ray, limit * scale)
                }),
                Shape::Npc(_) => entry,
                Shape::Brush(_) => None,
            };
            if let Some(distance) = met.map(|d| d / scale) {
                limit = distance;
                best = Some((shape, distance));
            }
        }
        best
    }
}

/// Characters are not props, nor is what one wears or carries.
fn is_actor(world: &World, instance: &ModelInstance) -> bool {
    let entity = instance.entity.and_then(|id| world.entities.get(id));
    entity.is_some_and(|e| e.class().starts_with("npc_"))
}

fn brushes_hit(brushes: &[Brush], (origin, along): (Vec3, Vec3), range: f32) -> Option<f32> {
    let end = origin + along * range;
    let trace = trace_brushes(brushes, origin, end, Vec3::ZERO, Vec3::ZERO, VISIBLE);
    (trace.fraction < 1. && !trace.start_solid).then_some(trace.fraction * range)
}

/// Where a ray first meets a mesh, from either side, before `range`.
fn mesh_hit(surfaces: &[Surface], (origin, along): (Vec3, Vec3), range: f32) -> Option<f32> {
    let mut best = None;
    let mut range = range;
    for s in surfaces {
        for t in s.indices.as_chunks::<3>().0 {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| s.vertices[i as usize].position);
            // Möller and Trumbore.
            let (ab, ac) = (b - a, c - a);
            let p = along.cross(ac);
            let det = ab.dot(p);
            if det.abs() < 1e-8 {
                continue;
            }
            let from = origin - a;
            let u = from.dot(p) / det;
            let q = from.cross(ab);
            let v = along.dot(q) / det;
            let at = ac.dot(q) / det;
            if u >= 0. && v >= 0. && u + v <= 1. && at > 0. && at < range {
                range = at;
                best = Some(at);
            }
        }
    }
    best
}

pub fn corners(b: Aabb) -> [Vec3; 8] {
    std::array::from_fn(|i| {
        Vec3::new(
            if i & 1 == 0 { b.min.x } else { b.max.x },
            if i & 2 == 0 { b.min.y } else { b.max.y },
            if i & 4 == 0 { b.min.z } else { b.max.z },
        )
    })
}

pub fn box_edges(b: Aabb) -> Vec<[Vec3; 2]> {
    let corners = corners(b);
    // Each edge joins two corners that differ in one axis bit.
    (0..8)
        .flat_map(|i| [1, 2, 4].map(move |bit| (i, i | bit)))
        .filter(|(a, b)| a != b)
        .map(|(a, b)| [corners[a], corners[b]])
        .collect()
}

pub fn brush_edges(brush: &Brush) -> Vec<[Vec3; 2]> {
    if let Some(b) = Aabb::of_brush(brush) {
        return box_edges(b);
    }
    let sides = (0..brush.planes.len()).map(|i| polygon::side(brush, i));
    sides
        .flat_map(|p| {
            let next = p.clone().into_iter().cycle().skip(1);
            p.into_iter()
                .zip(next)
                .map(|(a, b)| [a, b])
                .collect::<Vec<_>>()
        })
        .collect()
}
