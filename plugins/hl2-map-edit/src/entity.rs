//! Brush entities: a box built like a world brush (`brush::add`: the same faces and
//! texture mapping) but local to its own origin, its centre, so it can be placed, moved and
//! rotated as an entity, with no map reload.

use crate::brush::{self, Sides, Texture};
use crate::edit::TextureSpec;
use crate::geometry::Aabb;
use glam::Vec3;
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
}
