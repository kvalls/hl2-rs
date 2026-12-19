//! Brush entities: a box built like a world brush (`brush::add`: the same faces and
//! texture mapping) but local to its own origin, its centre, so it can be placed, moved and
//! rotated as an entity, with no map reload.

use crate::brush::{self, Sides, Texture};
use crate::edit::TextureSpec;
use crate::geometry::Aabb;
use glam::{Vec2, Vec3};
use modkit_core::{BrushModel, Entity, World};

/// A box brush entity to spawn: world bounds, material and texture mapping.
#[derive(Clone, Debug, PartialEq)]
pub struct BrushEntity {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub material: String,
    pub texture: TextureSpec,
}

/// A new pose for a brush entity; a part left out stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub entity: usize,
    pub origin: Option<[f32; 3]>,
    /// Source angles in degrees: pitch, yaw, roll.
    pub angles: Option<[f32; 3]>,
}

/// The class spawned brushes take: solid and drawn, with no behaviour of its own.
pub const CLASS: &str = "func_brush";

impl BrushEntity {
    /// Its brush model (local to the box centre; the host gives it an id) and its entity,
    /// at the centre.
    pub fn build(&self) -> (BrushModel, Entity) {
        let (min, max) = (Vec3::from(self.min), Vec3::from(self.max));
        let centre = (min + max) / 2.;
        let half = (max - min) / 2.;
        let local = Aabb {
            min: -half,
            max: half,
        };
        // World-planar texture mapping stays where it was: the faces are built at the world
        // position, then moved to the local frame.
        let mut scratch = World::default();
        let texture = Texture {
            repeat: self.texture.repeat,
            offset: self.texture.offset.into(),
        };
        let placed = Aabb { min, max };
        brush::add(
            &mut scratch,
            placed,
            &Sides::all(&self.material, texture),
            brush::SOLID,
        );
        for v in scratch.surfaces.iter_mut().flat_map(|s| &mut s.vertices) {
            v.position -= centre;
        }
        let model = BrushModel {
            id: 0,
            surfaces: scratch.surfaces,
            brushes: vec![local.brush(brush::SOLID)],
            mins: local.min,
            maxs: local.max,
        };
        let [x, y, z] = centre.to_array();
        let entity = Entity {
            properties: vec![
                ("classname".into(), CLASS.into()),
                ("origin".into(), format!("{x} {y} {z}")),
                ("angles".into(), "0 0 0".into()),
            ],
        };
        (model, entity)
    }
}

/// The box brush model `model` with new local bounds: each side keeps its material and its
/// texture where it lay (the same repeat and offset), so a side that does not move shows
/// more or less of the same picture.
pub fn resized(model: &BrushModel, min: [f32; 3], max: [f32; 3]) -> Result<BrushModel, String> {
    let b = Aabb::from_bounds([min, max]);
    if b.is_empty() {
        return Err("an empty box: min must be below max on every axis".into());
    }
    let old = match &model.brushes[..] {
        [brush] => Aabb::of_brush(brush).map(|old| (old, brush)),
        _ => None,
    };
    let (old, brush) = old.ok_or("not a single box")?;
    let world = World {
        brushes: vec![brush.clone()],
        surfaces: model.surfaces.clone(),
        ..Default::default()
    };
    let mut surfaces = Vec::new();
    for side in brush::sides(&world, 0).into_iter().flatten() {
        let Some((material, repeat)) = side.face else {
            continue;
        };
        let was = brush::side_at(old, side.facing);
        let (a, c) = side.facing.tangents();
        // `Texture::uv` solved for the offset at one corner.
        let corner = model.surfaces.iter().flat_map(|s| &s.vertices).find(|v| {
            v.normal.dot(side.facing.normal()) > 0.5
                && (v.position[side.facing.axis] - was).abs() < 0.5
        });
        let offset = corner.map_or(Vec2::ZERO, |v| {
            v.uv * repeat - Vec2::new(v.position[a], -v.position[c])
        });
        let at = brush::side_at(b, side.facing);
        let texture = Texture { repeat, offset };
        surfaces.push(brush::face(&material, (side.facing, at), b, texture));
    }
    Ok(BrushModel {
        id: model.id,
        surfaces,
        brushes: vec![b.brush(brush.contents)],
        mins: b.min,
        maxs: b.max,
    })
}

/// New local bounds for a placed brush entity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub entity: usize,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spawned_box_is_local_to_its_centre_with_six_faces() {
        let spec = BrushEntity {
            min: [0., 0., 0.],
            max: [64., 32., 16.],
            material: "dev/dev_measuregeneric01".into(),
            texture: TextureSpec {
                repeat: 64.,
                offset: [0.; 2],
            },
        };
        let (model, entity) = spec.build();
        assert_eq!(entity.get("origin"), Some("32 16 8"));
        assert_eq!(entity.get("classname"), Some(CLASS));
        assert_eq!(
            (model.mins, model.maxs),
            (Vec3::new(-32., -16., -8.), Vec3::new(32., 16., 8.))
        );
        assert_eq!(model.surfaces.len(), 6);
        let corner = model
            .surfaces
            .iter()
            .flat_map(|s| &s.vertices)
            .map(|v| v.position);
        assert!(
            corner
                .clone()
                .all(|p| p.abs().cmple(Vec3::new(32., 16., 8.)).all())
        );
        assert_eq!(model.brushes.len(), 1);
        assert_eq!(model.surfaces[0].material, "dev/dev_measuregeneric01");
    }

    /// A resized box has its new faces, planes and bounds; every side keeps its material, and
    /// its texture stays put: a point both boxes' sides hold has the same coordinates.
    #[test]
    fn a_resized_box_keeps_each_sides_material_and_texture_in_place() {
        let spec = BrushEntity {
            min: [100., 0., 0.],
            max: [164., 32., 16.],
            material: "dev/wall".into(),
            texture: TextureSpec {
                repeat: 64.,
                offset: [5., 9.],
            },
        };
        let (mut model, _) = spec.build();
        let top = |m: &BrushModel| {
            let top = |s: &&modkit_core::Surface| s.vertices[0].normal.z > 0.5;
            m.surfaces.iter().find(top).unwrap().clone()
        };
        let z = model
            .surfaces
            .iter()
            .position(|s| s.vertices[0].normal.z > 0.5);
        model.surfaces[z.unwrap()].material = "dev/top".into();
        let grown = resized(&model, [-32., -16., -8.], [96., 16., 40.]).unwrap();
        assert_eq!(grown.surfaces.len(), 6);
        assert_eq!(Aabb::of_brush(&grown.brushes[0]).unwrap().max, grown.maxs);
        assert_eq!(grown.maxs, Vec3::new(96., 16., 40.));
        assert_eq!(top(&grown).material, "dev/top");
        assert!(top(&grown).vertices.iter().all(|v| v.position.z == 40.));
        // The corner the top kept (in x and y), and the texture's scale along x.
        let uv = |m: &BrushModel, x: f32| {
            let top = top(m);
            let at = |v: &&modkit_core::Vertex| v.position.x == x && v.position.y == -16.;
            top.vertices.iter().find(at).unwrap().uv
        };
        assert!((uv(&grown, -32.) - uv(&model, -32.)).length() < 1e-4);
        assert!((uv(&grown, 96.) - uv(&model, -32.) - Vec2::X * 2.).length() < 1e-4);
        assert!(resized(&model, [0.; 3], [8., 0., 8.]).is_err(), "empty");
        model.brushes.push(model.brushes[0].clone());
        assert!(resized(&model, [0.; 3], [8.; 3]).is_err(), "two brushes");
    }
}
