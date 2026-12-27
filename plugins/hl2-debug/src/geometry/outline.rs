//! `debug_geometry`: what to draw over the frame. Mode 1 outlines what is under the crosshair, a
//! brush or a prop, and describes it in a panel; mode 2 also outlines every other brush and prop
//! on the screen, the nearest ones with their number; mode 3 adds what NPCs move by to mode 1
//! (`movement`).

use super::Camera;
use super::shape::{Index, Met, Pose, Shape, corners};
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use hl2_map_edit::{brush, command, geometry::Aabb};
use hl2_simulation::physics::hitboxes::NpcBoxes;
use modkit_core::World;
use std::collections::BTreeMap;

/// How far mode 2 looks.
const RANGE: f32 = 4096.;
/// Mode 2 finds brushes by a grid of view rays, and props and brush entities by points on them,
/// one part in `SWEEP` each frame; what was met stays for a little longer than a sweep.
const GRID: [usize; 2] = [64, 36];
const SWEEP: usize = 16;
const KEEP: usize = SWEEP + 4;
/// Most numbers mode 2 writes on the screen.
const LABELS: usize = 24;
/// Segments are cut this far in front of the camera.
const NEAR_PLANE: f32 = 1.;

/// One shape to draw.
#[derive(Debug, PartialEq)]
pub struct Outline {
    pub shape: Shape,
    /// Image segments of its edges.
    pub segments: Vec<[Vec2; 2]>,
    /// Those of an NPC's hitboxes.
    pub hitboxes: Vec<[Vec2; 2]>,
    /// Where its number starts (top left), and the number.
    pub label: Option<(Vec2, String)>,
    /// It is under the crosshair.
    pub focus: bool,
}

/// What is under the crosshair, described: the first line names it.
#[derive(Debug, PartialEq)]
pub struct Details {
    pub shape: Shape,
    pub lines: Vec<String>,
}

/// What `debug_geometry` knows between frames.
#[derive(Default)]
pub struct Survey {
    pub(super) index: Index,
    tick: usize,
    /// What mode 2 met, with the frame it was last met in.
    seen: BTreeMap<Shape, usize>,
    /// Mode 3 (`movement`).
    pub(super) movement: super::movement::Movement,
}

impl Survey {
    /// The NPCs of this frame, which `look` then treats like props.
    pub fn set_npcs(&mut self, npcs: Vec<NpcBoxes>) {
        self.index.npcs = npcs.into_iter().map(|n| (n.entity, n)).collect();
    }

    /// What `debug_geometry <mode>` draws for this camera: what is under the crosshair first.
    pub fn look(
        &mut self,
        world: &World,
        camera: &Camera,
        pose: Pose,
        mode: u8,
    ) -> (Vec<Outline>, Option<Details>) {
        if mode == 0 {
            self.seen.clear();
            return (Vec::new(), None);
        }
        self.index.update(world);
        let picker = brush::Picker::new(world, brush::VISIBLE);
        let details = self.crosshair(world, (camera, pose), &picker).map(|c| c.1);
        let focus = details.as_ref().map(|d| d.shape);
        if mode == 2 {
            self.sweep(world, (camera, pose), &picker);
        } else {
            self.seen.clear();
        }
        let mut near: Vec<(f32, Shape, Mat4)> = (self.seen.keys())
            .filter(|&&shape| Some(shape) != focus)
            .filter_map(|&shape| {
                let frame = self.index.frame(world, shape, pose)?;
                let eye = frame.inverse().transform_point3(camera.origin);
                let b = self.index.bounds(world, shape)?;
                Some((super::distance_to(b, eye), shape, frame))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let first = focus.and_then(|s| Some((0., s, self.index.frame(world, s, pose)?)));
        let shapes = first.into_iter().chain(near).enumerate();
        let outlines = shapes
            .map(|(n, (_, shape, frame))| {
                let focus = Some(shape) == focus;
                let segments = self.segments(world, camera, (shape, frame));
                let label = (!focus && n <= LABELS).then(|| label(world, shape, &segments));
                Outline {
                    shape,
                    segments,
                    hitboxes: edges_seen(camera, self.index.hitbox_edges(shape)),
                    label: label.flatten(),
                    focus,
                }
            })
            .collect();
        (outlines, details)
    }

    fn segments(
        &self,
        world: &World,
        camera: &Camera,
        (shape, frame): (Shape, Mat4),
    ) -> Vec<[Vec2; 2]> {
        let edges = self.index.edges(world, shape).into_iter();
        edges_seen(camera, edges.map(|e| e.map(|p| frame.transform_point3(p))))
    }

    /// What the crosshair is on, and the lines that describe it.
    pub(super) fn crosshair(
        &self,
        world: &World,
        (camera, pose): (&Camera, Pose),
        picker: &brush::Picker,
    ) -> Option<(Met, Details)> {
        let ray = camera.ray(camera.centre());
        let met = self.index.nearest(world, ray, pose, picker)?;
        let shape = met.shape;
        let lines = match met.side {
            Some(hit) => command::info(world, hit.brush, Some((hit, "under the crosshair"))),
            None => match shape {
                Shape::Npc(id) => self.describe_npc(world, id, pose, (ray, met)),
                _ => self.describe(world, shape, pose, (met.point, met.distance)),
            },
        };
        Some((met, Details { shape, lines }))
    }

    /// The lines for a prop or a brush entity.
    fn describe(
        &self,
        world: &World,
        shape: Shape,
        pose: Pose,
        (point, distance): (Vec3, f32),
    ) -> Vec<String> {
        let frame = self.index.frame(world, shape, pose);
        let (_, rotation, origin) = frame.unwrap_or_default().to_scale_rotation_translation();
        let mut lines = vec![name(world, shape)];
        if let Shape::Prop(n) = shape {
            let instance = &world.model_instances[n];
            lines[0] += &format!(" {}", instance.model);
        }
        lines.push(format!("origin {}", spaced(origin)));
        lines.push(format!("angles {}", spaced(angles(rotation))));
        if let Some(b) = self.index.bounds(world, shape) {
            let [x, y, z] = (b.max - b.min).to_array();
            lines.push(format!("size {x:.0} x {y:.0} x {z:.0}"));
        }
        lines.push(format!(
            "under the crosshair: {}, {distance:.0} units away",
            spaced(point)
        ));
        if let Some(frame) = frame {
            let local = frame.inverse().transform_point3(point);
            lines.push(format!(
                "from its origin, turned with it: {}",
                spaced(local)
            ));
        }
        match shape {
            Shape::Prop(n) => {
                let instance = &world.model_instances[n];
                lines.push(format!("skin {}", instance.skin));
                let solid = if instance.solid { "solid" } else { "not solid" };
                lines.push(solid.to_owned());
            }
            Shape::Entity(id) => {
                let materials = self.index.materials(world, Shape::Entity(id)).into_iter();
                lines.extend(materials.map(str::to_owned));
            }
            Shape::Brush(_) | Shape::Npc(_) => {}
        }
        lines
    }

    /// The lines for an NPC: where it stands, its collider and the hitbox a shot would meet.
    fn describe_npc(
        &self,
        world: &World,
        id: usize,
        pose: Pose,
        (ray, met): ((Vec3, Vec3), Met),
    ) -> Vec<String> {
        let mut lines = vec![name(world, met.shape)];
        let mut instances = world.model_instances.iter();
        let instance = instances.find(|i| i.entity == Some(id));
        if let Some(instance) = instance {
            lines[0] += &format!(" {}", instance.model);
        }
        if let Some((origin, rotation)) = pose(id) {
            lines.push(format!("origin {}", spaced(origin)));
            lines.push(format!("angles {}", spaced(angles(rotation))));
        }
        if let Some(b) = self.index.bounds(world, met.shape) {
            let [x, y, z] = (b.max - b.min).to_array();
            lines.push(format!("collider {x:.0} x {y:.0} x {z:.0}"));
        }
        let boxes = self.index.npcs.get(&id).map_or(0, |n| n.hitboxes.len());
        lines.push(format!("{boxes} hitboxes"));
        lines.push(format!(
            "under the crosshair: {}, {:.0} units away",
            spaced(met.point),
            met.distance
        ));
        lines.push(match self.index.hitbox(id, ray) {
            Some(hit) => {
                let rig = instance.and_then(|i| world.rigs.get(&i.asset_key()));
                let bone = rig.and_then(|r| r.bones.get(hit.bone));
                let bone = bone.map_or_else(|| hit.bone.to_string(), |b| b.name.clone());
                format!("hitbox {} on {bone}", hitgroup(hit.hitgroup))
            }
            None => "no hitbox there".to_owned(),
        });
        lines
    }

    /// One part of a sweep over the screen.
    fn sweep(&mut self, world: &World, (camera, pose): (&Camera, Pose), picker: &brush::Picker) {
        self.tick += 1;
        let (tick, part) = (self.tick, self.tick % SWEEP);
        let cell = Vec2::new(
            camera.size[0] as f32 / GRID[0] as f32,
            camera.size[1] as f32 / GRID[1] as f32,
        );
        for n in (part..GRID[0] * GRID[1]).step_by(SWEEP) {
            // Neighbours in a row belong to different parts, as do those in a column.
            let (column, row) = (n % GRID[0], n / GRID[0]);
            let column = (column + row * 5) % GRID[0];
            let pixel = (Vec2::new(column as f32, row as f32) + 0.5) * cell;
            if let Some(hit) = picker.hit(camera.ray(pixel), RANGE) {
                self.seen.insert(Shape::Brush(hit.brush), tick);
            }
        }
        let shapes = self.index.shapes().skip(part).step_by(SWEEP);
        let met: Vec<Shape> = shapes
            .filter(|&shape| {
                let b = self.index.bounds(world, shape);
                let frame = self.index.frame(world, shape, pose);
                b.zip(frame)
                    .is_some_and(|(b, frame)| on_screen(camera, picker, b, frame))
            })
            .collect();
        self.seen.extend(met.into_iter().map(|shape| (shape, tick)));
        self.seen.retain(|_, last| tick - *last <= KEEP);
    }
}

/// Whether the middle of a box or a point near one of its corners is on the image with no brush
/// in front.
fn on_screen(camera: &Camera, picker: &brush::Picker, b: Aabb, frame: Mat4) -> bool {
    let centre = (b.min + b.max) / 2.;
    let points = corners(b).map(|p| centre + (p - centre) * 0.9);
    let [w, h] = camera.size.map(|v| v as f32);
    std::iter::once(centre).chain(points).any(|p| {
        let p = frame.transform_point3(p);
        let to = p - camera.origin;
        let distance = to.length();
        let shown = camera
            .project(p)
            .is_some_and(|q| (0. ..w).contains(&q.x) && (0. ..h).contains(&q.y));
        shown && distance <= RANGE && picker.hit((camera.origin, to), distance - 1.).is_none()
    })
}

/// The SDK's `HITGROUP_` names.
fn hitgroup(group: i32) -> String {
    let name = match group {
        0 => "generic",
        1 => "head",
        2 => "chest",
        3 => "stomach",
        4 => "left arm",
        5 => "right arm",
        6 => "left leg",
        7 => "right leg",
        10 => "gear",
        _ => return format!("group {group}"),
    };
    name.to_owned()
}

pub(super) fn name(world: &World, shape: Shape) -> String {
    let entity = |id: usize| {
        let e = &world.entities[id];
        let named = e.get("targetname").filter(|n| !n.is_empty());
        let named = named.map_or_else(String::new, |n| format!(" \"{n}\""));
        format!("entity {id} {}{named}", e.class())
    };
    match shape {
        Shape::Brush(i) => format!("brush {i}"),
        Shape::Entity(id) | Shape::Npc(id) => entity(id),
        Shape::Prop(n) => match world.model_instances[n].entity {
            Some(id) if id < world.entities.len() => entity(id),
            _ => format!("static prop {n}"),
        },
    }
}

/// A shape's number, at the top left of what is seen of it.
pub(super) fn label(world: &World, shape: Shape, segments: &[[Vec2; 2]]) -> Option<(Vec2, String)> {
    let at = segments.iter().flatten().copied().reduce(Vec2::min)?;
    Some((at.max(Vec2::ZERO), name(world, shape)))
}

fn spaced(v: Vec3) -> String {
    let [x, y, z] = v.to_array().map(command::tenth);
    format!("{x} {y} {z}")
}

/// Source's pitch, yaw and roll of a rotation, degrees.
pub(super) fn angles(rotation: Quat) -> Vec3 {
    let (yaw, pitch, roll) = rotation.to_euler(EulerRot::ZYX);
    Vec3::new(pitch, yaw, roll).map(f32::to_degrees)
}

/// World edges on the image.
pub(super) fn edges_seen(
    camera: &Camera,
    edges: impl IntoIterator<Item = [Vec3; 2]>,
) -> Vec<[Vec2; 2]> {
    let edges = edges.into_iter();
    edges.filter_map(|[a, b]| segment(camera, a, b)).collect()
}

/// An edge on the image, cut at the near plane.
pub(crate) fn segment(camera: &Camera, a: Vec3, b: Vec3) -> Option<[Vec2; 2]> {
    let depth = |p: Vec3| (p - camera.origin).dot(camera.forward);
    let (da, db) = (depth(a), depth(b));
    if da < NEAR_PLANE && db < NEAR_PLANE {
        return None;
    }
    let cut = |inside: Vec3, d_in: f32, outside: Vec3, d_out: f32| {
        inside + (outside - inside) * ((d_in - NEAR_PLANE) / (d_in - d_out))
    };
    let (a, b) = match (da >= NEAR_PLANE, db >= NEAR_PLANE) {
        (true, true) => (a, b),
        (true, false) => (a, cut(a, da, b, db)),
        _ => (cut(b, db, a, da), b),
    };
    Some([camera.project(a)?, camera.project(b)?])
}
