//! Sky an edit opens a view of. A compiled map records where the sky can be seen from, and
//! draws none elsewhere: where taking a brush away shows the sky around the level, as it would
//! had the map been compiled without it, the opened box says so (`World::opened`).

use crate::brush::{Picker, SOLID};
use crate::geometry::Aabb;
use glam::Vec3;
use modkit_core::{OpenedRegion, World};

/// The material of a brush side showing the sky.
const SKY: &str = "tools/toolsskybox";
/// How far to look: across a whole map.
const FAR: f32 = 65536.;

/// What turns the looks around off the map's axes and diagonals.
const SKEW: Vec3 = Vec3::new(0.137, -0.071, 0.093);

pub fn is_sky(material: &str) -> bool {
    let start = material.get(..SKY.len());
    start.is_some_and(|m| m.eq_ignore_ascii_case(SKY))
}

/// Records `region` as opened if a sky brush shows through it. The nothing outside the level is
/// no sky: a compiled map would have leaked there.
pub fn opened(world: &mut World, region: Aabb) {
    if shows(world, region) {
        let anchor = beside(world, region);
        world.opened.push(OpenedRegion {
            min: region.min,
            max: region.max,
            anchor,
        });
    }
}

/// Whether a look around from inside `region` finds the sky.
fn shows(world: &World, region: Aabb) -> bool {
    let picker = Picker::new(world, SOLID);
    let (centre, half) = middle(region);
    let inner = grid().map(|g| centre + g * half * 0.5);
    let from = std::iter::once(centre).chain(inner.step_by(2));
    from.filter(|p| !inside(world, *p)).any(|from| {
        grid().any(|to| {
            // Off the diagonals, which run along the seams between brushes.
            let Some(hit) = picker.hit((from, to + SKEW), FAR) else {
                return false;
            };
            let planes = world.brushes[hit.brush].planes.iter();
            let side = { planes }.position(|p| p.normal.dot(hit.normal) > 0.999);
            let materials = world.brush_side_materials.get(hit.brush);
            let material = side.and_then(|side| materials?.get(side));
            material.is_some_and(|m| is_sky(m))
        })
    })
}

/// A point in the open just outside `region`, else its middle.
fn beside(world: &World, region: Aabb) -> Vec3 {
    let (centre, half) = middle(region);
    let sides = grid().filter(|g| g.abs().element_sum() == 1.);
    let mut points = sides.map(|g| centre + g * (half + 1.));
    points.find(|p| !inside(world, *p)).unwrap_or(centre)
}

fn middle(b: Aabb) -> (Vec3, Vec3) {
    ((b.min + b.max) / 2., (b.max - b.min) / 2.)
}

/// The 26 ways from a cube's middle to its neighbours.
fn grid() -> impl Iterator<Item = Vec3> {
    let third = |i: i32| (i % 3 - 1) as f32;
    let all = (0..27).map(move |i| Vec3::new(third(i), third(i / 3), third(i / 9)));
    all.filter(|g| *g != Vec3::ZERO)
}

fn inside(world: &World, p: Vec3) -> bool {
    let solid = |b: &&modkit_core::Brush| b.contents & SOLID != 0 && !b.planes.is_empty();
    let holds = |b: &modkit_core::Brush| b.planes.iter().all(|s| s.normal.dot(p) < s.distance);
    world.brushes.iter().filter(solid).any(holds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::{self, Sides};
    use crate::edit::{Edit, apply, apply_live};

    /// A closed room with a pillar in it and a wall, and the sky shell behind the wall.
    fn level() -> World {
        let mut world = World::default();
        let mut add = |min: [f32; 3], max: [f32; 3], material: &str| {
            let sides = Sides::all(material, Default::default());
            brush::add(&mut world, Aabb::from_bounds([min, max]), &sides, SOLID);
        };
        add([-100., -100., -10.], [400., 100., 0.], "floor/a");
        add([-100., -100., 100.], [400., 100., 110.], "ceiling/a");
        add([-110., -110., 0.], [-100., 110., 100.], "wall/w");
        add([-100., -110., 0.], [400., -100., 100.], "wall/s");
        add([-100., 100., 0.], [400., 110., 100.], "wall/n");
        add([100., -100., 0.], [110., 100., 100.], "wall/e");
        add([400., -100., 0.], [410., 100., 100.], "TOOLS/TOOLSSKYBOX");
        add([0., 0., 0.], [20., 20., 100.], "pillar/a");
        world
    }

    /// Live and at load, a wall with the sky behind it opens a view of it; a pillar in a closed
    /// room, or the same wall with another behind it, does not.
    #[test]
    fn only_what_shows_the_sky_is_recorded() {
        let wall = [[100., -100., 0.], [110., 100., 100.]];
        let remove = |brush| Edit::Remove { brush };
        let mut world = level();
        let pillar = remove([[0., 0., 0.], [20., 20., 100.]]);
        apply_live(&mut world, &pillar).unwrap().unwrap();
        assert!(world.opened.is_empty());
        let mut loaded = world.clone();
        apply_live(&mut world, &remove(wall)).unwrap().unwrap();
        apply(&mut loaded, &remove(wall)).unwrap();
        assert_eq!(world.opened, loaded.opened);
        let [opened] = world.opened[..] else {
            panic!("{:?}", world.opened)
        };
        assert_eq!([opened.min.to_array(), opened.max.to_array()], wall);
        assert!(!inside(&world, opened.anchor) && !opened.contains(opened.anchor));

        let mut behind = level();
        let b = Aabb::from_bounds([[200., -100., 0.], [210., 100., 100.]]);
        let sides = Sides::all("wall/b", Default::default());
        brush::add(&mut behind, b, &sides, SOLID);
        apply(&mut behind, &remove(wall)).unwrap();
        assert!(behind.opened.is_empty());

        // Out of the level, where there is no sky brush.
        let mut leaked = level();
        let west = remove([[-110., -110., 0.], [-100., 110., 100.]]);
        apply(&mut leaked, &west).unwrap();
        assert!(leaked.opened.is_empty());
    }

    /// A hole cut through the wall and a wall moved off open the view too.
    #[test]
    fn cuts_and_moves_show_the_sky() {
        let brush = [[100., -100., 0.], [110., 100., 100.]];
        let hole = [[99., -20., 20.], [111., 20., 60.]];
        let cut = Edit::Cut {
            brush,
            hole,
            material: "hole/a".into(),
            texture: Default::default(),
        };
        let aside = Edit::Reshape {
            brush,
            min: [100., 0., 0.],
            max: [110., 100., 100.],
            texture: None,
        };
        for edit in [cut, aside] {
            let mut world = level();
            apply(&mut world, &edit).unwrap();
            assert_eq!(world.opened.len(), 1, "{edit:?}");
        }
    }
}
