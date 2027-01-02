//! The contact points of round bases and lids. The library makes the points of two faces from
//! the first four corners of each. On a face with more corners those lie side by side: an oil
//! drum stood on one edge of its base, and what stood on its lid had ground only there. Pairs
//! with such a face get their points here, from all corners. Four of them carry, as with every
//! pair, and they stay the same ones while the shapes lie still: with others in every step a
//! bottle never stopped rocking.

use glam::{Vec2, Vec3};
use rapier3d::parry::query::details::{
    contact_manifolds_composite_shape_composite_shape, contact_manifolds_composite_shape_shape,
    contact_manifolds_trimesh_shape_shapes, contact_support_map_support_map_with_params,
    ContactManifoldsWorkspace, NormalConstraints, NormalConstraintsPair,
};
use rapier3d::parry::query::gjk::{GJKResult, VoronoiSimplex};
use rapier3d::parry::query::{
    ClosestPoints, Contact, DefaultQueryDispatcher, NonlinearRigidMotion,
    PersistentQueryDispatcher, QueryDispatcher, ShapeCastHit, ShapeCastOptions, ShapeDistance,
    ShapeIntersection, Unsupported,
};
use rapier3d::parry::shape::{FeatureId, PackedFeatureId, PolygonalFeature, ShapeType};
use rapier3d::prelude::{
    ContactData, ContactManifold, ContactManifoldData, NarrowPhase, Pose, Shape, TrackedContact,
};

type Point = TrackedContact<ContactData>;

#[cfg(test)]
mod tests;

/// A face is used with at most so many corners.
const MOST: usize = 32;
/// The library's own limits: two shapes that turned less than one degree (its cosine) and moved
/// less than this (m) against each other keep their points.
const TURNED: f32 = 0.999_847_7;
const MOVED: f32 = 1e-6;
/// So much nearer (m) than the four points that carry another one has to be to take a place.
const NEARER: f32 = 0.05 * super::SCALE;

/// The contact stage with the points of this module.
pub struct Contacts(NarrowPhase);

impl Default for Contacts {
    fn default() -> Self {
        Self(NarrowPhase::with_query_dispatcher(WholeFaces))
    }
}

impl std::ops::Deref for Contacts {
    type Target = NarrowPhase;
    fn deref(&self) -> &NarrowPhase {
        &self.0
    }
}

impl std::ops::DerefMut for Contacts {
    fn deref_mut(&mut self) -> &mut NarrowPhase {
        &mut self.0
    }
}

/// The library's answers about pairs of shapes, but for the contact points of round faces.
struct WholeFaces;

/// A face as the other shape sees it, in the space of the pair's first shape.
struct Face {
    corners: [Vec3; MOST],
    /// The corners seen along the contact normal.
    seen: [Vec2; MOST],
    /// The names of each corner and of the edge that starts there.
    names: [[PackedFeatureId; 2]; MOST],
    count: usize,
    normal: Vec3,
    name: PackedFeatureId,
}

impl Face {
    /// The face of `shape` that looks most along `toward`, for a shape at `pose`; `across` are
    /// two directions square to the contact normal.
    fn of(shape: &dyn Shape, toward: Vec3, pose: &Pose, across: [Vec3; 2]) -> Option<Self> {
        let mut four = PolygonalFeature::default();
        let (map, _) = shape.as_polygonal_feature_map()?;
        map.local_support_feature(toward, &mut four);
        let mut face = Self {
            corners: [Vec3::ZERO; MOST],
            seen: [Vec2::ZERO; MOST],
            names: [[PackedFeatureId::UNKNOWN; 2]; MOST],
            count: 0,
            normal: Vec3::ZERO,
            name: four.fid,
        };
        let mut add = |corner: Vec3, names| {
            let corner = *pose * corner;
            face.corners[face.count] = corner;
            face.seen[face.count] = Vec2::from(across.map(|axis| corner.dot(axis)));
            face.names[face.count] = names;
            face.count += 1;
        };
        if let (Some(hull), FeatureId::Face(id)) = (shape.as_convex_polyhedron(), four.fid.unpack())
        {
            let own = &hull.faces()[id as usize];
            let first = own.first_vertex_or_edge as usize;
            let corners =
                &hull.vertices_adj_to_face()[first..][..own.num_vertices_or_edges as usize];
            let edges = &hull.edges_adj_to_face()[first..];
            for (corner, edge) in corners.iter().zip(edges).take(MOST) {
                let names = [
                    PackedFeatureId::vertex(*corner),
                    PackedFeatureId::edge(*edge),
                ];
                add(hull.points()[*corner as usize], names);
            }
            face.normal = pose.rotation * own.normal;
        } else {
            for corner in 0..four.num_vertices {
                add(
                    four.vertices[corner],
                    [four.vids[corner], four.eids[corner]],
                );
            }
            let [a, b, c] = [0, 1, 2].map(|corner| face.corners[corner]);
            face.normal = (b - a).cross(c - a).normalize_or_zero();
        }
        (face.count > 2).then_some(face)
    }

    /// The sides of the outline as the other shape sees it.
    fn sides(&self) -> impl Iterator<Item = (usize, usize)> + Clone {
        let count = self.count;
        (0..count).map(move |from| (from, if from + 1 == count { 0 } else { from + 1 }))
    }

    /// Whether the outline goes around `place`.
    fn holds(&self, place: Vec2) -> bool {
        let seen = &self.seen;
        let mut turns = self
            .sides()
            .map(|(from, to)| (seen[to] - seen[from]).perp_dot(place - seen[from]));
        turns.clone().all(|turn| turn >= 0.) || turns.all(|turn| turn <= 0.)
    }

    /// How far it is from `place` along `axis` to the plane of the face.
    fn ahead(&self, place: Vec3, axis: Vec3) -> Option<f32> {
        let facing = axis.dot(self.normal);
        (facing.abs() > 1e-4).then(|| (self.corners[0] - place).dot(self.normal) / facing)
    }
}

/// How far along two lines they cross, when it is between the ends of both.
fn crossing(one: [Vec2; 2], two: [Vec2; 2]) -> Option<(f32, f32)> {
    let (along, other, between) = (one[1] - one[0], two[1] - two[0], two[0] - one[0]);
    let turn = along.perp_dot(other);
    let at = (
        between.perp_dot(other) / turn,
        between.perp_dot(along) / turn,
    );
    let inside = |part: f32| part > 0. && part < 1.;
    (inside(at.0) && inside(at.1)).then_some(at)
}

/// The contact points of two faces: the corners of each that the other covers and the places
/// where their edges cross. `axis` is the contact normal from the first to the second; the
/// points on the second are in the first one's space too.
fn overlap(
    one: &Face,
    two: &Face,
    axis: Vec3,
    mut add: impl FnMut([Vec3; 2], [PackedFeatureId; 2]),
) {
    for corner in (0..one.count).filter(|corner| two.holds(one.seen[*corner])) {
        let place = one.corners[corner];
        if let Some(gap) = two.ahead(place, axis) {
            add(
                [place, place + axis * gap],
                [one.names[corner][0], two.name],
            );
        }
    }
    for corner in (0..two.count).filter(|corner| one.holds(two.seen[*corner])) {
        let place = two.corners[corner];
        if let Some(gap) = one.ahead(place, axis) {
            add(
                [place + axis * gap, place],
                [one.name, two.names[corner][0]],
            );
        }
    }
    for (from, to) in one.sides() {
        for (start, end) in two.sides() {
            let edges = (
                [one.seen[from], one.seen[to]],
                [two.seen[start], two.seen[end]],
            );
            if let Some((here, there)) = crossing(edges.0, edges.1) {
                let places = [
                    one.corners[from].lerp(one.corners[to], here),
                    two.corners[start].lerp(two.corners[end], there),
                ];
                add(places, [one.names[from][1], two.names[start][1]]);
            }
        }
    }
}

/// The four of these points that carry: those of the last step while they are all there and no
/// other is clearly nearer, else the nearest, the one farthest from it, and the farthest to
/// either side of the line between them.
fn carriers(points: &[Point], old: &[Point], axis: Vec3) -> [usize; 4] {
    let gap = |index: usize| points[index].dist;
    let nearest = (0..points.len()).fold(0, |a, b| if gap(b) < gap(a) { b } else { a });
    let named = |old: &Point| {
        let same = |point: &Point| (point.fid1, point.fid2) == (old.fid1, old.fid2);
        points.iter().position(same)
    };
    if let [Some(a), Some(b), Some(c), Some(d)] = [0, 1, 2, 3].map(|n| old.get(n).and_then(named)) {
        let four = [a, b, c, d];
        if four.map(gap).into_iter().fold(f32::MAX, f32::min) < gap(nearest) + NEARER {
            return four;
        }
    }
    let from = |index: usize| points[index].local_p1 - points[nearest].local_p1;
    let most = |others: &[usize], value: &dyn Fn(usize) -> f32| {
        (0..points.len())
            .filter(|index| !others.contains(index))
            .max_by(|a, b| value(*a).total_cmp(&value(*b)))
            .unwrap_or(nearest)
    };
    let far = most(&[nearest], &|index| from(index).length_squared());
    let side = from(far).cross(axis);
    let left = most(&[nearest, far], &|index| from(index).dot(side));
    let right = most(&[nearest, far, left], &|index| -from(index).dot(side));
    [nearest, far, left, right]
}

/// Whether the library would leave out corners of this shape.
fn has_round_face(shape: &dyn Shape) -> bool {
    shape.as_convex_polyhedron().is_some_and(|hull| {
        hull.faces()
            .iter()
            .any(|face| face.num_vertices_or_edges > 4)
    })
}

fn has_flat_faces(shape: &dyn Shape) -> bool {
    use ShapeType::{ConvexPolyhedron, Cuboid, Triangle};
    matches!(shape.shape_type(), ConvexPolyhedron | Cuboid | Triangle)
}

/// The points of two shapes with flat faces, step by step as the library makes them
/// (`contact_manifold_pfm_pfm`), but with all corners. `None` when they are not such shapes.
fn touch(
    pos12: &Pose,
    shapes: [&dyn Shape; 2],
    limits: (
        Option<&dyn NormalConstraints>,
        Option<&dyn NormalConstraints>,
    ),
    prediction: f32,
    manifold: &mut ContactManifold,
) -> Option<()> {
    if manifold.try_update_contacts_eps(pos12, TURNED, MOVED) {
        return Some(());
    }
    let nearest = contact_support_map_support_map_with_params(
        pos12,
        shapes[0].as_support_map()?,
        shapes[1].as_support_map()?,
        prediction,
        &mut VoronoiSimplex::new(),
        manifold.local_n1.try_normalize(),
    );
    let old = std::mem::take(&mut manifold.points);
    match nearest {
        GJKResult::ClosestPoints(here, there, toward) => {
            let (mut axis, mut back) = (toward, pos12.rotation.inverse() * -toward);
            if !limits.project_local_normals(pos12, &mut axis, &mut back) {
                return Some(());
            }
            let pos21 = pos12.inverse();
            let points = &mut manifold.points;
            let add = |places: [Vec3; 2], names: [PackedFeatureId; 2]| {
                let (there, gap) = (pos21 * places[1], (places[1] - places[0]).dot(axis));
                points.push(TrackedContact::new(
                    places[0], there, names[0], names[1], gap,
                ));
            };
            let across = axis.any_orthonormal_pair().into();
            let one = Face::of(shapes[0], axis, &Pose::IDENTITY, across)?;
            let two = Face::of(shapes[1], back, pos12, across)?;
            overlap(&one, &two, axis, add);
            let gap = (there - here).dot(toward);
            if limits.0.is_some() || limits.1.is_some() {
                // A triangle's neighbours may turn the normal: points far below the nearest one
                // are then not where the shapes meet.
                points.retain(|point| gap >= 0. || point.dist >= 5. * gap);
            }
            // Where the faces do not meet flat, the nearest places are none of their corners.
            if axis == toward && points.iter().all(|point| point.dist > gap + NEARER / 2.) {
                let (there, unknown) = (pos21 * there, PackedFeatureId::UNKNOWN);
                points.push(TrackedContact::new(here, there, unknown, unknown, gap));
            }
            if points.len() > 4 {
                let four = carriers(points, &old, axis).map(|index| points[index]);
                points.clear();
                points.extend(four);
            }
            (manifold.local_n1, manifold.local_n2) = (axis, back);
        }
        GJKResult::NoIntersection(toward) => manifold.local_n1 = toward,
        _ => manifold.local_n1 = Vec3::ZERO,
    }
    manifold.match_contacts(&old);
    Some(())
}

impl PersistentQueryDispatcher<ContactManifoldData, ContactData> for WholeFaces {
    fn contact_manifolds(
        &self,
        pos12: &Pose,
        one: &dyn Shape,
        two: &dyn Shape,
        prediction: f32,
        manifolds: &mut Vec<ContactManifold>,
        workspace: &mut Option<ContactManifoldsWorkspace>,
    ) -> Result<(), Unsupported> {
        let mesh = |shape: &dyn Shape| shape.shape_type() == ShapeType::TriMesh;
        match (one.as_composite_shape(), two.as_composite_shape()) {
            (Some(one), Some(two)) => contact_manifolds_composite_shape_composite_shape(
                self, pos12, one, two, prediction, manifolds, workspace,
            ),
            _ if mesh(one) || mesh(two) => contact_manifolds_trimesh_shape_shapes(
                self, pos12, one, two, prediction, manifolds, workspace,
            ),
            (Some(one), None) => contact_manifolds_composite_shape_shape(
                self, pos12, one, two, prediction, manifolds, workspace, false,
            ),
            (None, Some(two)) => contact_manifolds_composite_shape_shape(
                self,
                &pos12.inverse(),
                two,
                one,
                prediction,
                manifolds,
                workspace,
                true,
            ),
            (None, None) => {
                if manifolds.is_empty() {
                    manifolds.push(ContactManifold::new());
                }
                let manifold = &mut manifolds[0];
                return self.contact_manifold_convex_convex(
                    pos12, one, two, None, None, prediction, manifold,
                );
            }
        }
        Ok(())
    }

    fn contact_manifold_convex_convex(
        &self,
        pos12: &Pose,
        one: &dyn Shape,
        two: &dyn Shape,
        limits1: Option<&dyn NormalConstraints>,
        limits2: Option<&dyn NormalConstraints>,
        prediction: f32,
        manifold: &mut ContactManifold,
    ) -> Result<(), Unsupported> {
        let whole = (has_round_face(one) || has_round_face(two))
            && has_flat_faces(one)
            && has_flat_faces(two);
        if whole && touch(pos12, [one, two], (limits1, limits2), prediction, manifold).is_some() {
            return Ok(());
        }
        DefaultQueryDispatcher
            .contact_manifold_convex_convex(pos12, one, two, limits1, limits2, prediction, manifold)
    }
}

impl QueryDispatcher for WholeFaces {
    fn intersection_test(
        &self,
        pos12: &Pose,
        one: &dyn Shape,
        two: &dyn Shape,
    ) -> Result<ShapeIntersection, Unsupported> {
        DefaultQueryDispatcher.intersection_test(pos12, one, two)
    }

    fn distance(
        &self,
        pos12: &Pose,
        one: &dyn Shape,
        two: &dyn Shape,
    ) -> Result<ShapeDistance, Unsupported> {
        DefaultQueryDispatcher.distance(pos12, one, two)
    }

    fn contact(
        &self,
        pos12: &Pose,
        one: &dyn Shape,
        two: &dyn Shape,
        prediction: f32,
    ) -> Result<Option<Contact>, Unsupported> {
        DefaultQueryDispatcher.contact(pos12, one, two, prediction)
    }

    fn closest_points(
        &self,
        pos12: &Pose,
        one: &dyn Shape,
        two: &dyn Shape,
        farthest: f32,
    ) -> Result<ClosestPoints, Unsupported> {
        DefaultQueryDispatcher.closest_points(pos12, one, two, farthest)
    }

    fn cast_shapes(
        &self,
        pos12: &Pose,
        velocity: Vec3,
        one: &dyn Shape,
        two: &dyn Shape,
        options: ShapeCastOptions,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes(pos12, velocity, one, two, options)
    }

    fn cast_shapes_nonlinear(
        &self,
        motion1: &NonlinearRigidMotion,
        one: &dyn Shape,
        motion2: &NonlinearRigidMotion,
        two: &dyn Shape,
        start: f32,
        end: f32,
        stop_inside: bool,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes_nonlinear(
            motion1,
            one,
            motion2,
            two,
            start,
            end,
            stop_inside,
        )
    }
}
