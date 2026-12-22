use crate::Catalog;
use crate::angled::Pose;
use crate::geometry::Aabb;
use glam::{Vec2, Vec3};
use modkit_core::World;

const SOLID: u32 = 1;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Partition {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub panel: String,
}

impl Partition {
    pub(crate) fn check(&self, size: Vec2, catalog: &Catalog) -> Result<(), String> {
        let within = |p: [f32; 2]| (0. ..=size.x).contains(&p[0]) && (0. ..=size.y).contains(&p[1]);
        for (end, p) in [("from", self.from), ("to", self.to)] {
            if !within(p) {
                return Err(format!(
                    "partition {end} [{}, {}] is outside the room [0..{}, 0..{}]",
                    p[0], p[1], size.x, size.y
                ));
            }
        }
        let delta = Vec2::from(self.to) - Vec2::from(self.from);
        if delta.length() < 1. {
            return Err(format!(
                "partition from [{}, {}] to [{}, {}] is under 1 unit long",
                self.from[0], self.from[1], self.to[0], self.to[1]
            ));
        }
        let Some(panel) = catalog.panel(&self.panel) else {
            return Err(format!("unknown panel {}", self.panel));
        };
        if panel.thickness <= 0. {
            return Err(format!(
                "panel {} thickness {} must be over 0",
                self.panel, panel.thickness
            ));
        }
        Ok(())
    }
}

pub(crate) fn build(
    partitions: &[Partition],
    bounds: Aabb,
    catalog: &Catalog,
    world: &mut World,
) -> usize {
    let mut edits = 0;
    for partition in partitions {
        let Some(panel) = catalog.panel(&partition.panel) else {
            continue;
        };
        let delta = Vec2::from(partition.to) - Vec2::from(partition.from);
        let origin = bounds.min.truncate() + Vec2::from(partition.from);
        let pose = Pose::new([origin.x, origin.y, delta.to_angle().to_degrees()]);
        let half = panel.thickness / 2.;
        let length = delta.length();
        let slab = Aabb {
            min: Vec3::new(0., -half, bounds.min.z),
            max: Vec3::new(length, half, bounds.max.z),
        };
        for facing in hl2_map_edit::brush::SIDES
            .into_iter()
            .filter(|s| s.axis != 2)
        {
            let mut face = panel.box_face(facing, hl2_map_edit::brush::side_at(slab, facing), slab);
            pose.surface(&mut face);
            world.surfaces.push(face);
        }
        let mut brush = slab.brush(SOLID);
        pose.solid(&mut brush);
        world.brush_side_materials.push(vec![
            panel.material.to_ascii_lowercase();
            brush.planes.len()
        ]);
        world.brushes.push(brush);
        edits += 5;
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::{Partition, build};
    use crate::Catalog;
    use crate::geometry::Aabb;
    use glam::{Vec2, Vec3};
    use modkit_core::{Plane, World};

    const PANELS: &[&str] = &[
        r#"{ "id": "p", "kind": "panel", "material": "Plaster/Wall", "thickness": 8, "repeat": 64, "offset": [4, 8] }"#,
        r#"{ "id": "thin", "kind": "panel", "material": "plaster/thin", "thickness": 0, "repeat": 64 }"#,
    ];

    fn catalog() -> Catalog {
        Catalog::parse(PANELS).unwrap()
    }

    fn bounds() -> Aabb {
        Aabb {
            min: Vec3::new(100., 200., 0.),
            max: Vec3::new(400., 500., 128.),
        }
    }

    fn partition(from: [f32; 2], to: [f32; 2]) -> Partition {
        Partition {
            from,
            to,
            panel: "p".into(),
        }
    }

    fn holds(planes: &[Plane], p: Vec3) -> bool {
        planes
            .iter()
            .all(|plane| plane.normal.dot(p) <= plane.distance + 1e-3)
    }

    fn has_normal(normals: &[Vec3], wanted: Vec3) -> bool {
        normals.iter().any(|n| n.dot(wanted) > 0.999)
    }

    #[test]
    fn axial_partition_is_a_solid_wall_from_floor_to_ceiling() {
        let catalog = catalog();
        let bounds = bounds();
        let p = partition([64., 32.], [64., 192.]);
        assert_eq!(
            p.check(bounds.max.truncate() - bounds.min.truncate(), &catalog),
            Ok(())
        );
        let mut world = World::default();
        assert_eq!(build(&[p], bounds, &catalog, &mut world), 5);
        assert_eq!(world.brushes.len(), 1);
        assert_eq!(world.surfaces.len(), 4);
        let brush = &world.brushes[0];
        assert_eq!(brush.contents & 1, 1);
        assert_eq!(brush.planes.len(), 6);
        assert_eq!(
            world.brush_side_materials[0],
            vec!["plaster/wall".to_owned(); 6]
        );
        let planes = &brush.planes;
        for p in [
            Vec3::new(164., 232., 0.),
            Vec3::new(164., 392., 128.),
            Vec3::new(160.1, 232.1, 0.1),
            Vec3::new(167.9, 391.9, 127.9),
        ] {
            assert!(holds(planes, p), "{p:?}");
        }
        for p in [
            Vec3::new(159.9, 300., 64.),
            Vec3::new(168.1, 300., 64.),
            Vec3::new(164., 231.9, 64.),
            Vec3::new(164., 392.1, 64.),
            Vec3::new(164., 300., -0.1),
            Vec3::new(164., 300., 128.1),
        ] {
            assert!(!holds(planes, p), "{p:?}");
        }
        let normals: Vec<Vec3> = world
            .surfaces
            .iter()
            .map(|s| s.vertices[0].normal)
            .collect();
        for wanted in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y] {
            assert!(has_normal(&normals, wanted), "{wanted:?}");
        }
        assert!(normals.iter().all(|n| n.z.abs() < 1e-4));
    }

    #[test]
    fn oblique_partition_has_tight_bevels_and_turned_faces() {
        let catalog = catalog();
        let bounds = bounds();
        let p = partition([40., 30.], [100., 110.]);
        let mut world = World::default();
        assert_eq!(build(&[p], bounds, &catalog, &mut world), 5);
        let origin = Vec3::new(140., 230., 0.);
        let forward = Vec3::new(0.6, 0.8, 0.);
        let left = Vec3::new(-0.8, 0.6, 0.);
        let brush = &world.brushes[0];
        let planes = &brush.planes;
        assert_eq!(planes.len(), 10);
        assert_eq!(
            world.brush_side_materials[0],
            vec!["plaster/wall".to_owned(); 10]
        );
        let boxed = Aabb::enclosing(brush).expect("axial bevels");
        let tight = Aabb {
            min: Vec3::new(136.8, 227.6, 0.),
            max: Vec3::new(203.2, 312.4, 128.),
        };
        assert!((boxed.min - tight.min).abs().max_element() < 1e-3);
        assert!((boxed.max - tight.max).abs().max_element() < 1e-3);
        let mid = origin + forward * 50.;
        for p in [
            mid + Vec3::Z * 64.,
            origin + left * 4. + Vec3::Z * 128.,
            origin + forward * 100. - left * 4.,
            origin + forward * 100. + left * 4. + Vec3::Z * 128.,
        ] {
            assert!(holds(planes, p), "{p:?}");
        }
        for p in [
            mid + Vec3::Z * 64. + left * 4.1,
            mid + Vec3::Z * 64. - left * 4.1,
            origin - forward * 0.1 + Vec3::Z * 64.,
            origin + forward * 100.1 + Vec3::Z * 64.,
            mid - Vec3::Z * 0.1,
            mid + Vec3::Z * 128.1,
        ] {
            assert!(!holds(planes, p), "{p:?}");
        }
        assert_eq!(world.surfaces.len(), 4);
        let normals: Vec<Vec3> = world
            .surfaces
            .iter()
            .map(|s| s.vertices[0].normal)
            .collect();
        for wanted in [forward, -forward, left, -left] {
            assert!(has_normal(&normals, wanted), "{wanted:?}");
        }
        assert!(normals.iter().all(|n| n.z.abs() < 1e-4));
        for face in &world.surfaces {
            for v in &face.vertices {
                assert!(holds(planes, v.position), "{:?}", v.position);
            }
        }
    }

    #[test]
    fn faces_keep_slab_local_uvs() {
        let catalog = catalog();
        let bounds = bounds();
        let panel = catalog.panel("p").unwrap();
        for (from, to, origin, forward, left) in [
            (
                [16., 64.],
                [80., 64.],
                Vec3::new(116., 264., 0.),
                Vec3::X,
                Vec3::Y,
            ),
            (
                [40., 30.],
                [100., 110.],
                Vec3::new(140., 230., 0.),
                Vec3::new(0.6, 0.8, 0.),
                Vec3::new(-0.8, 0.6, 0.),
            ),
        ] {
            let mut world = World::default();
            build(&[partition(from, to)], bounds, &catalog, &mut world);
            for face in &world.surfaces {
                let normal = face.vertices[0].normal;
                let long = normal.dot(left).abs() > 0.5;
                for v in &face.vertices {
                    let rel = v.position - origin;
                    let local = Vec3::new(rel.dot(forward), rel.dot(left), rel.z);
                    let u = if long { local.x } else { local.y };
                    let expected =
                        Vec2::new(u + panel.offset[0], -local.z + panel.offset[1]) / panel.repeat;
                    assert!(
                        (v.uv - expected).length() < 1e-3,
                        "{:?} vs {:?}",
                        v.uv,
                        expected
                    );
                }
            }
        }
    }

    #[test]
    fn check_rejects_unknown_panels_thin_panels_and_bad_coords() {
        let catalog = catalog();
        let size = Vec2::new(300., 300.);
        assert!(
            partition([0., 0.], [300., 300.])
                .check(size, &catalog)
                .is_ok()
        );
        let unknown = Partition {
            panel: "missing".into(),
            ..partition([0., 0.], [10., 0.])
        };
        assert!(
            unknown
                .check(size, &catalog)
                .unwrap_err()
                .contains("unknown panel")
        );
        let thin = Partition {
            panel: "thin".into(),
            ..partition([0., 0.], [10., 0.])
        };
        assert!(
            thin.check(size, &catalog)
                .unwrap_err()
                .contains("thickness")
        );
        for (from, to, why) in [
            ([-0.1, 10.], [10., 10.], "negative from"),
            ([10., 10.], [10.1, 10.], "under 1 long"),
            ([10., 10.], [301., 10.], "past max"),
            ([f32::NAN, 10.], [20., 10.], "nan"),
        ] {
            assert!(partition(from, to).check(size, &catalog).is_err(), "{why}");
        }
        assert!(partition([0., 0.], [1., 0.]).check(size, &catalog).is_ok());
    }
}
