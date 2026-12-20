//! Room fixtures and their light: places each storey's fixtures on its surfaces, adds a `light`
//! (the bake's source, as a compiled map keeps it) and a `light_dynamic` (which lights models)
//! per lamp, and bakes the room's faces into a lightmap page of their own, shadowed by the
//! room's slabs, much as a map compiler does for its rooms.

use crate::Catalog;
use crate::building::Level;
use crate::format::LampLight;
use crate::geometry::{Aabb, Facing};
use crate::placed::entity;
use crate::plan::RoomFixture;
use glam::{Vec2, Vec3};
use modkit_core::{Entity, Lightmap, Surface, World};
use std::ops::Range;

/// World units per lightmap texel.
const LUXEL: f32 = 8.;
/// Lightmap page width in texels.
const PAGE: usize = 512;
/// Baked light at the lamp of a full-white, brightness-255 light (linear, 1 = full bright).
const INTENSITY: f32 = 1.5;

/// A lamp's light in world space.
struct Lamp {
    origin: Vec3,
    color: Vec3,
    fifty: f32,
    zero: f32,
}

/// What lights a room: its ambient level and the boxes that cast shadows.
pub struct Lighting<'a> {
    pub ambient: Vec3,
    pub occluders: &'a [Aabb],
}

/// Places every storey's fixtures and bakes `surfaces` (the room's own faces) from their lamps.
pub fn furnish(
    room: &str,
    levels: &[Level],
    catalog: &Catalog,
    (surfaces, lighting): (Range<usize>, Lighting),
    world: &mut World,
) -> usize {
    let mut lamps = Vec::new();
    let mut edits = 0;
    let placed = levels
        .iter()
        .flat_map(|level| level.fixtures.iter().map(move |f| (level.inner, f)));
    for (n, (inner, placed)) in placed.enumerate() {
        let Some(fixture) = catalog.fixture(&placed.fixture) else {
            continue;
        };
        let Some(frame) = SurfaceFrame::of(inner, placed) else {
            continue;
        };
        let name = format!("{room}_{}_{n}", fixture.id);
        for kit in fixture.entities.iter().filter_map(|e| catalog.entity(e)) {
            let origin = frame.point(kit.offset);
            world
                .entities
                .push(entity(kit, &name, origin, frame.yaw + kit.yaw));
            edits += 1;
        }
        if let Some(light) = &fixture.light {
            let origin = frame.point(light.offset);
            world.entities.extend(light_entities(light, &name, origin));
            lamps.push(Lamp {
                origin,
                color: linear(light.color) * light.brightness / 255. * INTENSITY,
                fifty: light.fifty_percent,
                zero: light.zero_percent,
            });
            edits += 2;
        }
    }
    bake(world, surfaces, &lighting, &lamps);
    edits
}

/// Where a fixture sits: a point on a room surface, its tangent axes, the normal into the room,
/// and the yaw that turns local +x along that normal.
struct SurfaceFrame {
    origin: Vec3,
    axes: (usize, usize),
    inward: Vec3,
    yaw: f32,
}

impl SurfaceFrame {
    fn of(inner: Aabb, placed: &RoomFixture) -> Option<Self> {
        let (min, max) = (inner.min, inner.max);
        let (axis, at_min) = match placed.surface.as_str() {
            "ceiling" => (2, false),
            "floor" => (2, true),
            side => {
                let facing = Facing::parse(side)?;
                (facing.axis, facing.sign < 0.)
            }
        };
        let facing = Facing {
            axis,
            sign: if at_min { 1. } else { -1. },
        };
        let (a, b) = facing.tangents();
        let size = max - min;
        let at = placed.at.unwrap_or([size[a] / 2., size[b] / 2.]);
        let mut origin = min;
        origin[a] += at[0];
        origin[b] += at[1];
        origin[axis] = if at_min { min[axis] } else { max[axis] };
        let inward = facing.normal();
        Some(Self {
            origin,
            axes: (a, b),
            inward,
            yaw: inward.y.atan2(inward.x).to_degrees(),
        })
    }
    fn point(&self, [along, across, out]: [f32; 3]) -> Vec3 {
        let mut p = self.origin + self.inward * out;
        p[self.axes.0] += along;
        p[self.axes.1] += across;
        p
    }
}

/// The lamp as Source keeps it: a static `light` with its falloff distances, and a
/// `light_dynamic` reaching to the zero-percent distance for models.
fn light_entities(light: &LampLight, name: &str, origin: Vec3) -> [Entity; 2] {
    let [r, g, b] = light.color.map(|c| c.round() as i32);
    let at = format!("{} {} {}", origin.x, origin.y, origin.z);
    let entity = |pairs: &[(&str, String)]| Entity {
        properties: pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    };
    [
        entity(&[
            ("classname", "light".to_owned()),
            ("targetname", format!("{name}_light")),
            ("origin", at.clone()),
            ("_light", format!("{r} {g} {b} {}", light.brightness)),
            ("_fifty_percent_distance", light.fifty_percent.to_string()),
            ("_zero_percent_distance", light.zero_percent.to_string()),
        ]),
        entity(&[
            ("classname", "light_dynamic".to_owned()),
            ("targetname", format!("{name}_dynamic")),
            ("origin", at),
            ("_light", format!("{r} {g} {b} 255")),
            ("brightness", "1".to_owned()),
            ("distance", light.zero_percent.to_string()),
            ("spawnflags", "0".to_owned()),
        ]),
    ]
}

fn linear(color: [f32; 3]) -> Vec3 {
    Vec3::from(color.map(|c| (c / 255.).powf(2.2)))
}

/// Light reaching `point` on a surface facing `normal`: Lambert times a falloff that halves at
/// the fifty-percent distance and fades out by the zero-percent one, for each lamp no occluder
/// hides.
fn irradiance(lamps: &[Lamp], (point, normal): (Vec3, Vec3), lighting: &Lighting) -> Vec3 {
    lamps.iter().fold(lighting.ambient, |sum, lamp| {
        let to = lamp.origin - point;
        let d = to.length().max(1.);
        let lambert = (to / d).dot(normal).max(0.);
        if lambert == 0.
            || lighting
                .occluders
                .iter()
                .any(|b| blocks(*b, point, lamp.origin))
        {
            return sum;
        }
        let fade = ((lamp.zero - d) / (lamp.zero * 0.25)).clamp(0., 1.);
        let falloff = 1. / (1. + (d / lamp.fifty).powi(2));
        sum + lamp.color * lambert * falloff * fade
    })
}

/// Whether box `b` cuts the open segment from `a` to `z` (a start inside the box counts).
fn blocks(b: Aabb, a: Vec3, z: Vec3) -> bool {
    let (mut enter, mut exit) = (0f32, 1f32);
    let d = z - a;
    for axis in 0..3 {
        if d[axis].abs() < 1e-6 {
            if a[axis] <= b.min[axis] || a[axis] >= b.max[axis] {
                return false;
            }
            continue;
        }
        let (t0, t1) = (
            (b.min[axis] - a[axis]) / d[axis],
            (b.max[axis] - a[axis]) / d[axis],
        );
        enter = enter.max(t0.min(t1));
        exit = exit.min(t0.max(t1));
    }
    enter < exit
}

/// One planar axis-aligned face's place in the page, in texels (with a one-texel border).
struct Slot {
    surface: usize,
    axes: (usize, usize),
    lo: Vec2,
    size: Vec2,
    luxels: (usize, usize),
    corner: (usize, usize),
}

/// Bakes every face in `surfaces` into one new lightmap page and points them at it.
fn bake(world: &mut World, surfaces: Range<usize>, lighting: &Lighting, lamps: &[Lamp]) {
    let mut slots = Vec::new();
    let (mut x, mut y, mut row) = (0, 0, 0);
    for index in surfaces {
        let surface = &world.surfaces[index];
        let Some(first) = surface.vertices.first() else {
            continue;
        };
        let axis = first.normal.abs().max_position();
        let axes = Facing { axis, sign: 1. }.tangents();
        let (lo, hi) = bounds(surface, axes);
        let size = (hi - lo).max(Vec2::ONE);
        let luxels = (
            (size.x / LUXEL).ceil() as usize + 1,
            (size.y / LUXEL).ceil() as usize + 1,
        );
        if x + luxels.0 + 2 > PAGE {
            (x, y, row) = (0, y + row, 0);
        }
        slots.push(Slot {
            surface: index,
            axes,
            lo,
            size,
            luxels,
            corner: (x, y),
        });
        x += luxels.0 + 2;
        row = row.max(luxels.1 + 2);
    }
    let height = y + row;
    if slots.is_empty() || height == 0 {
        return;
    }
    let mut rgba = vec![0u16; PAGE * height * 4];
    let page = world.lightmaps.len();
    for slot in &slots {
        let surface = &mut world.surfaces[slot.surface];
        let normal = surface.vertices[0].normal;
        let plane = surface.vertices[0].position;
        let (w, h) = slot.luxels;
        for j in 0..h + 2 {
            for i in 0..w + 2 {
                // Border texels repeat the edge so filtering never reads a neighbour.
                let f = |k: usize, n: usize| (k.clamp(1, n) - 1) as f32 / (n - 1).max(1) as f32;
                let mut p = plane;
                p[slot.axes.0] = slot.lo.x + f(i, w) * slot.size.x;
                p[slot.axes.1] = slot.lo.y + f(j, h) * slot.size.y;
                // Back onto a face that slants.
                let axis = 3 - slot.axes.0 - slot.axes.1;
                p[axis] -= normal.dot(p - plane) / normal[axis];
                let light = irradiance(lamps, (p + normal * 0.5, normal), lighting);
                let at = ((slot.corner.1 + j) * PAGE + slot.corner.0 + i) * 4;
                for (c, value) in light.to_array().into_iter().chain([1.]).enumerate() {
                    rgba[at + c] = half(value);
                }
            }
        }
        // Texel centres 1..=w span the face edge to edge.
        for v in &mut surface.vertices {
            let t =
                (Vec2::new(v.position[slot.axes.0], v.position[slot.axes.1]) - slot.lo) / slot.size;
            let texel = Vec2::new(
                slot.corner.0 as f32 + 1.5 + t.x * (w - 1) as f32,
                slot.corner.1 as f32 + 1.5 + t.y * (h - 1) as f32,
            );
            v.light_uv = texel / Vec2::new(PAGE as f32, height as f32);
        }
        surface.lightmap = Some(page);
    }
    world.lightmaps.push(Lightmap {
        width: PAGE as u16,
        height: height as u16,
        rgba,
        bump: None,
    });
}

fn bounds(surface: &Surface, (a, b): (usize, usize)) -> (Vec2, Vec2) {
    surface
        .vertices
        .iter()
        .fold((Vec2::MAX, Vec2::MIN), |(lo, hi), v| {
            let p = Vec2::new(v.position[a], v.position[b]);
            (lo.min(p), hi.max(p))
        })
}

/// IEEE half-float bits of a non-negative value (truncating the mantissa).
pub(crate) fn half(value: f32) -> u16 {
    let value = value.clamp(0., 65504.);
    if value < 6.103_515_6e-5 {
        return (value / 5.960_464_5e-8) as u16;
    }
    let bits = value.to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    ((exponent as u32) << 10 | (bits >> 13) & 0x3ff) as u16
}
