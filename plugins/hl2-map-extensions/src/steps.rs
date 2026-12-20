//! Stairs along the outside of a facade, up to a door in it.

use crate::format::Hand;
use crate::geometry::{Aabb, Facing, Rect};
use crate::layout::{StairStyle, Stairs};
use glam::Vec3;
use hl2_map_edit::brush::{self, SIDES, Sides, Texture};
use modkit_core::World;

const SOLID: u32 = 1;
/// The highest step a player walks up.
const STEP_UP: f32 = 18.;
/// A little more than how far from its place a map decal finds faces (5 units).
const DECAL_REACH: f32 = 5.5;

/// The steps of one door and what their sides show.
pub struct Flight {
    steps: Vec<Aabb>,
    sides: Sides,
    /// The way they stand out from the facade.
    out: Facing,
}

impl Flight {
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
            sides: Sides {
                materials: SIDES
                    .each_ref()
                    .map(|side| shown(side).to_ascii_lowercase()),
                texture: Texture::default(),
            },
        })
    }

    /// Adds the steps to the map; returns how many.
    pub fn build(&self, world: &mut World) -> usize {
        for &step in &self.steps {
            brush::add(world, step, &self.sides, SOLID);
        }
        self.clear_decals(world);
        self.steps.len()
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
    use glam::Vec2;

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
}
