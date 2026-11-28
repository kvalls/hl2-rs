//! Judges replay placements against their maps (driven by `scripts/checks/replay_coords.py`):
//! the eye inside the sealed map, the player hull or a flying camera's box clear of brushes and
//! displacements, and a walking player on ground. Reads the request file named by
//! `REPLAY_COORDS_REQUEST` (lines `<id> <[game:]map> <walk|fly> <x> <y> <z>`, the eye) and prints
//! `coord <id> ok` or `coord <id> <issue>` with the nearest valid standing eye when one is close.
use glam::{Vec2, Vec3};
use modkit_core::World;
use source_assets::visibility::VisibilityIndex;

const HULL_MINS: Vec3 = Vec3::new(-16., -16., 0.);
const HULL_MAXS: Vec3 = Vec3::new(16., 16., 72.);
const EYE_HEIGHT: f32 = 64.;
/// Ground a walking placement must find below its feet.
const MAX_DROP: f32 = 64.;
/// A flying camera keeps the view's near plane (1 unit) clear of solids.
const CAMERA_CLEARANCE: f32 = 1.;
/// How far a standing spot may sink into a displacement before it counts as clipping it.
const SINK_TOLERANCE: f32 = 1.;

struct Map {
    world: World,
    visibility: VisibilityIndex,
    /// Displacement triangles with their 2D bounds.
    terrain: Vec<([Vec3; 3], Vec2, Vec2)>,
}

impl Map {
    fn inside(&self, point: Vec3) -> bool {
        self.visibility.cluster(point).is_ok_and(|c| c >= 0)
    }
    fn brush_solid(&self, at: Vec3, mins: Vec3, maxs: Vec3) -> bool {
        self.world.trace(at, at, mins, maxs).start_solid
    }
    /// The highest displacement point in the vertical span `bottom..=top` over the rectangle.
    fn terrain_top(&self, lo: Vec2, hi: Vec2, bottom: f32, top: f32) -> Option<f32> {
        let mut best: Option<f32> = None;
        let mut keep = |z: f32| {
            if (bottom..=top).contains(&z) && best.is_none_or(|b| z > b) {
                best = Some(z);
            }
        };
        let samples = [
            lo,
            hi,
            Vec2::new(lo.x, hi.y),
            Vec2::new(hi.x, lo.y),
            (lo + hi) / 2.,
        ];
        for (tri, tri_lo, tri_hi) in &self.terrain {
            if tri_hi.x < lo.x || tri_lo.x > hi.x || tri_hi.y < lo.y || tri_lo.y > hi.y {
                continue;
            }
            for vertex in tri {
                if vertex.x >= lo.x && vertex.x <= hi.x && vertex.y >= lo.y && vertex.y <= hi.y {
                    keep(vertex.z);
                }
            }
            for point in samples {
                if let Some(z) = height_on(tri, point) {
                    keep(z);
                }
            }
        }
        best
    }
    /// Why a walking placement with these feet is invalid, if it is.
    fn walking_issue(&self, feet: Vec3) -> Option<&'static str> {
        if !self.inside(feet + Vec3::Z * EYE_HEIGHT) {
            return Some("outside_map");
        }
        let (lo, hi) = ((feet + HULL_MINS).truncate(), (feet + HULL_MAXS).truncate());
        if self.brush_solid(feet, HULL_MINS, HULL_MAXS)
            || self
                .terrain_top(lo, hi, feet.z, feet.z + HULL_MAXS.z)
                .is_some_and(|z| z > feet.z + SINK_TOLERANCE)
        {
            return Some("in_solid");
        }
        let down = self
            .world
            .trace(feet, feet - Vec3::Z * MAX_DROP, HULL_MINS, HULL_MAXS);
        let terrain = self.terrain_top(lo, hi, feet.z - MAX_DROP, feet.z + SINK_TOLERANCE);
        (down.fraction >= 1. && terrain.is_none()).then_some("no_ground")
    }
    fn flying_issue(&self, eye: Vec3) -> Option<&'static str> {
        if !self.inside(eye) {
            return Some("outside_map");
        }
        let r = Vec3::splat(CAMERA_CLEARANCE);
        let (lo, hi) = ((eye - r).truncate(), (eye + r).truncate());
        (self.brush_solid(eye, -r, r)
            || self.terrain_top(lo, hi, eye.z - r.z, eye.z + r.z).is_some())
        .then_some("in_solid")
    }
    /// The nearest valid standing eye within 64 units across and 128 up of an invalid one.
    fn nearest_standing(&self, eye: Vec3) -> Option<Vec3> {
        let feet = eye - Vec3::Z * EYE_HEIGHT;
        let mut best: Option<Vec3> = None;
        for dz in [0., 8., 16., 32., 64., 96., 128.] {
            for ix in -4..=4 {
                for iy in -4..=4 {
                    let start = feet + Vec3::new(ix as f32 * 16., iy as f32 * 16., dz);
                    if self.brush_solid(start, HULL_MINS, HULL_MAXS) {
                        continue;
                    }
                    let drop = dz + MAX_DROP;
                    let down =
                        self.world
                            .trace(start, start - Vec3::Z * drop, HULL_MINS, HULL_MAXS);
                    let lo = (start + HULL_MINS).truncate();
                    let hi = (start + HULL_MAXS).truncate();
                    let brush_floor =
                        (down.fraction < 1.).then_some(start.z - drop * down.fraction);
                    let terrain = self.terrain_top(lo, hi, start.z - drop, start.z);
                    let Some(floor) = brush_floor.into_iter().chain(terrain).reduce(f32::max)
                    else {
                        continue;
                    };
                    let candidate = Vec3::new(start.x, start.y, floor.ceil()).round();
                    if self.walking_issue(candidate).is_some() {
                        continue;
                    }
                    let candidate = candidate + Vec3::Z * EYE_HEIGHT;
                    if best.is_none_or(|b| candidate.distance(eye) < b.distance(eye)) {
                        best = Some(candidate);
                    }
                }
            }
        }
        best
    }
}

/// The height of a triangle's plane over `point`, when the point lies over the triangle.
fn height_on([a, b, c]: &[Vec3; 3], point: Vec2) -> Option<f32> {
    let (a2, b2, c2) = (a.truncate(), b.truncate(), c.truncate());
    let area = (b2 - a2).perp_dot(c2 - a2);
    if area.abs() < 1e-6 {
        return None;
    }
    let u = (b2 - point).perp_dot(c2 - point) / area;
    let v = (c2 - point).perp_dot(a2 - point) / area;
    let w = 1. - u - v;
    (u >= -1e-4 && v >= -1e-4 && w >= -1e-4).then_some(u * a.z + v * b.z + w * c.z)
}

fn load(root: &std::path::Path, map: &str) -> Map {
    let (game, name) = map
        .split_once(':')
        .unwrap_or((source_assets::install::BASE_GAME, map));
    let vfs = source_assets::vpk::Vfs::mount_game(root, game).unwrap();
    let bytes = vfs
        .read(&format!("maps/{name}.bsp"))
        .unwrap()
        .unwrap_or_else(|| panic!("map {name} is not installed"));
    let bsp = source_assets::bsp::Bsp::parse(&bytes).unwrap();
    let world = bsp.world(name).unwrap();
    let mut terrain = Vec::new();
    for surface in &world.terrain {
        for tri in surface.indices.as_chunks::<3>().0 {
            let tri = [0, 1, 2].map(|i| surface.vertices[tri[i] as usize].position);
            let lo = tri[0].min(tri[1]).min(tri[2]).truncate();
            let hi = tri[0].max(tri[1]).max(tri[2]).truncate();
            terrain.push((tri, lo, hi));
        }
    }
    Map {
        visibility: bsp.visibility_index().unwrap(),
        world,
        terrain,
    }
}

#[test]
#[ignore = "reads the installed game; run by scripts/checks/replay_coords.py"]
fn replay_coords() {
    let Ok(request) = std::env::var("REPLAY_COORDS_REQUEST") else {
        return;
    };
    let request = std::fs::read_to_string(request).unwrap();
    let game = source_assets::install::discover().unwrap();
    let mut loaded: Option<(String, Map)> = None;
    for line in request.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [id, name, mode, x, y, z] = fields[..] else {
            panic!("bad request line {line:?}");
        };
        if loaded.as_ref().is_none_or(|(loaded, _)| loaded != name) {
            loaded = Some((name.to_owned(), load(&game, name)));
        }
        let map = &loaded.as_ref().unwrap().1;
        let eye = Vec3::new(x.parse().unwrap(), y.parse().unwrap(), z.parse().unwrap());
        let issue = match mode {
            "fly" => map.flying_issue(eye),
            _ => map.walking_issue(eye - Vec3::Z * EYE_HEIGHT),
        };
        match issue {
            None => println!("coord {id} ok"),
            Some(issue) => match map.nearest_standing(eye) {
                Some(e) => println!(
                    "coord {id} {issue}; nearest standing eye {} {} {}",
                    e.x, e.y, e.z
                ),
                None => println!("coord {id} {issue}; no standing spot within 64 units"),
            },
        }
    }
}
