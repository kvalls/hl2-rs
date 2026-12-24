//! Room fixtures: places each storey's fixtures on its surfaces, adds their brush parts, and a
//! `light` per lamp (the light baker's source, as a compiled map keeps it) and a
//! `light_dynamic` (which lights models).

use crate::Catalog;
use crate::breaks;
use crate::building::Level;
use crate::circuits::{self, Part};
use crate::format::{FixturePart, LampLight};
use crate::geometry::{Aabb, Facing};
use crate::placed::{entity, span, spawn_model};
use crate::plan::RoomFixture;
use glam::Vec3;
use hl2_map_edit::brush::{self, Sides};
use modkit_core::world_extension::AmbientVolume;
use modkit_core::{Entity, World};

/// How far past a room's walls its light samples hold.
const DOORWAY: f32 = 16.;

/// Places every storey's fixtures; returns how many entities and brushes that made.
pub fn furnish(room: &str, levels: &[Level], catalog: &Catalog, world: &mut World) -> usize {
    let mut edits = 0;
    for level in levels {
        // With the doorways, whose middle is in the wall.
        world.ambient_volumes.push(AmbientVolume {
            min: level.inner.min - DOORWAY,
            max: level.inner.max + DOORWAY,
            samples: Vec::new(),
        });
    }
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
        // Only the model of a lamp that goes out has another to change with.
        let goes_out = placed.circuit.is_some() || placed.health.is_some();
        let lamp = fixture.lamp(catalog).filter(|_| goes_out);
        let first = world.entities.len();
        for (i, kit) in fixture.entities.iter().enumerate() {
            let Some(kit) = catalog.entity(kit) else {
                continue;
            };
            let origin = frame.point(kit.offset);
            let mut own = entity(kit, &name, origin, frame.yaw + kit.yaw);
            crate::looks::give(&mut own, placed.look);
            match lamp == Some(i) {
                true => world.entities.extend(models(&own, placed, &name)),
                false => world.entities.push(own),
            }
        }
        let mut boxes = None;
        for part in &fixture.parts {
            let own = bounds_of(part, &frame);
            // What glows goes dark with its circuit or lamp: off, it is not shown.
            edits += match goes_out && part.glows() {
                true => lit_box_of(part, (&frame, own), (&name, world)),
                false => box_of(part, (&frame, own), world),
            };
            boxes = Some(boxes.map_or(own, |all: Aabb| all.union(own)));
        }
        if let Some(light) = &fixture.light {
            let origin = frame.point(light.offset);
            let mut lights = light_entities(light, &name, origin);
            let normal = frame.side.normal();
            placed.effects.shape(&mut lights, normal);
            world.entities.extend(lights);
            let (name, color) = (name.as_str(), light.color);
            let lamp = crate::effects::Lamp {
                name,
                origin,
                color,
                normal,
            };
            world.entities.extend(placed.effects.entities(&lamp));
        }
        if goes_out {
            join(&mut world.entities[first..], placed, &name);
        }
        let spot = |offset| frame.point(offset);
        let group = format!("{room}_seats");
        let own = (name.as_str(), group.as_str());
        crate::seats::add(world, &fixture.seats, &placed.seats, own, (spot, frame.yaw));
        if let Some(switch) = &placed.switch {
            let entities = world.entities.len() - first;
            let point = Aabb {
                min: frame.origin,
                max: frame.origin,
            };
            switch.add(world, &name, entities, boxes.unwrap_or(point));
        }
        edits += world.entities.len() - first;
    }
    edits
}

fn bounds_of(part: &FixturePart, frame: &SurfaceFrame) -> Aabb {
    let (a, b) = (frame.point(part.min), frame.point(part.max));
    Aabb {
        min: a.min(b),
        max: a.max(b),
    }
}

/// One box of a fixture as a brush, its sides' materials set.
fn box_of(part: &FixturePart, (frame, bounds): (&SurfaceFrame, Aabb), world: &mut World) -> usize {
    if bounds.is_empty() {
        return 0;
    }
    let mut sides = Sides::all(&part.material, part.texture.into());
    let front = side_index(frame.side).zip(part.picture.as_ref());
    for (side, material) in &part.sides {
        let Some(i) = world_facing(side, frame).and_then(side_index) else {
            continue;
        };
        sides.materials[i] = material.to_ascii_lowercase();
    }
    if let Some((i, picture)) = front {
        sides.materials[i] = picture.material.to_ascii_lowercase();
    }
    brush::add(world, bounds, &sides, brush::SOLID);
    // Its six faces come last, in the order of the sides.
    let faces = world.surfaces.len() - brush::SIDES.len();
    if let Some((i, picture)) = front {
        let face = &mut world.surfaces[faces + i];
        let rect = brush::side_rect(bounds, frame.side);
        span(face, frame.side, rect, picture.shown());
    }
    1
}

/// `box_of` as a `func_brush` of its own, never solid, that its circuit shows while lit.
fn lit_box_of(
    part: &FixturePart,
    (frame, bounds): (&SurfaceFrame, Aabb),
    (name, world): (&str, &mut World),
) -> usize {
    let mut own = World::default();
    if box_of(part, (frame, bounds), &mut own) == 0 {
        return 0;
    }
    spawn_model(
        world,
        ("func_brush", &circuits::LIT.name(name), Vec3::ZERO),
        (own.surfaces, own.brushes, bounds),
        &[("Solidity".to_owned(), "1".to_owned())].into(),
    );
    1
}

fn side_index(facing: Facing) -> Option<usize> {
    brush::SIDES.iter().position(|f| *f == facing)
}

/// A box side's name in the fixture's axes, `-x` to `+z`, in the room's.
fn world_facing(side: &str, frame: &SurfaceFrame) -> Option<Facing> {
    let local = Facing::parse(side)?;
    let (a, b) = frame.side.tangents();
    let (axis, sign) = match local.axis {
        0 => (a, frame.side.right()),
        1 => (b, 1.),
        _ => (frame.side.axis, frame.side.sign),
    };
    Some(Facing {
        axis,
        sign: sign * local.sign,
    })
}

/// Where a fixture sits: a point on a room surface, which way that faces into the room, and the
/// yaw that turns local +x along its normal. A fixture's x, y and z go right, up and out of the
/// surface as seen from in front of it, so it looks the same on every wall.
struct SurfaceFrame {
    origin: Vec3,
    side: Facing,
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
        let side = Facing {
            axis,
            sign: if at_min { 1. } else { -1. },
        };
        let (a, b) = side.tangents();
        let size = max - min;
        let at = placed.at.unwrap_or([size[a] / 2., size[b] / 2.]);
        let mut origin = min;
        origin[a] += at[0];
        origin[b] += at[1];
        origin[axis] = if at_min { min[axis] } else { max[axis] };
        origin[axis] += side.sign * placed.inset;
        let inward = side.normal();
        Some(Self {
            origin,
            side,
            yaw: inward.y.atan2(inward.x).to_degrees(),
        })
    }
    fn point(&self, [right, up, out]: [f32; 3]) -> Vec3 {
        let (a, b) = self.side.tangents();
        let mut p = self.origin + self.side.normal() * out;
        p[a] += right * self.side.right();
        p[b] += up;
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
            ("targetname", circuits::LIGHT.name(name)),
            ("origin", at.clone()),
            ("_light", format!("{r} {g} {b} {}", light.brightness)),
            ("_fifty_percent_distance", light.fifty_percent.to_string()),
            ("_zero_percent_distance", light.zero_percent.to_string()),
        ]),
        entity(&[
            ("classname", "light_dynamic".to_owned()),
            ("_baked", "1".to_owned()),
            ("targetname", circuits::DYNAMIC.name(name)),
            ("origin", at),
            ("_light", format!("{r} {g} {b} 255")),
            ("brightness", "1".to_owned()),
            ("distance", light.zero_percent.to_string()),
            ("spawnflags", "0".to_owned()),
        ]),
    ]
}

/// The models of a lamp that goes out: the one it shows while lit, or always if it has no other,
/// the one for while it is off, and the one for when it is broken.
fn models(own: &Entity, placed: &RoomFixture, name: &str) -> Vec<Entity> {
    let shown = |part: Option<Part>, dark: bool| {
        let mut entity = own.clone();
        if let Some(part) = part {
            set(&mut entity, "targetname", &part.name(name));
        }
        if dark {
            if let Some(model) = &placed.off {
                set(&mut entity, "model", model);
            }
            crate::looks::put_out(&mut entity);
            crate::looks::give(&mut entity, placed.off_look);
        }
        entity
    };
    let (switched, breaks) = (placed.circuit.is_some(), placed.health.is_some());
    if placed.off.is_none() && placed.off_look.is_none() {
        return vec![shown(breaks.then_some(circuits::MODEL), false)];
    }
    let mut models = vec![shown(Some(circuits::LIT), false)];
    models.extend(switched.then(|| shown(Some(circuits::UNLIT), true)));
    if breaks {
        let mut broken = shown(Some(circuits::BROKEN), true);
        set(&mut broken, "StartDisabled", "1");
        models.push(broken);
    }
    models
}

pub(crate) fn set(entity: &mut Entity, key: &str, value: &str) {
    let own = &mut entity.properties;
    own.retain(|(k, _)| !k.eq_ignore_ascii_case(key));
    own.push((key.to_owned(), value.to_owned()));
}

/// Marks the entities of a lamp that goes out by its circuit and, if it breaks, by the lamp. Its
/// `light_dynamic` lights no walls, which have its light in layers, as baked models do: it is for
/// the models without baked light. What is switched has the circuit's name before its own: a building of another file may
/// have the same id.
fn join(entities: &mut [Entity], placed: &RoomFixture, name: &str) {
    let circuit = placed.circuit.as_ref();
    let full = |name: &str| circuit.map_or(name.to_owned(), |circuit| format!("{circuit}.{name}"));
    for entity in entities {
        if entity.class() == "light_dynamic" {
            set(entity, "spawnflags", "1");
        }
        if let Some(own) = entity
            .get("targetname")
            .filter(|_| Part::of(entity).is_some())
        {
            let own = full(own);
            set(entity, "targetname", &own);
        }
        if let Some(circuit) = circuit {
            set(entity, circuits::KEY, circuit);
        }
        if let Some(health) = placed.health {
            set(entity, circuits::LAMP, &full(name));
            set(entity, breaks::HEALTH, &health.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::furnish;
    use crate::Catalog;
    use crate::building::Level;
    use crate::geometry::Aabb;
    use crate::plan::RoomFixture;
    use glam::Vec3;
    use modkit_core::World;

    const FIXTURES: &[&str] = &[r#"{ "id": "gauge", "kind": "fixture", "parts": [
        { "min": [0, 0, 0], "max": [4, 8, 1], "material": "wood/a",
          "sides": { "+z": { "base": "screen/b", "glow": 0.5 } }, "texture": { "repeat": 32 } } ] }"#];

    #[test]
    fn a_glowing_box_of_a_circuit_is_a_brush_of_its_own_that_goes_dark() {
        let catalog = Catalog::parse(FIXTURES).unwrap();
        let inner = Aabb {
            min: Vec3::ZERO,
            max: Vec3::splat(256.),
        };
        let placed = RoomFixture {
            fixture: "gauge".into(),
            surface: "-x".into(),
            at: Some([10., 20.]),
            inset: 0.,
            circuit: Some("tv".into()),
            off: None,
            off_look: Default::default(),
            health: None,
            effects: Default::default(),
            switch: None,
            seats: Default::default(),
            path: String::new(),
            look: Default::default(),
        };
        let levels = [Level {
            inner,
            fixtures: &[placed],
        }];
        let mut world = World::default();
        furnish("b", &levels, &catalog, &mut world);
        assert!(world.brushes.is_empty() && world.brush_models.len() == 1);
        let screen = &world.entities[0];
        assert_eq!(screen.class(), "func_brush");
        assert_eq!(screen.get("targetname"), Some("tv.b_gauge_0_lit"));
    }

    #[test]
    fn a_fixtures_boxes_are_brushes_in_its_frame_with_their_sides() {
        let catalog = Catalog::parse(FIXTURES).unwrap();
        let inner = Aabb {
            min: Vec3::new(0., 0., 0.),
            max: Vec3::new(256., 256., 128.),
        };
        let placed = RoomFixture {
            fixture: "gauge".into(),
            surface: "-x".into(),
            at: Some([10., 20.]),
            inset: 0.,
            circuit: None,
            off: None,
            off_look: Default::default(),
            health: None,
            effects: Default::default(),
            switch: None,
            seats: Default::default(),
            path: String::new(),
            look: Default::default(),
        };
        let levels = [Level {
            inner,
            fixtures: &[placed],
        }];
        let mut world = World::default();
        assert_eq!(furnish("b", &levels, &catalog, &mut world), 1);
        // The -x wall is at x 0, and the box reaches 1 out of it.
        let brush = &world.brushes[0];
        let boxed = Aabb::of_brush(brush).unwrap();
        assert!(
            (boxed.min - Vec3::new(0., 10., 20.)).length() < 1e-4,
            "{boxed:?}"
        );
        assert!(
            (boxed.max - Vec3::new(1., 14., 28.)).length() < 1e-4,
            "{boxed:?}"
        );
        let sides = &world.brush_side_materials[0];
        assert_eq!(sides.len(), 6);
        let front = sides
            .iter()
            .zip(hl2_map_edit::brush::SIDES)
            .filter(|(m, _)| m.as_str() == "screen/b?glow=0.5")
            .map(|(_, side)| side)
            .collect::<Vec<_>>();
        assert_eq!(
            front,
            vec![hl2_map_edit::geometry::Facing { axis: 0, sign: 1. }]
        );
        assert!(sides.iter().filter(|m| m.as_str() == "wood/a").count() == 5);
        assert_eq!(world.surfaces.len(), 6);
        for surface in &world.surfaces {
            assert!(surface.vertices.iter().all(|v| v.uv.is_finite()));
        }
    }
}
