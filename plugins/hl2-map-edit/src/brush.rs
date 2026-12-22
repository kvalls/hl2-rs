//! Brush operations on a decoded world: read, create, update and delete axis-aligned brushes
//! together with their collision planes, side materials and visible faces.
//!
//! A brush's faces are the triangles on its side planes, inside its bounds and facing out of
//! it. Indices stay valid: brushes and surfaces are changed in place or appended, and a deleted
//! brush becomes an empty one (no planes, no contents), which collision and traces skip.

use crate::geometry::{Aabb, Facing, Rect, box_face, triangle_in_rect, triangle_minus_rect};
use glam::{Vec2, Vec3};
use modkit_core::{Brush, Surface, Vertex, World, look};

/// Source `CONTENTS_SOLID`.
pub const SOLID: u32 = 1;
/// Contents a player sees: solid, window (`CONTENTS_WINDOW`) and grate (`CONTENTS_GRATE`), not
/// clip or trigger brushes.
pub const VISIBLE: u32 = SOLID | 2 | 8;

/// Of a brush with a see-through side (`CONTENTS_WINDOW`, `CONTENTS_TRANSLUCENT`): it stops what
/// moves but not light.
const SEEN_THROUGH: u32 = 2 | 0x1000_0000;

/// The contents of a brush with these sides, `own` if none is seen through: as the map's compiler
/// has it, one such side makes the whole brush a window.
pub fn contents(own: u32, sides: &[String]) -> u32 {
    match sides.iter().any(|m| look::is_see_through(m)) {
        true => own & !SOLID | SEEN_THROUGH,
        false => own,
    }
}

/// Whether a brush is a window by the look of a side.
pub fn is_seen_through(world: &World, index: usize) -> bool {
    let window = world.brushes[index].contents & SEEN_THROUGH == SEEN_THROUGH;
    window && {
        let sides = world.brush_side_materials.get(index);
        sides.is_some_and(|s| s.iter().any(|m| look::is_see_through(m)))
    }
}

/// The six sides of a box, in [`Aabb::brush`] plane order.
pub const SIDES: [Facing; 6] = [
    Facing { axis: 0, sign: -1. },
    Facing { axis: 0, sign: 1. },
    Facing { axis: 1, sign: -1. },
    Facing { axis: 1, sign: 1. },
    Facing { axis: 2, sign: -1. },
    Facing { axis: 2, sign: 1. },
];

/// Materials per side, in [`SIDES`] order, and the texture mapping of faces made for them.
#[derive(Clone, Debug, PartialEq)]
pub struct Sides {
    pub materials: [String; 6],
    pub texture: Texture,
}

impl Sides {
    pub fn all(material: &str, texture: Texture) -> Self {
        Self {
            materials: std::array::from_fn(|_| material.to_ascii_lowercase()),
            texture,
        }
    }
}

/// Whether faces of a material are drawn: tool materials (`tools/toolsnodraw`) mark sides that
/// are not, except the plain black one.
pub fn is_shown(material: &str) -> bool {
    let material = material.to_ascii_lowercase();
    !material.is_empty()
        && (!material.starts_with("tools/") || material.starts_with("tools/toolsblack"))
}

/// The first brush a ray meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub brush: usize,
    pub distance: f32,
    /// The side it entered through.
    pub normal: Vec3,
    /// Where it entered.
    pub point: Vec3,
}

/// A brush's box; `None` for a deleted or non-axial brush.
pub fn bounds(world: &World, index: usize) -> Option<Aabb> {
    world.brushes.get(index).and_then(Aabb::of_brush)
}

/// Brushes (not deleted, axial) overlapping `region`, in index order.
pub fn find(world: &World, region: Aabb) -> Vec<usize> {
    (0..world.brushes.len())
        .filter(|&i| bounds(world, i).is_some_and(|b| overlaps(b, region)))
        .collect()
}

/// The brush whose box is `b`, to a unit.
pub fn by_bounds(world: &World, b: Aabb) -> Option<usize> {
    (0..world.brushes.len()).find(|&i| {
        bounds(world, i).is_some_and(|own| {
            (own.min - b.min).abs().max_element() < 1. && (own.max - b.max).abs().max_element() < 1.
        })
    })
}

/// The first brush with contents in `mask` along the ray `(origin, direction)`, within `range`.
pub fn hit(world: &World, ray: (Vec3, Vec3), range: f32, mask: u32) -> Option<Hit> {
    Picker::new(world, mask).hit(ray, range)
}

/// Ray picks against a world's brushes, with each brush's box (padded for the trace's own
/// epsilon) gathered once for many rays: most brushes are nowhere near a ray, and the box rules
/// them out before the full plane sweep.
pub struct Picker<'a> {
    world: &'a World,
    mask: u32,
    /// Per brush: skipped (`None`), or its padded box when it has one.
    boxes: Vec<Option<Option<Aabb>>>,
}

impl<'a> Picker<'a> {
    pub fn new(world: &'a World, mask: u32) -> Self {
        let boxes = world
            .brushes
            .iter()
            .map(|brush| {
                (!brush.planes.is_empty() && brush.contents & mask != 0).then(|| {
                    Aabb::enclosing(brush).map(|b| Aabb {
                        min: b.min - 1.,
                        max: b.max + 1.,
                    })
                })
            })
            .collect();
        Self { world, mask, boxes }
    }

    /// The first brush along the ray `(origin, direction)` within `range`.
    pub fn hit(&self, ray: (Vec3, Vec3), range: f32) -> Option<Hit> {
        let (origin, direction) = (ray.0, ray.1.normalize_or_zero());
        let end = origin + direction * range;
        let mut best: Option<Hit> = None;
        for (index, padded) in self.boxes.iter().enumerate() {
            let Some(padded) = padded else {
                continue;
            };
            let limit = best.map_or(range, |b| b.distance) + 1.;
            if padded.is_some_and(|b| b.ray_entry(origin, direction, limit).is_none()) {
                continue;
            }
            let brush = &self.world.brushes[index];
            let trace = modkit_core::trace_brushes(
                std::slice::from_ref(brush),
                origin,
                end,
                Vec3::ZERO,
                Vec3::ZERO,
                self.mask,
            );
            let distance = trace.fraction * range;
            if trace.fraction < 1.
                && !trace.start_solid
                && best.is_none_or(|b| distance < b.distance)
            {
                best = Some(Hit {
                    brush: index,
                    distance,
                    normal: trace.normal,
                    point: origin + direction * distance,
                });
            }
        }
        best
    }
}

/// Takes the grass from everything `b` touches: the compiler grows it from a face's material, and
/// the face is gone, covered or of another one.
fn bare(world: &mut World, b: Aabb) {
    let b = b.expanded(1.);
    world.bare.push([b.min, b.max]);
}

/// Appends a box brush with `contents` and its six faces; returns its index.
pub fn add(world: &mut World, b: Aabb, sides: &Sides, contents: u32) -> usize {
    let index = world.brushes.len();
    pad_materials(world);
    bare(world, b);
    world.brushes.push(b.brush(contents));
    world.brush_side_materials.push(sides.materials.to_vec());
    for (&facing, material) in SIDES.iter().zip(&sides.materials) {
        push_face(
            world,
            material,
            (facing, side_at(b, facing)),
            b,
            sides.texture,
        );
    }
    index
}

/// Moves or resizes a brush to `b`, keeping its index, contents and side materials. Its six
/// faces are made again, each with the material its old face showed (else the side's) and
/// `texture`, or with no texture given, the old face's texture repeat. Returns how many
/// surfaces changed.
pub fn reshape(
    world: &mut World,
    index: usize,
    b: Aabb,
    texture: Option<Texture>,
) -> Result<usize, String> {
    if b.is_empty() {
        return Err(format!("brush {index}: an empty box"));
    }
    let old = sides(world, index).ok_or_else(|| format!("brush {index}: not an axial brush"))?;
    let contents = world.brushes[index].contents;
    let edits = remove(world, index)?;
    world.brushes[index] = b.brush(contents);
    world.brush_side_materials[index] = old.iter().map(|s| s.material.clone()).collect();
    for side in old {
        let (material, repeat) = side
            .face
            .unwrap_or_else(|| (side.material, Texture::default().repeat));
        let texture = texture.unwrap_or(Texture {
            repeat,
            offset: Vec2::ZERO,
            angle: 0.,
        });
        let at = side_at(b, side.facing);
        push_face(world, &material, (side.facing, at), b, texture);
    }
    Ok(edits + 6)
}

/// One face of box `b` on the plane `facing.axis = at`, front toward `facing`.
fn push_face(
    world: &mut World,
    material: &str,
    (facing, at): (Facing, f32),
    b: Aabb,
    texture: Texture,
) {
    world
        .surfaces
        .push(face(material, (facing, at), b, texture));
}

/// The face of box `b` on the plane `facing.axis = at`, front toward `facing`.
pub(crate) fn face(
    material: &str,
    (facing, at): (Facing, f32),
    b: Aabb,
    texture: Texture,
) -> Surface {
    let mut face = box_face(material, facing, at, b, texture.repeat);
    for v in &mut face.vertices {
        v.uv = texture.uv(v.position, facing);
    }
    face
}

/// Deletes a brush and its faces; returns how many surfaces changed.
pub fn remove(world: &mut World, index: usize) -> Result<usize, String> {
    removed(world, index).map(|surfaces| surfaces.len())
}

/// Deletes a brush and its faces; returns the surfaces that changed, in order.
pub fn removed(world: &mut World, index: usize) -> Result<Vec<usize>, String> {
    let b = bounds(world, index).ok_or_else(|| format!("brush {index}: not an axial brush"))?;
    bare(world, b);
    let mut edits = std::collections::BTreeSet::new();
    for facing in SIDES {
        edits.extend(erased(
            world,
            facing,
            side_at(b, facing),
            side_rect(b, facing),
        ));
    }
    world.brushes[index] = Brush {
        planes: Vec::new(),
        contents: 0,
    };
    if let Some(materials) = world.brush_side_materials.get_mut(index) {
        materials.clear();
    }
    Ok(edits.into_iter().collect())
}

/// Cuts `hole` through a brush: the brush splits into axial pieces around it, the hole is cut
/// out of the brush's faces it reaches, and its walls inside the brush get `walls` faces.
/// Returns how many brushes and surfaces changed.
pub fn cut(world: &mut World, index: usize, hole: Aabb, walls: &Sides) -> Result<usize, String> {
    let b = bounds(world, index).ok_or_else(|| format!("brush {index}: not an axial brush"))?;
    let inside = Aabb {
        min: b.min.max(hole.min),
        max: b.max.min(hole.max),
    };
    if inside.is_empty() {
        return Err(format!("brush {index}: the hole misses it"));
    }
    let mut edits = usize::from(split(world, index, &[hole], &walls.materials[0]));
    for (i, facing) in SIDES.into_iter().enumerate() {
        let at = side_at(inside, facing);
        if (at - side_at(b, facing)).abs() < 0.01 {
            // The hole reaches this side of the brush: an opening in its faces.
            edits += erase(world, facing, at, side_rect(inside, facing));
        } else {
            // A wall of the hole inside the brush, facing into the hole.
            let into = Facing {
                axis: facing.axis,
                sign: -facing.sign,
            };
            push_face(
                world,
                &walls.materials[i],
                (into, at),
                inside,
                walls.texture,
            );
            edits += 1;
        }
    }
    Ok(edits)
}

/// Replaces a brush by its pieces around `holes`: the first piece in place, the rest appended.
/// Pieces keep the side materials of the planes they share with it; new sides get `new_side`.
/// Returns whether the brush changed.
pub fn split(world: &mut World, index: usize, holes: &[Aabb], new_side: &str) -> bool {
    let Some(b) = bounds(world, index) else {
        return false;
    };
    let mut pieces = vec![b];
    for &hole in holes {
        pieces = pieces.into_iter().flat_map(|p| p.subtract(hole)).collect();
    }
    if pieces.len() == 1 && pieces[0] == b {
        return false;
    }
    pad_materials(world);
    let old = world.brushes[index].clone();
    let old_materials = world.brush_side_materials[index].clone();
    let side_materials = |brush: &Brush| -> Vec<String> {
        brush
            .planes
            .iter()
            .map(|p| {
                old.planes
                    .iter()
                    .position(|o| o.normal.dot(p.normal) > 0.999)
                    .and_then(|i| old_materials.get(i).cloned())
                    .unwrap_or_else(|| new_side.to_ascii_lowercase())
            })
            .collect()
    };
    let mut bricks = pieces.into_iter().map(|p| p.brush(old.contents));
    let Some(first) = bricks.next() else {
        // Nothing of the brush is left.
        world.brushes[index] = Brush {
            planes: Vec::new(),
            contents: 0,
        };
        world.brush_side_materials[index].clear();
        return true;
    };
    world.brush_side_materials[index] = side_materials(&first);
    world.brushes[index] = first;
    for brick in bricks {
        world.brush_side_materials.push(side_materials(&brick));
        world.brushes.push(brick);
    }
    true
}

/// How a side is painted: a material, a texture mapping, or both (`None` keeps the current).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Paint {
    pub material: Option<String>,
    pub texture: Option<Texture>,
}

/// A world-planar texture mapping: `repeat` units per texture tile, shifted by `offset` units
/// along the side's two tangent axes and turned `angle` degrees about them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Texture {
    pub repeat: f32,
    pub offset: Vec2,
    pub angle: f32,
}

impl Default for Texture {
    fn default() -> Self {
        Self {
            repeat: 128.,
            offset: Vec2::ZERO,
            angle: 0.,
        }
    }
}

impl Texture {
    pub fn uv(self, position: Vec3, facing: Facing) -> Vec2 {
        let (a, b) = facing.tangents();
        let (u, v) = (position[a], -position[b]);
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let turned = Vec2::new(u * cos - v * sin, u * sin + v * cos);
        (turned + self.offset) / self.repeat
    }
}

/// Paints one side of a brush: its side material and its faces, which move to surfaces of the
/// new material keeping their lightmap coordinates (a new mapping recomputes texture
/// coordinates). Returns how many surfaces changed.
pub fn paint(
    world: &mut World,
    index: usize,
    side: Facing,
    paint: &Paint,
) -> Result<usize, String> {
    painted(world, index, side, paint, |_| true).map(|added| added.len())
}

/// Whether `paint_live` can paint a side: it shows its recorded material, or nothing at all.
/// Any other face may be a decal, which only a reload tells apart from the side's own.
pub fn paints_live(world: &World, index: usize, side: Facing) -> bool {
    let sides = sides(world, index).unwrap_or_default();
    let own = sides.into_iter().find(|s| s.facing == side);
    own.is_none_or(|s| s.face.is_none() || shows(world, index, side, &s.material))
}

/// `paint` on a map that is running, whose surfaces also hold decals and static props: only the
/// side's own faces (those of its recorded material) are painted. Returns the surfaces that
/// changed, in order.
pub fn paint_live(
    world: &mut World,
    index: usize,
    side: Facing,
    paint: &Paint,
) -> Result<Vec<usize>, String> {
    let sides = sides(world, index).unwrap_or_default();
    let recorded = sides.into_iter().find(|s| s.facing == side);
    let recorded = recorded.map(|s| s.material).unwrap_or_default();
    let own = |s: &Surface| s.material.eq_ignore_ascii_case(&recorded);
    let mut changed = Vec::new();
    for (from, to) in painted(world, index, side, paint, own)? {
        changed.extend([from, to]);
    }
    changed.sort_unstable();
    Ok(changed)
}

/// Whether a face of `material` lies on a brush's side.
fn shows(world: &World, index: usize, side: Facing, material: &str) -> bool {
    let Some(b) = bounds(world, index) else {
        return false;
    };
    let (at, rect) = (side_at(b, side), side_rect(b, side));
    let own = world.surfaces.iter();
    own.filter(|s| s.material.eq_ignore_ascii_case(material))
        .any(|s| {
            s.indices.as_chunks::<3>().0.iter().any(|t| {
                let tri = t.map(|i| &s.vertices[i as usize]);
                on_side(tri, side, at) && touches(tri, side.tangents(), rect)
            })
        })
}

/// Paints the faces on one side of a brush whose surface `own` takes; returns, for each surface
/// faces left, that surface and the new one they moved to.
fn painted(
    world: &mut World,
    index: usize,
    side: Facing,
    paint: &Paint,
    own: impl Fn(&Surface) -> bool,
) -> Result<Vec<(usize, usize)>, String> {
    let b = bounds(world, index).ok_or_else(|| format!("brush {index}: not an axial brush"))?;
    pad_materials(world);
    let plane = world.brushes[index]
        .planes
        .iter()
        .position(|p| p.normal.dot(side.normal()) > 0.999)
        .ok_or_else(|| format!("brush {index}: no side facing {side:?}"))?;
    if let Some(material) = &paint.material {
        if side.axis == 2 && side.sign > 0. {
            let top = Vec3::new(b.min.x, b.min.y, b.max.z);
            bare(
                world,
                Aabb {
                    min: top,
                    max: b.max,
                },
            );
        }
        let count = world.brushes[index].planes.len();
        let materials = &mut world.brush_side_materials[index];
        if materials.len() < count {
            materials.resize(count, String::new());
        }
        materials[plane] = material.to_ascii_lowercase();
    }
    let (at, rect) = (side_at(b, side), side_rect(b, side));
    let mut moved = Vec::new();
    for (from, surface) in world.surfaces.iter_mut().enumerate() {
        if !own(surface) {
            continue;
        }
        let inside = clip_surface(surface, side, at, rect);
        if inside.is_empty() {
            continue;
        }
        let mut painted = Surface {
            background: surface.background,
            material: paint
                .material
                .as_deref()
                .map_or_else(|| surface.material.clone(), str::to_ascii_lowercase),
            vertices: Vec::new(),
            indices: Vec::new(),
            lightmap: surface.lightmap,
            flex_source: None,
        };
        for mut tri in inside {
            if let Some(texture) = paint.texture {
                for v in &mut tri {
                    v.uv = texture.uv(v.position, side);
                }
            }
            let base = painted.vertices.len() as u32;
            painted.vertices.extend(tri);
            painted.indices.extend([base, base + 1, base + 2]);
        }
        moved.push((from, painted));
    }
    let first = world.surfaces.len();
    let (from, surfaces): (Vec<_>, Vec<_>) = moved.into_iter().unzip();
    world.surfaces.extend(surfaces);
    Ok(from.into_iter().zip(first..).collect())
}

/// What one side of a brush shows: its recorded material and, from its first face, the face's
/// material and texture repeat (units per tile along the side's first tangent axis).
#[derive(Clone, Debug, PartialEq)]
pub struct SideInfo {
    pub facing: Facing,
    pub material: String,
    pub face: Option<(String, f32)>,
}

/// Every side of an axial brush, in [`SIDES`] order.
pub fn sides(world: &World, index: usize) -> Option<Vec<SideInfo>> {
    let b = bounds(world, index)?;
    let brush = &world.brushes[index];
    let recorded = world.brush_side_materials.get(index);
    Some(
        SIDES
            .iter()
            .map(|&facing| {
                let material = brush
                    .planes
                    .iter()
                    .position(|p| p.normal.dot(facing.normal()) > 0.999)
                    .and_then(|i| recorded.and_then(|m| m.get(i)).cloned())
                    .unwrap_or_default();
                let face = side_face(world, b, facing);
                SideInfo {
                    facing,
                    material,
                    face,
                }
            })
            .collect(),
    )
}

fn side_face(world: &World, b: Aabb, facing: Facing) -> Option<(String, f32)> {
    let (at, rect) = (side_at(b, facing), side_rect(b, facing));
    let (a, c) = facing.tangents();
    world.surfaces.iter().find_map(|surface| {
        (0..surface.indices.len() / 3).find_map(|t| {
            let tri = [0, 1, 2].map(|k| &surface.vertices[surface.indices[t * 3 + k] as usize]);
            if !on_side(tri, facing, at) || !touches(tri, (a, c), rect) {
                return None;
            }
            // Texture coordinates are affine in the tangent position on a planar face: solve
            // for their rate of change along the first tangent axis.
            let (d1, d2) = (
                tri[1].position - tri[0].position,
                tri[2].position - tri[0].position,
            );
            let det = d1[a] * d2[c] - d2[a] * d1[c];
            if det.abs() < 1e-6 {
                return None;
            }
            let (e1, e2) = (tri[1].uv - tri[0].uv, tri[2].uv - tri[0].uv);
            let along = (e1 * d2[c] - e2 * d1[c]) / det;
            let repeat = if along.length() > 1e-6 {
                1. / along.length()
            } else {
                0.
            };
            Some((surface.material.clone(), repeat))
        })
    })
}

/// Removes the part inside `rect` of every face on the plane `facing.axis = at` that faces
/// `facing`; returns how many surfaces changed.
pub fn erase(world: &mut World, facing: Facing, at: f32, rect: Rect) -> usize {
    erased(world, facing, at, rect).len()
}

/// `erase`, returning the indices of the surfaces that changed.
pub fn erased(world: &mut World, facing: Facing, at: f32, rect: Rect) -> Vec<usize> {
    let surfaces = world.surfaces.iter_mut().enumerate();
    let clip = |(i, s)| (!clip_surface(s, facing, at, rect).is_empty()).then_some(i);
    surfaces.filter_map(clip).collect()
}

/// Cuts `rect` out of the faces of `surface` on the plane `facing.axis = at` facing `facing`,
/// and returns the triangles cut out (texture and lightmap coordinates kept: affine on a
/// planar face).
fn clip_surface(surface: &mut Surface, facing: Facing, at: f32, rect: Rect) -> Vec<[Vertex; 3]> {
    let tangents = facing.tangents();
    let mut keep = Vec::with_capacity(surface.indices.len());
    let mut outside = Vec::new();
    let mut inside = Vec::new();
    for t in 0..surface.indices.len() / 3 {
        let tri_indices = [0, 1, 2].map(|k| surface.indices[t * 3 + k]);
        let refs = tri_indices.map(|i| &surface.vertices[i as usize]);
        if !on_side(refs, facing, at) || !touches(refs, tangents, rect) {
            keep.extend(tri_indices);
            continue;
        }
        let tri = refs.map(Vertex::clone);
        let cut = triangle_in_rect(tri.clone(), tangents, rect);
        if cut.is_empty() {
            keep.extend(tri_indices);
            continue;
        }
        inside.extend(cut);
        outside.extend(triangle_minus_rect(tri, tangents, rect));
    }
    if inside.is_empty() {
        return inside;
    }
    for tri in outside {
        let base = surface.vertices.len() as u32;
        surface.vertices.extend(tri);
        keep.extend([base, base + 1, base + 2]);
    }
    surface.indices = keep;
    inside
}

/// Whether a triangle lies on the plane `facing.axis = at` and faces `facing`. Judged by the
/// vertex normal (decoded faces carry their plane's), not the winding, which hosts may flip for
/// rendering after the edits ran. A static prop's triangle (it has bone weights), which a
/// running map keeps among its surfaces, is never a brush's.
pub(crate) fn on_side(tri: [&Vertex; 3], facing: Facing, at: f32) -> bool {
    tri[0].skin.is_none()
        && tri
            .iter()
            .all(|v| (v.position[facing.axis] - at).abs() <= 0.5)
        && tri[0].normal.dot(facing.normal()) > 0.5
}

pub(crate) fn touches(tri: [&Vertex; 3], (a, b): (usize, usize), rect: Rect) -> bool {
    let lo = tri.iter().fold(Vec2::MAX, |m, v| {
        m.min(Vec2::new(v.position[a], v.position[b]))
    });
    let hi = tri.iter().fold(Vec2::MIN, |m, v| {
        m.max(Vec2::new(v.position[a], v.position[b]))
    });
    lo.x < rect.max.x && hi.x > rect.min.x && lo.y < rect.max.y && hi.y > rect.min.y
}

/// The plane coordinate of a box side.
pub fn side_at(b: Aabb, facing: Facing) -> f32 {
    if facing.sign > 0. {
        b.max[facing.axis]
    } else {
        b.min[facing.axis]
    }
}

/// A box side in its tangent coordinates.
pub fn side_rect(b: Aabb, facing: Facing) -> Rect {
    let (x, y) = facing.tangents();
    Rect {
        min: Vec2::new(b.min[x], b.min[y]),
        max: Vec2::new(b.max[x], b.max[y]),
    }
}

fn overlaps(a: Aabb, b: Aabb) -> bool {
    a.min.cmplt(b.max).all() && a.max.cmpgt(b.min).all()
}

/// Side materials parallel to the brushes (a loader that recorded none leaves it empty).
fn pad_materials(world: &mut World) {
    if world.brush_side_materials.len() < world.brushes.len() {
        world
            .brush_side_materials
            .resize(world.brushes.len(), Vec::new());
    }
}
