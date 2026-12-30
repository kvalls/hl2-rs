//! CAI_TacticalServices::FindBackAwayPos: where an NPC backs away from a threat.
use super::{nearest_usable, Controller};
use crate::npc_probe::{self, GroundConfig, NpcCollisionWorld, Query};
use glam::Vec3;

/// FindBackAwayPos's first vector goal: 10 feet, and no less.
const BACKAWAY_DIST: f32 = 10. * 12.;

impl Controller {
    /// CAI_TacticalServices::FindBackAwayPos for `entity` standing at `feet`: a ground move
    /// straight away from `threat` (CAI_Navigator::FindVectorGoal: 120 units, deflected along
    /// what blocks it, 120 covered in all), else FindBackAwayNode, else a shorter vector goal
    /// (hull width x 4, at least x 2). None: no place to back away.
    pub fn find_backaway<W: NpcCollisionWorld>(
        &self,
        world: &W,
        entity: usize,
        feet: Vec3,
        threat: Vec3,
        query: Query<'_>,
    ) -> Option<Vec3> {
        let ground = self.actors.get(&entity)?.ground;
        let passes = self.passes(entity);
        let query = Query {
            excluded_entities: &passes,
            ..query
        };
        // NAV_GROUND moves stay on the floor: the away direction is horizontal.
        let away = Vec3::new(feet.x - threat.x, feet.y - threat.y, 0.).normalize_or_zero();
        if away == Vec3::ZERO {
            return None;
        }
        let width = ground.hull.maxs.x - ground.hull.mins.x;
        vector_goal(
            world,
            feet,
            away,
            (BACKAWAY_DIST, BACKAWAY_DIST, true),
            ground,
            query,
        )
        .or_else(|| self.backaway_node(feet, threat))
        .or_else(|| {
            vector_goal(
                world,
                feet,
                away,
                (width * 4., width * 2., true),
                ground,
                query,
            )
        })
    }
    /// TASK_MOVE_AWAY_PATH's ways for `entity` at `feet` facing `forward`, each `distance` long:
    /// backwards, to the left, to the right, then backwards along the nearest axis for as little
    /// as 6 units.
    pub fn find_move_away<W: NpcCollisionWorld>(
        &self,
        world: &W,
        entity: usize,
        (feet, forward, distance): (Vec3, Vec3, f32),
        query: Query<'_>,
    ) -> Option<Vec3> {
        let ground = self.actors.get(&entity)?.ground;
        let passes = self.passes(entity);
        let query = Query {
            excluded_entities: &passes,
            ..query
        };
        let yaw = forward.y.atan2(forward.x).to_degrees();
        let axis = ((yaw + 180.) / 90.).round() * 90.;
        let ways = [
            (yaw + 180., 36., true),
            (yaw + 91., 24., true),
            (yaw + 271., 24., true),
            (axis, 6., false),
        ];
        ways.into_iter().find_map(|(yaw, min, deflects)| {
            let dir = glam::Vec2::from_angle(yaw.to_radians()).extend(0.);
            let reach = (distance, distance.min(min), deflects);
            vector_goal(world, feet, dir, reach, ground, query)
        })
    }
    /// CAI_TacticalServices::FindBackAwayNode: the first usable link of the usable node
    /// nearest `origin` to a node farther from `threat` that does not lie toward it.
    fn backaway_node(&self, origin: Vec3, threat: Vec3) -> Option<Vec3> {
        let (positions, adjacent) = self.usable_graph()?;
        let me = nearest_usable(&positions, origin)?;
        let current = threat.distance(origin);
        let to_threat = (threat - origin).normalize_or_zero();
        adjacent[me]
            .iter()
            .filter_map(|&node| positions[node])
            .find(|&p| {
                threat.distance(p) > current && (p - origin).normalize_or_zero().dot(to_threat) < 0.
            })
    }
}

/// CAI_Navigator::FindVectorGoal: a ground move `target` units along `dir`; when something
/// blocks it and it may `deflect`, the rest continues along the blocking plane
/// (CalculateDeflection). The end of the last move, or None when less than `min` was
/// covered.
fn vector_goal<W: NpcCollisionWorld>(
    world: &W,
    start: Vec3,
    dir: Vec3,
    (target, min, deflects): (f32, f32, bool),
    ground: GroundConfig,
    query: Query<'_>,
) -> Option<Vec3> {
    let flat = |v: Vec3| Vec3::new(v.x, v.y, 0.);
    let first = npc_probe::ground_reach(world, start, start + dir * target, ground, query);
    if first.completed {
        return Some(first.end);
    }
    let mut covered = flat(first.end - start).length();
    let mut end = first.end;
    let normal = flat(first.normal);
    if deflects && normal != Vec3::ZERO {
        let along = normal.cross(dir.cross(normal));
        // Straight into a wall there is no side to go to; native stops there as well.
        let deflect = if along.length() > 1e-4 {
            along.normalize()
        } else {
            Vec3::ZERO
        };
        let rest = first.end + deflect * (target - covered);
        let second = npc_probe::ground_reach(world, first.end, rest, ground, query);
        covered += flat(second.end - first.end).length();
        end = second.end;
    }
    (covered >= min + 0.01).then_some(end)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{cube, make_controller, world};
    use crate::physics::Physics;
    use glam::Vec3;

    #[test]
    fn moving_away_goes_backwards_then_aside_then_a_little_way_back() {
        let query = crate::npc_probe::Query {
            excluded_entities: &[7],
            ..Default::default()
        };
        let controller = make_controller(None);
        let away = |yaw: f32, walls: &[modkit_core::Brush]| {
            let physics = Physics::new(&world(walls.to_vec()));
            let facing = glam::Vec2::from_angle(yaw.to_radians()).extend(0.);
            controller.find_move_away(&physics, 7, (Vec3::ZERO, facing, 120.), query)
        };
        let goal = away(0., &[]).expect("open floor");
        assert!(goal.distance(Vec3::X * -120.) < 3., "{goal}");
        // Walls 11 units from the body: a slanted way back slides along the one behind.
        let back = cube(Vec3::new(-48., -500., 0.), Vec3::new(-24., 500., 200.));
        let left = cube(Vec3::new(-500., 24., 0.), Vec3::new(500., 48., 200.));
        let goal = away(-1., std::slice::from_ref(&back)).expect("along the wall");
        assert!(goal.y > 100., "{goal}");
        // Square to it there is no side: to the left, with a wall there to the right.
        let goal = away(0., std::slice::from_ref(&back)).expect("left");
        assert!(goal.y > 100., "{goal}");
        let goal = away(0., &[back.clone(), left.clone()]).expect("right");
        assert!(goal.y < -100., "{goal}");
        // Shut in: straight back for what there is.
        let right = cube(Vec3::new(-500., -48., 0.), Vec3::new(500., -24., 200.));
        let front = cube(Vec3::new(24., -500., 0.), Vec3::new(48., 500., 200.));
        let goal = away(0., &[back, left, right, front]).expect("a little");
        assert!(
            (-12. ..-6.).contains(&goal.x) && goal.y.abs() < 1.,
            "{goal}"
        );
    }

    #[test]
    fn backing_away_moves_ten_feet_from_the_threat_slides_along_walls_and_can_fail() {
        let excluded = [7];
        let query = crate::npc_probe::Query {
            excluded_entities: &excluded,
            ..Default::default()
        };
        let controller = make_controller(None);
        // Open floor: straight away, 120 units.
        let physics = Physics::new(&world(vec![]));
        let p = controller
            .find_backaway(&physics, 7, Vec3::ZERO, Vec3::X * 100., query)
            .unwrap();
        assert!((p - Vec3::new(-120., 0., 0.)).length() < 1., "{p}");
        // A wall 40 units behind, across the away direction at an angle: the move slides
        // along it and still covers 120 units.
        let wall = |x: f32| cube(Vec3::new(x - 8., -500., 0.), Vec3::new(x, 500., 200.));
        let physics = Physics::new(&world(vec![wall(-40.)]));
        let threat = Vec3::new(100., -60., 0.);
        let p = controller
            .find_backaway(&physics, 7, Vec3::ZERO, threat, query)
            .unwrap();
        assert!(p.x > -40. && p.y > 30., "{p}");
        // Head-on into a wall right behind: no deflection, so the shorter goal fails too.
        let physics = Physics::new(&world(vec![wall(-20.)]));
        assert!(controller
            .find_backaway(&physics, 7, Vec3::ZERO, Vec3::X * 100., query)
            .is_none());
    }
}
