//! Stairs along the outside of a facade, up to a door in it.

use crate::angled::carve::{bounds_of, brush_vertices};
use crate::format::{Hand, Panel};
use crate::geometry::{Aabb, Facing, Rect};
use crate::layout::{StairStyle, Stairs};
use crate::wall::sides::{Hole, Line, Wall, join};
use glam::{Vec2, Vec3};
use hl2_map_edit::brush::{self, SIDES, Sides, Texture, side_at, side_rect};
use hl2_map_edit::polygon;
use modkit_core::{Plane, Surface, World};

const SOLID: u32 = 1;
/// The highest step a player walks up.
const STEP_UP: f32 = 18.;
/// A little more than how far from its place a map decal finds faces (5 units).
const DECAL_REACH: f32 = 5.5;

fn opposite(facing: Facing) -> Facing {
    Facing {
        sign: -facing.sign,
        ..facing
    }
}

/// The steps of one door and what their sides show.
pub struct Flight {
    steps: Vec<Aabb>,
    sides: Sides,
    /// The way they stand out from the facade.
    out: Facing,
    /// The line of its front, where it is not flat, and from where to where along it that goes.
    front: Option<(Line, [f32; 2])>,
}

impl Flight {
    /// The middle of the top of every step.
    pub(crate) fn tops(&self) -> impl Iterator<Item = glam::Vec3> + '_ {
        let top = |step: &Aabb| ((step.min + step.max) / 2.).with_z(step.max.z);
        self.steps.iter().map(top)
    }

    /// The stairs `s` up to the opening at `rect` of a facade that faces `out` on the plane `face`
    /// and stands on `ground`.
    pub fn new(
        s: &Stairs,
        rect: Rect,
        (out, face): (Facing, f32),
        ground: f32,
    ) -> Result<Self, String> {
        if [s.width, s.height, s.depth, s.landing, s.thickness]
            .iter()
            .any(|&size| size <= 0.)
        {
            return Err(
                "stairs: width, height, depth, landing and thickness must be over 0".into(),
            );
        }
        let climb = rect.min.y - ground;
        if climb <= 0. {
            return Err("stairs: it is at the foot of the facade already, give it a y".into());
        }
        let count = s.steps.unwrap_or((climb / s.height).ceil() as u32);
        let rise = climb / count as f32;
        if rise > STEP_UP {
            return Err(format!(
                "stairs: {count} steps up {climb} are {rise} high each, more than the {STEP_UP} a player steps up"
            ));
        }
        // The way they climb: along the wall, to the right as seen from the street or back.
        let along = 1 - out.axis;
        let right = if out.axis == 0 { out.sign } else { -out.sign };
        let sign = match s.from {
            Hand::Left => right,
            Hand::Right => -right,
        };
        let landing = (rect.min.x + rect.max.x) / 2. - sign * s.landing / 2.;
        let steps = (1..=count).map(|n| {
            let start = landing - sign * (count - n) as f32 * s.depth;
            let long = if n == count { s.landing } else { s.depth };
            let top = ground + n as f32 * rise;
            let mut a = Vec3::splat(match s.style {
                StairStyle::Solid => ground,
                StairStyle::Hollow => ground.max(top - s.thickness),
            });
            let mut b = Vec3::splat(top);
            (a[along], b[along]) = (start, start + sign * long);
            (a[out.axis], b[out.axis]) = (face, face + out.sign * s.width);
            Aabb {
                min: a.min(b),
                max: a.max(b),
            }
        });
        let shown = |side: &Facing| match side.axis {
            2 if side.sign > 0. => &s.tread,
            axis if axis == along && side.sign == -sign => &s.riser,
            _ => &s.side,
        };
        Ok(Self {
            steps: steps.collect(),
            out,
            front: None,
            sides: Sides {
                materials: SIDES
                    .each_ref()
                    .map(|side| shown(side).to_ascii_lowercase()),
                texture: Texture::default(),
            },
        })
    }

    /// The same steps, up to the front of a facade that goes from `lo` to `hi` along it.
    pub fn against(mut self, front: &Line, (lo, hi): (f32, f32)) -> Result<Self, String> {
        if front.is_flat() {
            return Ok(self);
        }
        self.front = Some((front.clone(), [lo, hi]));
        let along = 1 - self.out.axis;
        for step in &self.steps {
            let (from, to) = (step.min[along].max(lo), step.max[along].min(hi));
            let (wall, side) = (self.wall(*step, front.clone()), side_rect(*step, self.out));
            let part = Rect {
                min: Vec2::new(from, side.min.y),
                max: Vec2::new(to, side.max.y),
            };
            if from < to && wall.thinnest(part) <= 0. {
                return Err("stairs: the wall comes out past their width".into());
            }
        }
        Ok(self)
    }

    /// What a step fills: from its outer side back to `back`.
    fn wall(&self, step: Aabb, back: Line) -> Wall {
        Wall {
            facing: self.out,
            front: Line::flat(side_at(step, self.out)),
            back,
        }
    }

    /// Adds the steps to the map; returns how many.
    pub fn build(&self, world: &mut World) -> usize {
        for &step in &self.steps {
            match &self.front {
                Some((front, ends)) => self.fitted(world, step, front, *ends),
                None => {
                    brush::add(world, step, &self.sides, SOLID);
                }
            }
        }
        self.clear_decals(world);
        self.steps.len()
    }

    /// Adds a step that ends on the front: a solid for each straight piece of that, and one face
    /// for each side of them all, to be lit as one. Past the facade's ends it keeps its box.
    fn fitted(&self, world: &mut World, step: Aabb, front: &Line, [lo, hi]: [f32; 2]) {
        let along = 1 - self.out.axis;
        let side = side_rect(step, self.out);
        let mut ends = vec![side.min.x, side.max.x];
        ends.extend(
            [lo, hi]
                .iter()
                .filter(|x| side.min.x < **x && **x < side.max.x),
        );
        ends.sort_by(f32::total_cmp);
        let straight = side_at(step, opposite(self.out));
        let mut solids = Vec::new();
        for part in ends.windows(2) {
            let middle = (part[0] + part[1]) / 2.;
            let back = match (lo..=hi).contains(&middle) {
                true => front.clone(),
                false => Line::flat(straight),
            };
            let (min, max) = (side.min.with_x(part[0]), side.max.with_x(part[1]));
            let outline = Hole::plain(min, max).outline();
            solids.extend(self.wall(step, back).solids(&outline));
        }
        // Where two of them meet nothing shows, but for the end of a front that lies further
        // back than the straight side beside it.
        let seam = |p: &Plane| {
            let at = p.distance * p.normal[along];
            let inside = side.min.x + 0.01 < at && at < side.max.x - 0.01;
            let end = if p.normal[along] < 0. { lo } else { hi };
            let deeper = (straight - front.at(Vec2::splat(end))) * self.out.sign > 0.01;
            let shows = (at - end).abs() < 0.01 && deeper;
            p.normal[along].abs() > 0.999 && inside && !shows
        };
        for (facing, material) in SIDES.iter().zip(&self.sides.materials) {
            let panel = Panel {
                id: String::new(),
                material: material.clone(),
                thickness: 0.,
                repeat: self.sides.texture.repeat,
                offset: self.sides.texture.offset.into(),
            };
            let mut whole: Option<Surface> = None;
            for solid in &solids {
                for (n, p) in solid.planes.iter().enumerate() {
                    let nearest = p.normal.abs().max_position() == facing.axis;
                    if !nearest || p.normal[facing.axis] * facing.sign <= 0. || seam(p) {
                        continue;
                    }
                    let corners = polygon::side(solid, n);
                    let Some(face) = panel.face(&corners, p.normal, Vec3::AXES[along]) else {
                        continue;
                    };
                    match &mut whole {
                        Some(whole) => join(whole, face),
                        None => whole = Some(face),
                    }
                }
            }
            world.surfaces.extend(whole);
        }
        let corners: Vec<Vec3> = solids.iter().flat_map(brush_vertices).collect();
        let bounds = match corners.is_empty() {
            true => step,
            false => bounds_of(&corners),
        };
        let bounds = bounds.expanded(1.);
        world.bare.push([bounds.min, bounds.max]);
        world
            .brush_side_materials
            .resize(world.brushes.len(), Vec::new());
        for solid in solids {
            let shown = solid.planes.iter().map(|p| {
                let looks = |f: &Facing| p.normal[f.axis] * f.sign;
                let best =
                    (0..SIDES.len()).max_by(|&a, &b| looks(&SIDES[a]).total_cmp(&looks(&SIDES[b])));
                self.sides.materials[best.expect("six sides")].clone()
            });
            world.brush_side_materials.push(shown.collect());
            world.brushes.push(solid);
        }
    }

    /// A map decal sticks to every face within reach of its place: one on the ground under the
    /// steps, or right beside them, would stand up their sides. It moves out past them.
    fn clear_decals(&self, world: &mut World) {
        let all = self.steps.iter().copied();
        let Some(all) = all.reduce(|a, b| Aabb {
            min: a.min.min(b.min),
            max: a.max.max(b.max),
        }) else {
            return;
        };
        let (reach, axis) = (all.expanded(DECAL_REACH), self.out.axis);
        for entity in &mut world.entities {
            let mut at = entity.origin();
            let ground = (at.z - all.min.z).abs() <= DECAL_REACH;
            if entity.class() != "infodecal" || !ground || !reach.contains(at) {
                continue;
            }
            at[axis] = match self.out.sign > 0. {
                true => reach.max[axis],
                false => reach.min[axis],
            };
            let origin = entity
                .properties
                .iter_mut()
                .find(|(k, _)| k.eq_ignore_ascii_case("origin"));
            if let Some((_, origin)) = origin {
                *origin = format!("{} {} {}", at.x, at.y, at.z);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A door 40 wide in a facade on x or y 100, its sill 64 up from a ground at 8.
    fn flight(keys: &str, out: Facing) -> Result<Flight, String> {
        let text =
            format!(r#"{{ "side": "a/side", "riser": "a/riser", "tread": "a/tread"{keys} }}"#);
        let stairs: Stairs = serde_json::from_str(&text).unwrap();
        let rect = Rect {
            min: Vec2::new(200., 72.),
            max: Vec2::new(240., 180.),
        };
        Flight::new(&stairs, rect, (out, 100.), 8.)
    }
    const EAST: Facing = Facing { axis: 0, sign: 1. };

    #[test]
    fn steps_climb_to_a_landing_centred_on_the_door() {
        let f = flight(r#", "height": 16, "depth": 18"#, EAST).unwrap();
        let [first, .., last] = &f.steps[..] else {
            panic!("no steps");
        };
        assert_eq!(f.steps.len(), 4);
        assert_eq!(first.min, Vec3::new(100., 134., 8.));
        assert_eq!(first.max, Vec3::new(148., 152., 24.));
        assert_eq!(last.min, Vec3::new(100., 188., 8.));
        assert_eq!(last.max, Vec3::new(148., 252., 72.));
        let mut world = World::default();
        assert_eq!(f.build(&mut world), 4);
        let seen = |side: Facing| {
            let sides = brush::sides(&world, 0).unwrap();
            sides
                .into_iter()
                .find(|s| s.facing == side)
                .unwrap()
                .material
        };
        assert_eq!(seen(Facing { axis: 2, sign: 1. }), "a/tread");
        assert_eq!(seen(Facing { axis: 1, sign: -1. }), "a/riser");
        assert_eq!(seen(EAST), "a/side");
        assert_eq!(world.bare.len(), 4, "no grass through them");
    }

    #[test]
    fn decals_on_the_ground_by_the_steps_move_out_past_them() {
        let f = flight("", EAST).unwrap();
        let decal = |class: &str, at: &str| modkit_core::Entity {
            properties: [("classname", class), ("origin", at)]
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .into(),
        };
        let mut world = World {
            entities: vec![
                decal("infodecal", "147 200 8"),
                decal("infodecal", "120 200 8"),
                decal("infodecal", "160 200 8"),
                decal("infodecal", "100 200 60"),
                decal("info_target", "120 200 8"),
            ],
            ..World::default()
        };
        f.build(&mut world);
        let x: Vec<f32> = world.entities.iter().map(|e| e.origin().x).collect();
        assert_eq!(x, [153.5, 153.5, 160., 100., 120.]);
    }

    #[test]
    fn they_start_at_the_hand_asked_for_on_every_wall() {
        // On each wall, whether the left as seen from the street is the low end.
        for (axis, sign, low) in [
            (0, 1., true),
            (0, -1., false),
            (1, 1., false),
            (1, -1., true),
        ] {
            for (from, low) in [("left", low), ("right", !low)] {
                let keys = format!(r#", "from": "{from}", "steps": 4"#);
                let f = flight(&keys, Facing { axis, sign }).unwrap();
                let (first, last) = (f.steps[0], f.steps[3]);
                let along = 1 - axis;
                assert_eq!(
                    first.min[along] < last.min[along],
                    low,
                    "{axis} {sign} {from}"
                );
                let wall = if sign > 0. { first.min } else { first.max };
                assert_eq!(wall[axis], 100.);
            }
        }
    }

    #[test]
    fn hollow_steps_are_slabs_at_the_same_heights() {
        let solid = flight("", EAST).unwrap().steps;
        let hollow = flight(r#", "style": "hollow", "thickness": 3"#, EAST).unwrap();
        assert_eq!(hollow.steps.len(), 8);
        for (slab, step) in hollow.steps.iter().zip(&solid) {
            assert_eq!(slab.max, step.max);
            assert_eq!(slab.min, step.min.with_z(step.max.z - 3.));
        }
    }

    #[test]
    fn their_number_comes_before_their_height() {
        let f = flight(
            r#", "steps": 8, "height": 16, "depth": 10, "landing": 100"#,
            EAST,
        )
        .unwrap();
        assert_eq!((f.steps.len(), f.steps[0].max.z), (8, 16.));
        assert_eq!(f.steps[7].max.y - f.steps[7].min.y, 100.);
        let f = flight(r#", "height": 10"#, EAST).unwrap();
        assert_eq!(f.steps.len(), 7);
        for (keys, why) in [
            (r#", "steps": 3"#, "3 steps up 64"),
            (r#", "steps": 0"#, "0 steps up 64"),
            (r#", "width": 0"#, "over 0"),
        ] {
            let error = flight(keys, EAST).err().unwrap();
            assert!(error.contains(why), "{error}");
        }
    }

    /// Steps along a front that bends go up to it with no gap and not into it, each side of a
    /// step is one face, and past the ends of the facade they keep their straight side.
    #[test]
    fn they_meet_a_front_that_bends() {
        // From y 150 to 260 it is a bay: 100 at the middle, 20 less at its ends.
        let points = [[150., 80.], [180., 97.], [225., 100.], [260., 80.]];
        let front = Line::through(0, points.map(Vec2::from).into()).unwrap();
        let ends = (150., 260.);
        for keys in ["", r#", "style": "hollow", "thickness": 3"#] {
            let f = flight(keys, EAST).unwrap();
            let boxes = f.steps.clone();
            let f = f.against(&front, ends).unwrap();
            let mut world = World::default();
            f.build(&mut world);
            assert_eq!(world.brushes.len(), world.brush_side_materials.len());
            let solid = |p: Vec3| {
                let inside = |b: &modkit_core::Brush| {
                    let mut planes = b.planes.iter();
                    planes.all(|q| q.normal.dot(p) < q.distance)
                };
                world.brushes.iter().any(inside)
            };
            let mut seen = [0; 2];
            for step in &boxes {
                let z = (step.min.z + step.max.z) / 2.;
                let long = step.max.y - step.min.y;
                for part in [0.13f32, 0.37, 0.61, 0.89] {
                    let y = step.min.y + long * part;
                    let on = ends.0 < y && y < ends.1;
                    let wall = if on { front.at(Vec2::splat(y)) } else { 100. };
                    seen[usize::from(on)] += 1;
                    for (x, expected) in [(-0.1, false), (0.1, true), (10., true)] {
                        let p = Vec3::new(wall + x, y, z);
                        assert_eq!(solid(p), expected, "{keys} {p}");
                    }
                    assert!(solid(Vec3::new(147.9, y, z)) && !solid(Vec3::new(148.1, y, z)));
                }
            }
            assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}");
            // The front starts 20 further back than the straight side beside it: that end shows.
            let ends_seen = world.surfaces.iter().filter(|s| {
                let mut all = s.indices.as_chunks::<3>().0.iter();
                all.any(|t| {
                    t.iter()
                        .all(|&i| s.vertices[i as usize].position.y == ends.0)
                })
            });
            assert_eq!(ends_seen.count(), 1, "{keys}");
            for v in world.brushes.iter().flat_map(brush_vertices) {
                let mut bare = world.bare.iter();
                assert!(bare.any(|[min, max]| min.cmple(v).all() && v.cmple(*max).all()));
            }
            let treads = world.surfaces.iter().filter(|s| s.material == "a/tread");
            let treads: Vec<_> = treads.collect();
            assert_eq!(treads.len(), boxes.len());
            for (tread, step) in treads.iter().zip(&boxes) {
                let all = tread.indices.as_chunks::<3>().0.iter();
                let all = all.map(|t| t.map(|i| tread.vertices[i as usize].position));
                let area: f32 = all.map(polygon::area).sum();
                let steps = 4000u16;
                let long = step.max.y - step.min.y;
                let deep = (0..steps).map(|i| {
                    let y = step.min.y + long * (f32::from(i) + 0.5) / f32::from(steps);
                    let on = ends.0 < y && y < ends.1;
                    148. - if on { front.at(Vec2::splat(y)) } else { 100. }
                });
                let whole = deep.sum::<f32>() / f32::from(steps) * long;
                assert!((area - whole).abs() < 0.5, "{area} {whole}");
            }
        }
        let far = front.moved(60.);
        let e = flight("", EAST).unwrap().against(&far, ends).err().unwrap();
        assert!(e.contains("comes out past their width"), "{e}");
    }
}
