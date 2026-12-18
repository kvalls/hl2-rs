//! Map extensions: contributors that edit a freshly decoded world before gameplay, physics and
//! drawing are derived from it (added rooms, cut openings, replaced brushes).

use crate::World;

/// Edits one decoded map. Called on the loading worker once per load, in selection order; a
/// contributor with nothing for `(game, map)` returns without touching the world.
///
/// New surfaces follow the decoded world's conventions (BSP winding, Source units, Z up).
///
/// Edits keep index-keyed data valid: surfaces and brushes may be changed in place or appended,
/// never removed or reordered (`brush_side_materials` stays parallel to `brushes`).
pub trait WorldExtension: Send + Sync {
    /// Stable id for reports and selection.
    fn id(&self) -> &str;
    /// Applies the contributor's edits; returns how many it applied (0 for none).
    fn extend(&self, game: &str, map: &str, world: &mut World) -> usize;
}

/// Runs every contributor on `world`; returns `(id, edits)` for those that applied any.
pub fn apply_world_extensions(
    extensions: &[std::sync::Arc<dyn WorldExtension>],
    game: &str,
    map: &str,
    world: &mut World,
) -> Vec<(String, usize)> {
    extensions
        .iter()
        .filter_map(|extension| {
            let edits = extension.extend(game, map, world);
            (edits > 0).then(|| (extension.id().to_owned(), edits))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Brush, Plane};
    use glam::Vec3;
    use std::sync::Arc;

    struct AddBrush;
    impl WorldExtension for AddBrush {
        fn id(&self) -> &str {
            "fake"
        }
        fn extend(&self, game: &str, map: &str, world: &mut World) -> usize {
            if (game, map) != ("hl2", "m") {
                return 0;
            }
            world.brushes.push(Brush {
                planes: vec![Plane {
                    normal: Vec3::Z,
                    distance: 0.,
                }],
                contents: 1,
            });
            world.brush_side_materials.push(vec![String::new()]);
            1
        }
    }

    #[test]
    fn contributors_edit_only_their_map_and_report_edits() {
        let extensions: Vec<Arc<dyn WorldExtension>> = vec![Arc::new(AddBrush)];
        let mut world = World::default();
        assert!(apply_world_extensions(&extensions, "hl2", "other", &mut world).is_empty());
        assert!(world.brushes.is_empty());
        let report = apply_world_extensions(&extensions, "hl2", "m", &mut world);
        assert_eq!(report, vec![("fake".to_owned(), 1)]);
        assert_eq!(world.brushes.len(), world.brush_side_materials.len());
    }
}
