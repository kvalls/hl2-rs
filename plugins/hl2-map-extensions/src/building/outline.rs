//! A convex footprint uses the same edges for carving, slabs and the inside wall faces.
use super::doors::less;
use super::footprint::{convex, parts};
use super::{Catalog, FacadeCut, Panel, SOLID, Shell, clip};
use crate::geometry::{Aabb, Facing, Rect, polygon_brush, triangle_minus_planes};
use crate::wall::sides::join;
use crate::wall::sides::{Line, Wall};
use glam::{Vec2, Vec3};
use modkit_core::{Brush, Surface, World};

const UP: Facing = Facing { axis: 2, sign: 1. };

fn edges(p: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    p.iter().copied().zip(p.iter().copied().cycle().skip(1))
}

fn clipped(p: &[Vec2], rect: Rect, z: f32) -> Vec<Vec3> {
    let slab = Aabb {
        min: rect.min.extend(z - 1.),
        max: rect.max.extend(z + 1.),
    };
    let points: Vec<_> = p.iter().map(|v| v.extend(z)).collect();
    hl2_map_edit::polygon::inside(&points, &slab.brush(SOLID).planes)
}

/// A box within a footprint: a solid for each convex part of it.
pub(crate) fn volumes(b: Aabb, p: &[Vec2]) -> Vec<Brush> {
    if p.is_empty() {
        return vec![b.brush(SOLID)];
    }
    let rect = Rect {
        min: b.min.truncate(),
        max: b.max.truncate(),
    };
    let solid = |part: Vec<Vec2>| {
        let points = clipped(&part, rect, 0.).into_iter();
        let poly: Vec<_> = points.map(Vec3::truncate).collect();
        polygon_brush(&poly, (b.min.z, b.max.z), UP, Vec3::ZERO, SOLID)
    };
    parts(p).into_iter().filter_map(solid).collect()
}

pub(super) fn face(
    p: &[Vec2],
    facing: Facing,
    at: f32,
    rect: Rect,
    panel: &Panel,
) -> Option<Surface> {
    if p.is_empty() || facing.axis != 2 {
        return Some(panel.quad(facing, at, rect));
    }
    let made = parts(p)
        .into_iter()
        .filter_map(|part| panel.face(&clipped(&part, rect, at), facing.normal(), Vec3::X));
    made.reduce(|mut face, part| {
        join(&mut face, part);
        face
    })
}

pub(crate) fn span(p: &[Vec2], facing: Facing, at: f32, rect: &mut Rect) -> bool {
    let axis = facing.axis;
    if p.is_empty() || axis == 2 {
        return true;
    }
    let Some((a, b)) = edges(p).find(|(a, b)| a[axis] == at && b[axis] == at) else {
        return false;
    };
    rect.min.x = a.min(b)[1 - axis];
    rect.max.x = a.max(b)[1 - axis];
    true
}

/// Whether `walls` builds `part` of the straight side that faces `facing`: its slab has to meet
/// its neighbours' behind a facade that bends, and an opening may go through them together.
pub(super) fn joined(shell: &Shell, facing: Facing, part: Rect, facades: &[FacadeCut]) -> bool {
    if shell.outline.is_empty() {
        return false;
    }
    if !convex(shell.outline) || shell.bent.iter().any(|(f, _)| *f == facing) {
        return true;
    }
    let mut ahead = facades
        .iter()
        .filter(|f| f.facing.axis == facing.axis && f.facing.sign == -facing.sign);
    ahead.any(|f| {
        let own = f.placed.iter();
        let mut own = own.filter(|o| o.to.as_deref() == Some(shell.id));
        own.any(|o| {
            let hole = o.hole().rect;
            let across = hole.min.cmplt(part.max).all() && hole.max.cmpgt(part.min).all();
            !f.wall.is_flat() || across && !o.wall.back.is_flat()
        })
    })
}

/// A side of an outline that `walls` builds: its ends, counterclockwise, and the way out of it.
#[derive(Clone, Copy)]
struct Side {
    a: Vec2,
    b: Vec2,
    n: Vec2,
}

impl Side {
    /// Lays the panel's texture on its face upright, and the way along it goes on the wall that
    /// faces `facing`.
    fn lay(self, face: &mut Surface, panel: &Panel, facing: Facing) {
        let along = 1 - facing.axis;
        let way = (self.b - self.a).normalize();
        let way = way * way[along].signum();
        for v in &mut face.vertices {
            let mut flat = v.position;
            flat[along] = v.position.truncate().dot(way);
            v.uv = panel.texture().uv(flat, facing);
        }
    }

    fn straight(self) -> bool {
        self.a.x == self.b.x || self.a.y == self.b.y
    }

    /// The facades it is behind that open into the room.
    fn behind<'a>(
        self,
        shell: &Shell,
        facades: &'a [FacadeCut],
    ) -> impl Iterator<Item = &'a FacadeCut<'a>> {
        let id = shell.id;
        let opens = move |f: &&FacadeCut| f.placed.iter().any(|o| o.to.as_deref() == Some(id));
        let facades = facades.iter().filter(opens);
        facades.filter(move |f| self.n[f.facing.axis] * f.facing.sign > 0.01)
    }

    /// What is cut out of it: the openings that go through several sides, and through a straight
    /// one all others too.
    fn cuts(self, shell: &Shell, facades: &[FacadeCut]) -> Vec<Brush> {
        let straight = self.straight();
        let mut cut = Vec::new();
        for f in self.behind(shell, facades) {
            let face = f.inner + f.facing.sign * f.depth;
            let own = f.placed.iter();
            let own = own.filter(|o| o.to.as_deref() == Some(shell.id));
            let through = own.filter(|o| straight || !o.wall.back.is_flat());
            cut.extend(through.filter_map(|o| o.wall.volume(o.hole(), face)));
        }
        for (facing, hole, _) in shell.holes.iter().filter(|_| straight) {
            if facing.axis != 2 && self.n[facing.axis] * facing.sign < -0.5 {
                let at = self.a[facing.axis];
                let reach = (at - crate::lower::MAX_GAP, at + crate::lower::MAX_GAP);
                cut.extend(Wall::flat(*facing, at, at).through(*hole, reach, 0.));
            }
        }
        let doors = shell.bent.iter();
        let doors = doors.filter(|(facing, _)| self.n[facing.axis] * facing.sign < -0.01);
        cut.extend(doors.map(|(_, volume)| volume.clone()));
        cut
    }

    /// The outer corner of its slab `by` from its end `at`, or as far that way as the facades
    /// leave: their front may turn back beside the side itself.
    fn corner(at: Vec2, by: Vec2, behind: &[&FacadeCut]) -> Vec2 {
        let out = |p: Vec2| {
            behind.iter().any(|f| {
                let (axis, along) = (f.facing.axis, 1 - f.facing.axis);
                let covered = f.area.min.x <= p[along] && p[along] <= f.area.max.x;
                let front = f.wall.front.at(Vec2::splat(p[along]));
                covered && (p[axis] - front) * f.facing.sign > 0.001
            })
        };
        if !out(at + by) {
            return at + by;
        }
        let (mut inside, mut outside) = (0., 1.);
        for _ in 0..16 {
            let middle = (inside + outside) / 2.;
            match out(at + by * middle) {
                true => outside = middle,
                false => inside = middle,
            }
        }
        at + by * inside
    }

    /// How thick the slab may be, up to `t`, on each part of it (from 0 at `a` to 1 at `b`)
    /// and not come out through a facade.
    fn slabs(self, t: f32, z: (f32, f32), behind: &[&FacadeCut]) -> Vec<([f32; 2], f32)> {
        let Self { a, b, n } = self;
        let mut stops = vec![0., 1.];
        for f in behind {
            let along = 1 - f.facing.axis;
            let (lo, hi) = (a.min(b)[along], a.max(b)[along]);
            let ends = [f.area.min.x, f.area.max.x].into_iter();
            let bends = ends.chain(f.wall.bends(0, lo, hi));
            let places = bends.map(|x| (x - a[along]) / (b[along] - a[along]));
            stops.extend(places.filter(|s| 0.001 < *s && *s < 0.999));
        }
        stops.sort_by(f32::total_cmp);
        stops.dedup();
        let thick = |ends: [f32; 2]| {
            let [from, to] = ends.map(|s| a.lerp(b, s));
            let free = behind.iter().filter_map(|f| {
                let (axis, along) = (f.facing.axis, 1 - f.facing.axis);
                let part = Rect {
                    min: Vec2::new(from.min(to)[along], z.0),
                    max: Vec2::new(from.max(to)[along], z.1),
                };
                let own = [a, b].map(|p| Vec2::new(p[along], p[axis]));
                let wall = Wall {
                    back: Line::through(0, own.to_vec()).ok()?,
                    ..f.wall.clone()
                };
                Some(wall.thinnest(clip(part, f.area)?) * n[axis].abs())
            });
            free.fold(t, f32::min)
        };
        let parts = stops.windows(2).map(|s| [s[0], s[1]]);
        let mut parts: Vec<_> = parts.map(|s| (s, thick(s))).collect();
        if parts.iter().all(|(_, t)| *t == parts[0].1) {
            parts = vec![([0., 1.], parts[0].1)];
        }
        parts.retain(|(_, t)| *t > 0.01);
        parts
    }
}

/// Takes the inside of a convex volume out of a face.
pub(super) fn cut_face(face: &mut Surface, volume: &Brush) {
    let whole = std::mem::take(&mut face.indices);
    let vertices = std::mem::take(&mut face.vertices);
    for t in whole.as_chunks::<3>().0 {
        let t = t.map(|i| vertices[i as usize].clone());
        for t in triangle_minus_planes(t, &volume.planes) {
            let first = face.vertices.len() as u32;
            face.vertices.extend(t);
            face.indices.extend([first, first + 1, first + 2]);
        }
    }
}

/// The sides of the outline that `build_shell` leaves: the oblique ones, and the `joined`. Each
/// oblique one has the style of the side it faces most nearly, and meets its neighbours at the
/// bisectors.
pub(super) fn walls(
    shell: &Shell,
    facades: &[FacadeCut],
    catalog: &Catalog,
    world: &mut World,
) -> usize {
    let p = shell.outline;
    let mut edits = 0;
    let z = (shell.inner.min.z, shell.inner.max.z);
    let outward = |a: Vec2, b: Vec2| -(b - a).normalize().perp();
    for (i, (a, b)) in edges(p).enumerate() {
        let n = outward(a, b);
        let side = Side { a, b, n };
        let axis = usize::from(n.y.abs() > n.x.abs());
        let facing = Facing {
            axis,
            sign: -n[axis].signum(),
        };
        if side.straight() {
            let part = Rect {
                min: Vec2::new(a.min(b)[1 - axis], z.0),
                max: Vec2::new(a.max(b)[1 - axis], z.1),
            };
            if !joined(shell, facing, part, facades) {
                continue;
            }
        }
        let (id, t) = shell.panels.wall(axis, n[axis] < 0.);
        let Some(panel) = catalog.panel(id) else {
            continue;
        };
        let cut = side.cuts(shell, facades);
        let corners = [a.extend(z.0), b.extend(z.0), b.extend(z.1), a.extend(z.1)];
        if let Some(mut face) = panel.face(&corners, (-n).extend(0.), (a - b).extend(0.)) {
            side.lay(&mut face, panel, facing);
            cut.iter().for_each(|volume| cut_face(&mut face, volume));
            if !face.indices.is_empty() {
                world.surfaces.push(face);
                edits += 1;
            }
        }
        let first = world.brushes.len();
        let before = outward(p[(i + p.len() - 1) % p.len()], a);
        let after = outward(b, p[(i + 2) % p.len()]);
        let behind: Vec<&FacadeCut> = side.behind(shell, facades).collect();
        for ([from, to], t) in side.slabs(*t, z, &behind) {
            // It meets the next sides at the bisectors; where the footprint turns in, the slabs
            // cross outside the room and end square.
            let turns_in = |from: Vec2, on: Vec2| from.perp_dot(on) < 0.;
            let joint = |end: bool, other: Vec2, reflex: bool| match end && !reflex {
                true => (n + other) * (t / (1. + n.dot(other))),
                false => n * t,
            };
            let (start, end) = (a.lerp(b, from), a.lerp(b, to));
            let foot = [
                start,
                Side::corner(
                    start,
                    joint(from == 0., before, turns_in(before.perp(), n.perp())),
                    &behind,
                ),
                Side::corner(
                    end,
                    joint(to == 1., after, turns_in(n.perp(), after.perp())),
                    &behind,
                ),
                end,
            ];
            let whole = polygon_brush(&foot, z, UP, Vec3::ZERO, SOLID);
            let pieces = less(whole.into_iter().collect(), &cut);
            // Nor into another part of a room that bends back on itself.
            let own = match convex(p) {
                true => Vec::new(),
                false => volumes(shell.inner, p),
            };
            for brush in less(less(pieces, &own), &shell.keep_out) {
                let sides = brush.planes.len();
                let material = panel.material.to_ascii_lowercase();
                world.brush_side_materials.push(vec![material; sides]);
                world.brushes.push(brush);
            }
        }
        if side.straight() {
            let path = format!("{}/{}", shell.path, super::surface_key(facing));
            let frame = super::front(shell.inner, facing).frame(a[axis]);
            super::label(world, &path, first, frame);
        }
        edits += world.brushes.len() - first;
    }
    edits
}
