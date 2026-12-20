//! The convex hull of a mesh: what the map compiler takes for a model without collision.
use glam::Vec3;
use modkit_core::ConvexPiece;
use std::collections::HashSet;

/// How far out a point must lie to count.
const OUT: f32 = 0.05;

/// The hull of some points; `None` for points on one plane.
pub(super) fn of(points: &[Vec3]) -> Option<ConvexPiece> {
    let farthest = |how: &dyn Fn(Vec3) -> f32| {
        let best = (0..points.len()).max_by(|&a, &b| how(points[a]).total_cmp(&how(points[b])));
        best.filter(|&n| how(points[n]) > OUT)
    };
    let a = farthest(&|p| (p - points[0]).length()).map(|n| points[n])?;
    let b = farthest(&|p| (p - a).length())?;
    let along = (points[b] - a).normalize();
    let c = farthest(&|p| (p - a).reject_from_normalized(along).length())?;
    let up = along.cross(points[c] - a).normalize();
    let d = farthest(&|p| (p - a).dot(up).abs())?;
    let a = points.iter().position(|p| *p == a)?;
    let middle = (points[a] + points[b] + points[c] + points[d]) / 4.;
    let plane = |[a, b, c]: [usize; 3]| {
        let normal = (points[b] - points[a]).cross(points[c] - points[a]);
        normal.try_normalize().map(|n| (n, n.dot(points[a])))
    };
    // Each face with its plane, seen from outside.
    let outward = |t: [usize; 3]| {
        let (n, at) = plane(t)?;
        match n.dot(middle) > at {
            true => Some(([t[0], t[2], t[1]], (-n, -at))),
            false => Some((t, (n, at))),
        }
    };
    let first = [[a, b, c], [a, b, d], [a, c, d], [b, c, d]];
    let mut faces: Vec<_> = first.into_iter().filter_map(outward).collect();
    for (n, p) in points.iter().enumerate() {
        let (seen, kept): (Vec<_>, Vec<_>) =
            { faces.iter().copied() }.partition(|(_, (normal, at))| normal.dot(*p) > at + OUT);
        if seen.is_empty() {
            continue;
        }
        let edges = seen
            .iter()
            .flat_map(|([a, b, c], _)| [(*a, *b), (*b, *c), (*c, *a)]);
        let edges: HashSet<(usize, usize)> = edges.collect();
        faces = kept;
        let mut rim: Vec<_> = { edges.iter() }
            .filter(|(a, b)| !edges.contains(&(*b, *a)))
            .collect();
        rim.sort_unstable();
        faces.extend(rim.into_iter().filter_map(|&(a, b)| outward([a, b, n])));
    }
    let indices = faces.iter().map(|(t, _)| t.map(|i| i as u32));
    Some(ConvexPiece {
        vertices: points.to_vec(),
        indices: indices.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hull_holds_every_point_and_no_more() {
        let side = |n: usize, bit: usize| if n & bit == 0 { -8. } else { 8. };
        let mut points: Vec<Vec3> = (0..8)
            .map(|n| Vec3::new(side(n, 1), side(n, 2), side(n, 4)))
            .collect();
        points.extend([Vec3::ZERO, Vec3::splat(3.), Vec3::new(0., 0., 20.)]);
        let hull = of(&points).unwrap();
        let planes = hull.indices.iter().map(|t| {
            let [a, b, c] = t.map(|i| hull.vertices[i as usize]);
            let normal = (b - a).cross(c - a).normalize();
            (normal, normal.dot(a))
        });
        let planes: Vec<_> = planes.collect();
        // Five sides of the box, two triangles each, and the four to the tip.
        assert_eq!(planes.len(), 14);
        let inside = |p: Vec3| planes.iter().all(|(n, at)| n.dot(p) <= at + 0.1);
        assert!(points.iter().all(|p| inside(*p)));
        assert!(!inside(Vec3::new(8., 0., 12.)) && !inside(Vec3::new(9., 0., 0.)));
        assert!(of(&points[..4]).is_none(), "flat");
    }
}
