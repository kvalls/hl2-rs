//! Optional clearance for explicit NPC spawns, including their descent to the floor.
use crate::commands::{SpawnAt, SpawnClearance};
use glam::Vec3;
use hl2_simulation::ai::spawn::spawn_class;
use hl2_simulation::npc_probe::{ActorHull, Hull, NpcCollisionWorld, Query};
use hl2_simulation::physics::{Physics, npc_hull};

const MAX_DROP: f32 = 160.;
const DIRECTIONS: [(f32, f32); 8] = [
    (1., 0.),
    (-1., 0.),
    (0., 1.),
    (0., -1.),
    (1., 1.),
    (-1., 1.),
    (1., -1.),
    (-1., -1.),
];

pub(super) fn positions(physics: &mut Physics, request: &SpawnAt) -> Vec<Option<Vec3>> {
    let origins = request.origins.iter().copied().map(Vec3::from_array);
    let Some(clearance) = request.clearance else {
        return origins.map(Some).collect();
    };
    let Some((mins, maxs)) = npc_hull(spawn_class(&request.class).0) else {
        return origins.map(|_| None).collect();
    };
    physics.refresh_entity_queries();
    let hull = Hull { mins, maxs };
    let mut reserved = Vec::with_capacity(request.origins.len());
    origins
        .map(|origin| {
            let (position, feet) = nearby_positions(origin).find_map(|candidate| {
                landing(physics, candidate, hull, clearance, &reserved)
                    .map(|feet| (candidate, feet))
            })?;
            // A batch is placed before entities are inserted or queued for late precache.
            reserved.push(ActorHull {
                entity: None,
                feet,
                hull,
            });
            Some(position)
        })
        .collect()
}

fn nearby_positions(origin: Vec3) -> impl Iterator<Item = Vec3> {
    std::iter::once(origin).chain((1..=6).flat_map(move |ring| {
        let radius = ring as f32 * 32.;
        DIRECTIONS
            .into_iter()
            .map(move |(x, y)| origin + Vec3::new(x * radius, y * radius, 0.))
    }))
}

fn landing(
    physics: &Physics,
    origin: Vec3,
    hull: Hull,
    clearance: SpawnClearance,
    reserved: &[ActorHull],
) -> Option<Vec3> {
    let query = Query {
        transients: reserved,
        ..Default::default()
    };
    if clearance == SpawnClearance::Air {
        return physics
            .npc_trace_hull(origin, origin, hull, query)
            .clear_path()
            .then_some(origin);
    }
    let hit = physics.npc_trace_hull(origin, origin - Vec3::Z * MAX_DROP, hull, query);
    let drop = hit.trace.fraction * MAX_DROP;
    (!hit.trace.start_solid
        && !hit.transient
        && hit.trace.normal.z >= 0.7
        // A head or a low overhang above the intended floor is not a landing spot.
        && drop >= hull.maxs.z - hull.mins.z
        && drop < MAX_DROP)
        .then(|| origin - Vec3::Z * drop)
}
