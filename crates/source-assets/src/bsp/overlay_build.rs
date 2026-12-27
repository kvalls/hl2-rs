//! Batch clipped brush and terrain fragments by overlay and lightmap page.
use super::{BspTables, OverlayTarget};
use glam::Vec3;
use modkit_core::{Surface, Vertex};
use std::collections::BTreeMap;

pub(super) fn build_overlays(
    tables: &BspTables<'_>,
    overlays: &[crate::overlays::Overlay],
    overlay_targets: &BTreeMap<usize, OverlayTarget>,
    terrain: &[Surface],
    out_overlays: &mut Vec<Surface>,
    warnings: &mut Vec<String>,
) {
    for overlay in overlays {
        let material = match tables.texinfo_material(overlay.texinfo) {
            Ok(material) => material,
            Err(e) => {
                warnings.push(format!("info_overlay {}: {e:#}", overlay.id));
                continue;
            }
        };
        let mut pieces: BTreeMap<(Option<usize>, bool), Surface> = BTreeMap::new();
        for target in overlay
            .faces
            .iter()
            .filter_map(|&f| overlay_targets.get(&usize::try_from(f).ok()?))
        {
            let fragments = match target.terrain {
                Some(index) => overlay.terrain_fragments(&terrain[index], target.normal),
                None => overlay.fragments(&target.polygon, target.normal),
            };
            for mut polygon in fragments {
                // Counter-clockwise around the face normal (the host's front face; world
                // faces get the same orientation from their winding normalization).
                let area = (1..polygon.len() - 1).fold(Vec3::ZERO, |sum, i| {
                    sum + (polygon[i].position - polygon[0].position)
                        .cross(polygon[i + 1].position - polygon[0].position)
                });
                if area.dot(target.normal) < 0. {
                    polygon.reverse();
                }
                let page = target.light.face.map(|l| l.page);
                let surface = pieces
                    .entry((page, target.background))
                    .or_insert_with(|| Surface {
                        flex_source: None,
                        background: target.background,
                        material: material.clone(),
                        vertices: Vec::new(),
                        indices: Vec::new(),
                        lightmap: page,
                    });
                let base = surface.vertices.len() as u32;
                surface.vertices.extend(polygon.iter().map(|v| Vertex {
                    normal: target.normal,
                    position: v.position,
                    uv: v.uv,
                    color: [255; 4],
                    skin: None,
                    light_uv: v.light_uv.unwrap_or_else(|| target.light.uv(v.position)),
                }));
                for i in 1..polygon.len() as u32 - 1 {
                    surface.indices.extend([base, base + i, base + i + 1]);
                }
            }
        }
        out_overlays.extend(pieces.into_values());
    }
}
