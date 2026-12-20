//! Stairs and ladders between storeys, each with the cutout it needs in the slab it passes.

use crate::Catalog;
use crate::building::{Cutout, rect_of};
use crate::format::{LadderKit, Panel, StairsKit};
use crate::geometry::{Aabb, Facing, box_face};
use crate::placed::entity;
use crate::plan::PlacedLink;
use glam::Vec3;
use modkit_core::{Entity, Surface, World};

const SOLID: u32 = 1;
/// The standing player's width: a stairwell opens this far before the first step that needs
/// its headroom, so the hull stepping onto that step never meets the slab's edge.
const HULL: f32 = 32.;
/// The ladder line's top ends this far above the floor it reaches.
const LADDER_TOP: f32 = 2.;

/// Where a link is built: its name, the slab it passes (its storey's ceiling and the next
/// storey's floor) and the inner box of the room its foot stands in.
pub struct Site {
    pub name: String,
    pub span: (f32, f32),
    pub bounds: Aabb,
}

/// A link's frame: its foot, the horizontal direction it climbs or faces, and that turned left.
struct Frame {
    origin: Vec3,
    forward: Vec3,
    left: Vec3,
    yaw: f32,
}

impl Frame {
    fn new(link: &PlacedLink) -> Self {
        let yaw = link.yaw.rem_euclid(360.);
        let (s, c) = yaw.to_radians().sin_cos();
        let forward = Vec3::new(c.round(), s.round(), 0.);
        Self {
            origin: Vec3::from(link.origin),
            forward,
            left: Vec3::new(-forward.y, forward.x, 0.),
            yaw,
        }
    }
    fn point(&self, [f, l, u]: [f32; 3]) -> Vec3 {
        self.origin + self.forward * f + self.left * l + Vec3::Z * u
    }
    /// The box between two frame points.
    fn span(&self, a: [f32; 3], b: [f32; 3]) -> Aabb {
        let (a, b) = (self.point(a), self.point(b));
        Aabb {
            min: a.min(b),
            max: a.max(b),
        }
    }
}

/// Builds one stairs or ladder up to the next storey above its foot and records its cutout.
pub fn place(
    link: &PlacedLink,
    site: &Site,
    catalog: &Catalog,
    world: &mut World,
    cutouts: &mut Vec<Cutout>,
) -> usize {
    let frame = Frame::new(link);
    let span = site.span;
    if let Some(kit) = catalog.stairs(&link.link) {
        return stairs(
            (kit, link.hollow),
            (&frame, site, span),
            catalog,
            world,
            cutouts,
        );
    }
    if let Some(kit) = catalog.ladder(&link.link) {
        return ladder(kit, (&frame, site, span), catalog, world, cutouts);
    }
    0
}

/// Steps up from the floor, each a box up to its tread: from the floor, or a slab as thick as
/// `hollow` with nothing under it. The top step is flush with the floor above. Side and back faces against the room's walls are left out.
fn stairs(
    (kit, hollow): (&StairsKit, Option<f32>),
    (frame, site, (under, top)): (&Frame, &Site, (f32, f32)),
    catalog: &Catalog,
    world: &mut World,
    cutouts: &mut Vec<Cutout>,
) -> usize {
    let panels = (
        catalog.panel(&kit.treads),
        catalog.panel(&kit.risers),
        catalog.panel(&kit.sides),
    );
    let (Some(treads), Some(risers), Some(sides)) = panels else {
        return 0;
    };
    let height = top - frame.origin.z;
    let steps = (height / kit.max_rise).ceil().max(1.) as usize;
    let rise = height / steps as f32;
    let half = kit.width / 2.;
    let mut faces = Vec::new();
    for i in 1..=steps {
        let (f0, f1) = ((i - 1) as f32 * kit.tread, i as f32 * kit.tread);
        let (z0, z1) = ((i - 1) as f32 * rise, i as f32 * rise);
        let foot = hollow.map_or(0., |thickness| (z1 - thickness).max(0.));
        let step = frame.span([f0, -half, foot], [f1, half, z1]);
        world.brushes.push(step.brush(SOLID));
        world
            .brush_side_materials
            .push(vec![treads.material.to_ascii_lowercase(); 6]);
        let riser = frame.span([f0, -half, z0.max(foot)], [f1, half, z1]);
        faces.extend([
            outer_face(treads, Vec3::Z, step, site.bounds),
            outer_face(risers, -frame.forward, riser, site.bounds),
            outer_face(sides, frame.left, step, site.bounds),
            outer_face(sides, -frame.left, step, site.bounds),
        ]);
        if hollow.is_some() {
            faces.push(outer_face(sides, -Vec3::Z, step, site.bounds));
        }
        if i == steps || hollow.is_some() {
            faces.push(outer_face(sides, frame.forward, step, site.bounds));
        }
    }
    // The first step whose standing player would reach the slab's underside.
    let first = (1..=steps)
        .find(|&i| frame.origin.z + i as f32 * rise + kit.headroom > under)
        .unwrap_or(steps);
    let from = ((first - 1) as f32 * kit.tread - HULL).max(0.);
    let well = frame.span([from, -half, 0.], [steps as f32 * kit.tread, half, 0.]);
    cutouts.push(Cutout {
        floor: top,
        rect: rect_of(well.min.truncate(), well.max.truncate()),
    });
    let built = faces.iter().flatten().count();
    world.surfaces.extend(faces.into_iter().flatten());
    steps + built
}

/// The face of box `b` toward the axis direction `toward`, unless it lies on a wall of `room`.
fn outer_face(panel: &Panel, toward: Vec3, b: Aabb, room: Aabb) -> Option<Surface> {
    let axis = toward.abs().max_position();
    let sign = toward[axis].signum();
    let at = if sign > 0. { b.max[axis] } else { b.min[axis] };
    if axis < 2 && (at <= room.min[axis] || at >= room.max[axis]) {
        return None;
    }
    let facing = Facing { axis, sign };
    Some(box_face(&panel.material, facing, at, b, panel.repeat))
}

/// Model segments stacked from the foot, the `func_useableladder` line out from the wall, its
/// dismount points, and the hatch in the slab above.
fn ladder(
    kit: &LadderKit,
    (frame, site, (_, top)): (&Frame, &Site, (f32, f32)),
    catalog: &Catalog,
    world: &mut World,
    cutouts: &mut Vec<Cutout>,
) -> usize {
    let height = top - frame.origin.z;
    let segments = (height / kit.segment).ceil().max(1.) as usize;
    let name = &site.name;
    let mut edits = 0;
    for e in kit.entities.iter().filter_map(|e| catalog.entity(e)) {
        for s in 0..segments {
            let [f, l, u] = e.offset;
            let origin = frame.point([f, l, u + s as f32 * kit.segment]);
            world
                .entities
                .push(entity(e, name, origin, frame.yaw + e.yaw));
            edits += 1;
        }
    }
    let text = |p: Vec3| format!("{} {} {}", p.x, p.y, p.z);
    let foot = frame.point([kit.standoff, 0., 0.]);
    let head = frame.point([kit.standoff, 0., height + LADDER_TOP]);
    let keys = |pairs: &[(&str, String)]| Entity {
        properties: pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    };
    world.entities.push(keys(&[
        ("classname", "func_useableladder".to_owned()),
        ("targetname", name.clone()),
        ("origin", text(foot)),
        ("point0", text(foot)),
        ("point1", text(head)),
        ("spawnflags", "0".to_owned()),
    ]));
    let bottom = kit.bottom_dismounts.iter().map(|&d| frame.point(d));
    let upper = kit
        .top_dismounts
        .iter()
        .map(|&[f, l, u]| frame.point([f, l, u + height]));
    for spot in bottom.chain(upper) {
        world.entities.push(keys(&[
            ("classname", "info_ladder_dismount".to_owned()),
            ("origin", text(spot)),
            ("target", name.clone()),
        ]));
        edits += 1;
    }
    let half = kit.hatch[0] / 2.;
    let hatch = frame.span([0., -half, 0.], [kit.hatch[1], half, 0.]);
    cutouts.push(Cutout {
        floor: top,
        rect: rect_of(hatch.min.truncate(), hatch.max.truncate()),
    });
    edits + 1
}
