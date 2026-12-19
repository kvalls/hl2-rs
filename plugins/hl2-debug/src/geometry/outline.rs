//! `debug_geometry`: what to draw over the frame. Mode 1 outlines what is under the crosshair, a
//! brush or a prop, and describes it in a panel; mode 2 also outlines every other brush and prop
//! on the screen, the nearest ones with their number.

use super::Camera;
use super::shape::{Index, Pose, Shape, corners};
use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use hl2_map_edit::{brush, command, geometry::Aabb};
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
    index: Index,
    tick: usize,
    /// What mode 2 met, with the frame it was last met in.
    seen: BTreeMap<Shape, usize>,
}

impl Survey {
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
        let details = self.crosshair(world, (camera, pose), &picker);
        let focus = details.as_ref().map(|d| d.shape);
        if mode >= 2 {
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
        let edges = edges.map(|e| e.map(|p| frame.transform_point3(p)));
        edges.filter_map(|[a, b]| segment(camera, a, b)).collect()
    }

    /// What the crosshair is on: the nearest of brushes, brush entities and props.
    fn crosshair(
        &self,
        world: &World,
        (camera, pose): (&Camera, Pose),
        picker: &brush::Picker,
    ) -> Option<Details> {
        let ray = camera.ray(camera.centre());
        let hit = picker.hit(ray, command::LOOK_RANGE);
        let limit = hit.map_or(command::LOOK_RANGE, |h| h.distance);
        let (shape, lines) = match self.index.hit(world, ray, pose, limit) {
            Some((shape, distance)) => {
                let point = ray.0 + ray.1 * distance;
                (shape, self.describe(world, shape, pose, (point, distance)))
            }
            None => {
                let hit = hit?;
                let lines = command::info(world, hit.brush, Some((hit, "under the crosshair")));
                (Shape::Brush(hit.brush), lines)
            }
        };
        Some(Details { shape, lines })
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
                let materials = self.index.materials(world, id).into_iter();
                lines.extend(materials.map(str::to_owned));
            }
            Shape::Brush(_) => {}
        }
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

fn name(world: &World, shape: Shape) -> String {
    let entity = |id: usize| {
        let e = &world.entities[id];
        let named = e.get("targetname").filter(|n| !n.is_empty());
        let named = named.map_or_else(String::new, |n| format!(" \"{n}\""));
        format!("entity {id} {}{named}", e.class())
    };
    match shape {
        Shape::Brush(i) => format!("brush {i}"),
        Shape::Entity(id) => entity(id),
        Shape::Prop(n) => match world.model_instances[n].entity {
            Some(id) if id < world.entities.len() => entity(id),
            _ => format!("static prop {n}"),
        },
    }
}

/// A shape's number, at the top left of what is seen of it.
fn label(world: &World, shape: Shape, segments: &[[Vec2; 2]]) -> Option<(Vec2, String)> {
    let at = segments.iter().flatten().copied().reduce(Vec2::min)?;
    Some((at.max(Vec2::ZERO), name(world, shape)))
}

fn spaced(v: Vec3) -> String {
    let [x, y, z] = v.to_array().map(command::tenth);
    format!("{x} {y} {z}")
}

/// Source's pitch, yaw and roll of a rotation, degrees.
fn angles(rotation: Quat) -> Vec3 {
    let (yaw, pitch, roll) = rotation.to_euler(EulerRot::ZYX);
    Vec3::new(pitch, yaw, roll).map(f32::to_degrees)
}

/// An edge on the image, cut at the near plane.
fn segment(camera: &Camera, a: Vec3, b: Vec3) -> Option<[Vec2; 2]> {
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
