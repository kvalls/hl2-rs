//! Build in local coordinates and turn only the added geometry before lighting.
pub(crate) mod carve;
#[cfg(test)]
mod tests;
use crate::geometry::{Aabb, axis_of, triangle_minus_planes};
use crate::leaf::Leaf;
use glam::{Quat, Vec3};
use modkit_core::{Brush, Plane, Surface, Vertex, World, parse_vec3};

pub(crate) struct Pose {
    origin: Vec3,
    rotation: Quat,
    yaw: f32,
}

pub(crate) struct Start {
    brushes: usize,
    faces: usize,
    models: usize,
    entities: usize,
    opened: usize,
    bare: usize,
    labels: usize,
    leaves: usize,
    volumes: usize,
    ladders: usize,
    points: usize,
}
impl Start {
    pub fn new(w: &World, leaves: &[Leaf]) -> Self {
        Self {
            brushes: w.brushes.len(),
            faces: w.surfaces.len(),
            models: w.brush_models.len(),
            entities: w.entities.len(),
            opened: w.opened.len(),
            bare: w.bare.len(),
            labels: w.provenance.len(),
            leaves: leaves.len(),
            volumes: w.ambient_volumes.len(),
            points: w.nav.points.len(),
            ladders: w.nav.ladders.len(),
        }
    }
}

/// Adds the sides of its `bounds` that a turned brush does not have.
pub(crate) fn bevel(b: &mut Brush, bounds: Aabb) {
    for plane in bounds.brush(b.contents).planes {
        let there = |p: &Plane| axis_of(p.normal).is_some() && p.normal.dot(plane.normal) > 0.9;
        if !b.planes.iter().any(there) {
            b.planes.push(plane);
        }
    }
}

impl Pose {
    pub fn new([x, y, yaw]: [f32; 3]) -> Self {
        Self {
            origin: Vec3::new(x, y, 0.),
            rotation: Quat::from_rotation_z(yaw.to_radians()),
            yaw,
        }
    }
    fn point(&self, p: Vec3) -> Vec3 {
        self.origin + self.rotation * p
    }
    fn bounds(&self, b: Aabb) -> Aabb {
        let centre = self.point((b.min + b.max) * 0.5);
        let half = (b.max - b.min) * 0.5;
        let extent = (self.rotation * Vec3::X).abs() * half.x
            + (self.rotation * Vec3::Y).abs() * half.y
            + Vec3::Z * half.z;
        Aabb {
            min: centre - extent,
            max: centre + extent,
        }
    }
    fn turn(&self, b: &mut Brush) {
        for p in &mut b.planes {
            p.normal = self.rotation * p.normal;
            p.distance += p.normal.dot(self.origin);
        }
    }
    // Axial bevels bound swept player hulls, and give the baker its broad phase.
    pub(crate) fn solid(&self, b: &mut Brush) {
        let bounds = Aabb::of_brush(b).map(|a| self.bounds(a));
        self.turn(b);
        let bounds = bounds.or_else(|| {
            let points = carve::brush_vertices(b);
            (!points.is_empty()).then(|| carve::bounds_of(&points))
        });
        if let Some(bounds) = bounds {
            bevel(b, bounds);
        }
    }
    /// Takes `volume` out of the map; returns the brushes it was cut from.
    pub fn carve(&self, w: &mut World, volume: &Brush) -> Vec<usize> {
        let mut hole = volume.clone();
        self.turn(&mut hole);
        let cut = carve::subtract(w, &hole);
        let points = carve::brush_vertices(&hole);
        if points.is_empty() {
            return cut;
        }
        let bounds = carve::bounds_of(&points).expanded(0.025);
        let local: Vec<Plane> = hole
            .planes
            .iter()
            .map(|p| Plane {
                normal: self.rotation.conjugate() * p.normal,
                distance: p.distance - p.normal.dot(self.origin),
            })
            .collect();
        for face in &mut w.surfaces {
            if !face.background {
                self.clip(face, &local, bounds);
            }
        }
        cut
    }
    fn clip(&self, face: &mut Surface, planes: &[Plane], bounds: Aabb) {
        let inverse = self.rotation.conjugate();
        let mut keep = Vec::new();
        let mut start = 0;
        for (n, idx) in face.indices.as_chunks::<3>().0.iter().enumerate() {
            let vertices = [0, 1, 2].map(|i| &face.vertices[idx[i] as usize]);
            let [a, b, c] = vertices.map(|v| v.position);
            if a.max(b).max(c).cmplt(bounds.min).any() || a.min(b).min(c).cmpgt(bounds.max).any() {
                continue;
            }
            let local = vertices.map(|v| {
                let mut p = v.clone();
                p.position = inverse * (p.position - self.origin);
                p
            });
            // A face in the plane of a side goes with the solid it is on: that is cut away if it
            // looks out of the hole, and stays around it if it looks in.
            let planes = planes.iter().map(|p| {
                let on = |v: &Vertex| (p.normal.dot(v.position) - p.distance).abs() < 0.01;
                let looks = (self.rotation * p.normal).dot(local[0].normal);
                let by = match looks.abs() > 0.99 && local.iter().all(on) {
                    true => 0.5 * looks.signum(),
                    false => 0.,
                };
                Plane {
                    distance: p.distance + by,
                    ..*p
                }
            });
            let planes: Vec<Plane> = planes.collect();
            let outside = triangle_minus_planes(local, &planes);
            keep.extend_from_slice(&face.indices[start..3 * n]);
            start = 3 * n + 3;
            for mut tri in outside {
                for v in &mut tri {
                    v.position = self.point(v.position);
                }
                let base = face.vertices.len() as u32;
                face.vertices.extend(tri);
                keep.extend([base, base + 1, base + 2]);
            }
        }
        if start != 0 {
            keep.extend_from_slice(&face.indices[start..]);
            face.indices = keep;
        }
    }
    pub(crate) fn surface(&self, s: &mut Surface) {
        for v in &mut s.vertices {
            v.position = self.point(v.position);
            v.normal = self.rotation * v.normal;
        }
    }
    pub fn finish(&self, start: Start, w: &mut World, leaves: &mut [Leaf]) {
        for s in &mut w.surfaces[start.faces..] {
            self.surface(s);
        }
        for (i, b) in w.brushes.iter_mut().enumerate().skip(start.brushes) {
            self.solid(b);
            if let Some(materials) = w.brush_side_materials.get_mut(i) {
                materials.resize(b.planes.len(), String::new());
            }
        }
        for [min, max] in &mut w.bare[start.bare..] {
            let b = self.bounds(Aabb {
                min: *min,
                max: *max,
            });
            (*min, *max) = (b.min, b.max);
        }
        for r in &mut w.opened[start.opened..] {
            let b = self.bounds(Aabb {
                min: r.min,
                max: r.max,
            });
            r.min = b.min;
            r.max = b.max;
            r.anchor = self.point(r.anchor);
        }
        for volume in &mut w.ambient_volumes[start.volumes..] {
            let b = self.bounds(Aabb {
                min: volume.min,
                max: volume.max,
            });
            (volume.min, volume.max) = (b.min, b.max);
        }
        for point in &mut w.nav.points[start.points..] {
            *point = self.point(*point);
        }
        for ladder in &mut w.nav.ladders[start.ladders..] {
            ladder.foot = self.point(ladder.foot);
            ladder.head = self.point(ladder.head);
            ladder.exit = self.point(ladder.exit);
            ladder.yaw += self.yaw;
        }
        for label in &mut w.provenance[start.labels..] {
            if let Some(frame) = &mut label.frame {
                frame.origin = self.point(frame.origin);
                frame.axes = frame.axes.map(|a| self.rotation * a);
            }
        }
        for e in &mut w.entities[start.entities..] {
            for (key, value) in &mut e.properties {
                let v = match key.as_str() {
                    "origin" => parse_vec3(value).map(|p| self.point(p)),
                    "angles" | "movedir" => parse_vec3(value).map(|a| a + Vec3::Y * self.yaw),
                    _ => None,
                };
                if let Some(v) = v {
                    *value = format!("{} {} {}", v.x, v.y, v.z);
                }
            }
        }
        for leaf in &mut leaves[start.leaves..] {
            leaf.origin = self.point(leaf.origin);
        }
        let local = Self {
            origin: Vec3::ZERO,
            ..*self
        };
        for model in &mut w.brush_models[start.models..] {
            let bounds = local.bounds(Aabb {
                min: model.mins,
                max: model.maxs,
            });
            model.mins = bounds.min;
            model.maxs = bounds.max;
            for face in &mut model.surfaces {
                local.surface(face);
            }
            for b in &mut model.brushes {
                local.solid(b);
            }
        }
    }
}
