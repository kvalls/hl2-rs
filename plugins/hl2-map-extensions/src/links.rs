//! Stairs and ladders between storeys, each with the cutout it needs in the slab it passes.

use crate::Catalog;
use crate::beam::Profile;
use crate::building::{Cutout, rect_of};
use crate::format::{LadderKit, Panel, StairsKit};
use crate::geometry::{Aabb, Facing};
use crate::placed::entity;
use crate::plan::PlacedLink;
use glam::{Vec2, Vec3};
use modkit_core::world_extension::NavLadder;
use modkit_core::{Entity, Surface, World};

const SOLID: u32 = 1;
/// The standing player's width: a stairwell opens this far before the first step that needs
/// its headroom, so the hull stepping onto that step never meets the slab's edge.
const HULL: f32 = 32.;
/// How far out from the ladder line a character stands to climb: half its width and the 8 of the
/// engine's climb nodes (Source SDK `game/server/ai_node.h` NODE_CLIMB_OFFSET).
pub(crate) const CLIMBER: f32 = 24.;
/// The ladder line's top ends this far above the floor it reaches.
const LADDER_TOP: f32 = 2.;

/// Where a link is built: its name, the slab it passes (its storey's ceiling and the next
/// storey's floor) and the inner box of the room its foot stands in.
pub struct Site {
    pub name: String,
    pub span: (f32, f32),
    pub bounds: Aabb,
    pub levels: Levels,
}

/// The heights of the floors at a link's foot and top, and of the lowest ceiling over it.
#[derive(Clone, Copy)]
pub struct Levels {
    pub foot: f32,
    pub arrive: f32,
    pub under: f32,
}

/// A link's frame: its foot, the horizontal direction it climbs or faces, and that turned left.
struct Frame {
    origin: Vec3,
    forward: Vec3,
    left: Vec3,
    yaw: f32,
}

impl Frame {
    fn new(link: &PlacedLink, foot: f32) -> Self {
        let yaw = link.yaw.rem_euclid(360.);
        let (s, c) = yaw.to_radians().sin_cos();
        let forward = Vec3::new(c.round(), s.round(), 0.);
        Self {
            origin: Vec3::new(link.origin[0], link.origin[1], foot),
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
    let frame = Frame::new(link, site.levels.foot);
    let span = site.span;
    if let Some(kit) = catalog.stairs(&link.link) {
        return stairs(
            (kit, link.hollow, link.beam),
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
    (kit, hollow, beam): (&StairsKit, Option<f32>, f32),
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
    let height = site.levels.arrive - frame.origin.z;
    let under = under.min(site.levels.under);
    let steps = (height / kit.max_rise).ceil().max(1.) as usize;
    let rise = height / steps as f32;
    let half = kit.width / 2.;
    let mut faces = Vec::new();
    // Planks stand inside the width, at the ends with no wall.
    let length = steps as f32 * kit.tread;
    let flight = frame.span([0., -half, 0.], [length, half, height]);
    let open = |toward: Vec3| beam > 0. && !at_wall(toward, flight, site.bounds);
    let right = -half + if open(-frame.left) { beam } else { 0. };
    let left = half - if open(frame.left) { beam } else { 0. };
    for i in 1..=steps {
        let (f0, f1) = ((i - 1) as f32 * kit.tread, i as f32 * kit.tread);
        let (z0, z1) = ((i - 1) as f32 * rise, i as f32 * rise);
        let foot = hollow.map_or(0., |thickness| (z1 - thickness).max(0.));
        let step = frame.span([f0, right, foot], [f1, left, z1]);
        world.brushes.push(step.brush(SOLID));
        world
            .brush_side_materials
            .push(vec![treads.material.to_ascii_lowercase(); 6]);
        let riser = frame.span([f0, right, z0.max(foot)], [f1, left, z1]);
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
    let profile = Profile {
        steps,
        step: Vec2::new(kit.tread, rise),
        thickness: hollow.unwrap_or(0.),
    };
    let planks = kit.beams.as_ref().and_then(|id| catalog.panel(id));
    let mut planked = 0;
    for across in [[-half, right], [left, half]] {
        if across[0] < across[1] {
            let shown = (planks.unwrap_or(sides), site.bounds);
            let plank = profile.build(|p| frame.point(p), across, shown, world);
            faces.extend(plank.into_iter().map(Some));
            planked += 1;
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
    steps + planked + built
}

/// Whether the side of `b` toward an axis direction lies on that wall of `room`.
fn at_wall(toward: Vec3, b: Aabb, room: Aabb) -> bool {
    let axis = toward.abs().max_position();
    match toward[axis] > 0. {
        true => b.max[axis] >= room.max[axis],
        false => b.min[axis] <= room.min[axis],
    }
}

/// The face of box `b` toward the axis direction `toward`, unless it lies on a wall of `room`.
fn outer_face(panel: &Panel, toward: Vec3, b: Aabb, room: Aabb) -> Option<Surface> {
    let axis = toward.abs().max_position();
    let sign = toward[axis].signum();
    let at = if sign > 0. { b.max[axis] } else { b.min[axis] };
    if axis < 2 && at_wall(toward, b, room) {
        return None;
    }
    let facing = Facing { axis, sign };
    Some(panel.box_face(facing, at, b))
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
    let height = site.levels.arrive - frame.origin.z;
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
    let out = kit.standoff + CLIMBER;
    let exit = kit
        .top_dismounts
        .first()
        .map(|&[f, l, u]| [f, l, u + height]);
    world.nav.ladders.extend(exit.map(|exit| NavLadder {
        foot: frame.point([out, 0., 0.]),
        head: frame.point([out, 0., height + LADDER_TOP]),
        exit: frame.point(exit),
        yaw: frame.yaw + 180.,
    }));
    let half = kit.hatch[0] / 2.;
    let hatch = frame.span([0., -half, 0.], [kit.hatch[1], half, 0.]);
    cutouts.push(Cutout {
        floor: top,
        rect: rect_of(hatch.min.truncate(), hatch.max.truncate()),
    });
    edits + 1
}
