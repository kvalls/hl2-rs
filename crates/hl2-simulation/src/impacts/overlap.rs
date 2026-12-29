//! Replacement of temporary marks on individual BSP faces.
use super::Mark;
use glam::{Vec2, Vec3};
use modkit_core::{decals, Surface};
use std::ops::Range;

// Owned engine defaults for r_decal_overlap_area, r_decal_overlap_count and
// r_decal_cover_count. The two coverage tests are independent of these settings.
const OVERLAP_AREA: f32 = 0.4;
const OVERLAP_COUNT: usize = 3;
const COVER_COUNT: usize = 4;

#[derive(Default)]
pub(crate) struct Faces(Vec<Piece>);

struct Piece {
    /// Material batch and the first vertex of its brush face fan.
    key: (usize, u32),
    center: Vec2,
    radius: f32,
    vertices: Range<usize>,
}

/// Flat BSP faces append a fresh fan to the batch. The host swaps the last
/// two indices for rendering. In either winding the smaller of those indices
/// advances by one per triangle. Check back to the start to exclude grids.
fn fan_base(surface: &Surface, triangle: usize) -> Option<u32> {
    let triangles = surface.indices.as_chunks::<3>().0;
    let [base, b, c] = triangles[triangle];
    let low = b.min(c);
    if low <= base || b.abs_diff(c) != 1 {
        return None;
    }
    let offset = low - base - 1;
    let start = triangle.checked_sub(offset as usize)?;
    (triangles[start] == [base, b - offset, c - offset]).then_some(base)
}

impl Faces {
    /// Both the index query and the full scan visit each fan in order.
    pub(super) fn project(
        &mut self,
        surfaces: &[Surface],
        triangles: impl IntoIterator<Item = (usize, usize)>,
        center: Vec3,
        normal: Vec3,
        radius: f32,
    ) -> Vec<decals::DecalVertex> {
        decals::on_faces_with_spans(
            surfaces,
            triangles,
            center,
            normal,
            radius,
            |s, t, face, vertices| {
                let Some(base) = fan_base(&surfaces[s], t) else {
                    return;
                };
                let key = (s, base);
                if let Some(last) = self.0.last_mut().filter(|p| p.key == key) {
                    last.vertices.end = vertices.end;
                    return;
                }
                let offset = center - surfaces[s].vertices[base as usize].position;
                let (u, v) = decals::axes(face);
                self.0.push(Piece {
                    key,
                    center: Vec2::new(offset.dot(u), offset.dot(v)),
                    radius,
                    vertices,
                });
            },
        )
    }

    pub(super) fn replace(&self, marks: &mut Vec<Mark>, entity: usize) {
        if self.0.is_empty() {
            return;
        }
        for new in &self.0 {
            new.replace(marks, entity);
        }
        marks.retain(|m| !m.vertices.is_empty());
    }
}

impl Piece {
    /// Fraction of this mark's full square inside the incoming one, before
    /// clipping either to the face. Both centers are in the same local axes.
    fn coverage(&self, new: &Self) -> f32 {
        let delta = (self.center - new.center).abs();
        let span = Vec2::splat(self.radius + new.radius) - delta;
        let max_span = Vec2::splat(2. * self.radius.min(new.radius));
        let covered = span.clamp(Vec2::ZERO, max_span) / (2. * self.radius);
        covered.x * covered.y
    }

    fn replace(&self, marks: &mut [Mark], entity: usize) {
        let mut overlaps = 0;
        let mut covered = 0;
        let mut best = 0.;
        let mut winner = None;
        // Newest first to keep the last few fully covered small marks. An
        // equal score in the ordinary group selects the older mark.
        for (i, mark) in marks.iter_mut().enumerate().rev() {
            if mark.entity != entity {
                continue;
            }
            let Some(j) = mark.faces.0.iter().position(|p| p.key == self.key) else {
                continue;
            };
            let old = &mark.faces.0[j];
            let area = old.coverage(self);
            if old.radius < self.radius * 0.5 {
                if area > 0.999 {
                    covered += 1;
                    if covered > COVER_COUNT {
                        remove_piece(mark, j);
                    }
                }
            } else if area > OVERLAP_AREA {
                overlaps += 1;
                let score = area * old.radius;
                if score >= best {
                    best = score;
                    winner = Some((i, j, area));
                }
            }
        }
        if let Some((i, j, area)) = winner {
            if overlaps >= OVERLAP_COUNT || area >= 0.9 {
                remove_piece(&mut marks[i], j);
            }
        }
    }
}

fn remove_piece(mark: &mut Mark, index: usize) {
    let range = mark.faces.0.remove(index).vertices;
    let count = range.len();
    mark.vertices.drain(range);
    for piece in &mut mark.faces.0[index..] {
        piece.vertices.start -= count;
        piece.vertices.end -= count;
    }
}

#[cfg(test)]
mod tests;
