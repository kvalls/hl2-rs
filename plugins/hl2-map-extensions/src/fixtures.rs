//! Room fixtures: places each storey's fixtures on its surfaces and adds a `light` per lamp (the
//! light baker's source, as a compiled map keeps it) and a `light_dynamic` (which lights models).

use crate::Catalog;
use crate::building::Level;
use crate::format::LampLight;
use crate::geometry::{Aabb, Facing};
use crate::placed::entity;
use crate::plan::RoomFixture;
use glam::Vec3;
use modkit_core::{Entity, World};

/// Places every storey's fixtures; returns how many entities that made.
pub fn furnish(room: &str, levels: &[Level], catalog: &Catalog, world: &mut World) -> usize {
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
            edits += 2;
        }
    }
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
