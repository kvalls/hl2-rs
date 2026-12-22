//! Lifting a brush out of the map: the same box as a placed brush, looking as it did. What it
//! shows is read from its faces (exact texture mapping, baked light) before the map loses it.

use crate::baked::{self, Lit};
use crate::brush::{self, SIDES, VISIBLE, side_at};
use crate::edit::{Bounds, TextureSpec};
use crate::entity::{Placed, Side};
use crate::geometry::{Aabb, Facing};
use crate::polygon;
use glam::Vec3;
use modkit_core::{Surface, Vertex, World, look};

/// A map brush as a placed one, standing where it stands: its record and its light.
pub fn lift(world: &World, bounds: Bounds) -> Result<(Placed, Vec<Lit>), String> {
    let index = crate::edit::named(world, bounds)?;
    let b = brush::bounds(world, index).ok_or("not an axial brush")?;
    let contents = world.brushes[index].contents;
    if contents & VISIBLE == 0 {
        return Err(format!(
            "brush {index} is an invisible one (contents {contents:#x})"
        ));
    }
    let centre = (b.min + b.max) / 2.;
    let faces = sides(world, index, b);
    let area = |f: &(Facing, &str, Vec<Face>)| -> f32 {
        f.2.iter()
            .map(|(_, t)| polygon::area(t.map(|v| v.position)))
            .sum()
    };
    // Sides nobody could see often have no material of their own.
    let most = faces.iter().max_by(|a, b| area(a).total_cmp(&area(b)));
    let most = most.filter(|f| !f.2.is_empty()).map(|f| f.1);
    let most = most.ok_or_else(|| format!("brush {index} shows no face of its own"))?;
    let side = |(facing, material, faces): &(Facing, &str, Vec<Face>)| {
        let shown = if brush::is_shown(material) {
            material
        } else {
            look::base(most)
        };
        let side = Side {
            material: shown.to_ascii_lowercase(),
            texture: TextureSpec::default(),
            mapping: mapping(faces, *facing, centre),
        };
        (facing.name().to_owned(), side)
    };
    let placed = Placed {
        id: 0,
        origin: centre.to_array(),
        angles: [0.; 3],
        min: (b.min - centre).to_array(),
        max: (b.max - centre).to_array(),
        contents,
        lifted: Some(bounds),
        sides: faces.iter().map(side).collect(),
    };
    placed.check()?;
    Ok((placed, light_of(&faces, b)))
}

/// The baked light on a map brush's own faces, about its centre: what a brush lifted from
/// there is lit by. Empty when it has none.
pub fn light(world: &World, bounds: Bounds) -> Vec<Lit> {
    let Ok(index) = crate::edit::named(world, bounds) else {
        return Vec::new();
    };
    let Some(b) = brush::bounds(world, index) else {
        return Vec::new();
    };
    light_of(&sides(world, index, b), b)
}

fn light_of(sides: &[(Facing, &str, Vec<Face>)], b: Aabb) -> Vec<Lit> {
    let centre = (b.min + b.max) / 2.;
    let mut lit = Vec::new();
    for (facing, _, faces) in sides {
        // A face can run on over the next brush.
        let mut within = b.brush(brush::SOLID).planes;
        for plane in &mut within {
            if plane.normal.dot(facing.normal()).abs() > 0.999 {
                plane.distance += 1.;
            }
        }
        for &(surface, t) in faces {
            let Some(whole) = Lit::new(surface, t) else {
                continue;
            };
            let inside = polygon::inside(&whole.position, &within);
            for position in polygon::triangles(&inside, whole.normal, true) {
                let light_uv = position.map(|p| whole.at(p));
                let piece = Lit {
                    position,
                    light_uv,
                    ..whole.clone()
                };
                lit.push(piece.moved(-centre));
            }
        }
    }
    lit
}

type Face<'a> = (&'a Surface, [&'a Vertex; 3]);

/// Each side's recorded material and the triangles of it on that side (others may be decals).
fn sides(world: &World, index: usize, b: Aabb) -> [(Facing, &str, Vec<Face<'_>>); 6] {
    let near: Vec<Face> = baked::touching(world, b.expanded(0.5)).collect();
    let materials = world.brush_side_materials.get(index);
    SIDES.map(|facing| {
        let planes = world.brushes[index].planes.iter();
        let side = { planes }.position(|p| p.normal.dot(facing.normal()) > 0.999);
        let material = side.and_then(|i| materials?.get(i)).map_or("", |m| m);
        let (at, rect) = (side_at(b, facing), brush::side_rect(b, facing));
        let own = near.iter().copied();
        let own = own
            .filter(|(s, _)| s.material.eq_ignore_ascii_case(material))
            .filter(|(_, t)| brush::on_side(*t, facing, at))
            .filter(|(_, t)| brush::touches(*t, facing.tangents(), rect));
        (facing, material, own.collect())
    })
}

/// The texture coordinates of a side's faces as a function of the place on it, about `centre`:
/// for each, its change along both tangent axes and its value at the centre.
fn mapping(faces: &[Face], facing: Facing, centre: Vec3) -> Option<[[f32; 3]; 2]> {
    let size = |f: &&Face| polygon::area(f.1.map(|v| v.position));
    let (_, t) = faces.iter().max_by(|a, b| size(a).total_cmp(&size(b)))?;
    let (a, b) = facing.tangents();
    let at = t.map(|v| (v.position - centre).as_dvec3());
    let (d1, d2) = (at[1] - at[0], at[2] - at[0]);
    let det = d1[a] * d2[b] - d2[a] * d1[b];
    if det.abs() < 1e-3 {
        return None;
    }
    Some([0, 1].map(|axis| {
        let uv = t.map(|v| f64::from(v.uv[axis]));
        let (e1, e2) = (uv[1] - uv[0], uv[2] - uv[0]);
        let (along, across) = (
            (e1 * d2[b] - e2 * d1[b]) / det,
            (e2 * d1[a] - e1 * d2[a]) / det,
        );
        let origin = uv[0] - along * at[0][a] - across * at[0][b];
        [along, across, origin].map(|v| v as f32)
    }))
}
