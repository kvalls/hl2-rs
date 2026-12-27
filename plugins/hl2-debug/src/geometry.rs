//! Geometry beside screenshots: what a shot shows, in numbers. The camera that drew it (so any
//! pixel turns into a ray and any point into a pixel), the brush under the crosshair, and the
//! brushes in view, nearest first, each with its bounds, contents, side materials, texture
//! repeat and the rectangle it covers on the image. Engine-free; the Bevy adapter writes it as
//! `<shot>.json` and answers `debug_pick` from the last shot's camera.

use glam::{Vec2, Vec3};
use hl2_map_edit::{brush, command, geometry::Aabb};
use modkit_core::World;
use serde::Serialize;

mod item;
pub mod movement;
mod outline;
mod shape;
pub use item::{Aim, Item};
pub(crate) use outline::segment;
pub use outline::{Details, Outline, Survey};
pub use shape::{Pose, Shape};

/// An image rectangle `[x0, y0, x1, y1]` in pixels.
type Rect = [f32; 4];

/// Most brushes a dump lists.
pub const DUMP_LIMIT: usize = 48;
/// How far a dump looks for brushes.
const RANGE: f32 = 4096.;

/// A camera as rendered, in Source axes, and the image it drew.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub origin: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// Vertical field of view, radians.
    pub vertical_fov: f32,
    /// Image size, pixels.
    pub size: [u32; 2],
}

impl Camera {
    fn half_extent(&self) -> Vec2 {
        let tan = (self.vertical_fov / 2.).tan();
        let aspect = self.size[0] as f32 / self.size[1].max(1) as f32;
        Vec2::new(tan * aspect, tan)
    }
    /// The pixel a point lands on, if it is in front of the camera.
    pub fn project(&self, point: Vec3) -> Option<Vec2> {
        let d = point - self.origin;
        let depth = d.dot(self.forward);
        if depth <= 0.1 {
            return None;
        }
        let ndc = Vec2::new(d.dot(self.right), d.dot(self.up)) / (depth * self.half_extent());
        let [w, h] = self.size.map(|v| v as f32);
        Some(Vec2::new((ndc.x + 1.) / 2. * w, (1. - ndc.y) / 2. * h))
    }
    /// The view ray through a pixel (unit direction).
    pub fn ray(&self, pixel: Vec2) -> (Vec3, Vec3) {
        let [w, h] = self.size.map(|v| v as f32);
        let ndc = Vec2::new(pixel.x / w * 2. - 1., 1. - pixel.y / h * 2.) * self.half_extent();
        let direction = self.forward + self.right * ndc.x + self.up * ndc.y;
        (self.origin, direction.normalize_or_zero())
    }
    /// Whether some of a box is inside the image, whatever stands before it.
    pub fn sees(&self, (min, max): (Vec3, Vec3)) -> bool {
        screen_rect(Aabb { min, max }, self).is_some()
    }
    fn centre(&self) -> Vec2 {
        Vec2::new(self.size[0] as f32, self.size[1] as f32) / 2.
    }
}

/// The dump written beside a shot.
/// What a shot shows, written as `<shot>.json` by [`Dump::to_text`].
#[derive(Clone, Debug, Serialize)]
pub struct Dump {
    pub map: String,
    pub image: Option<String>,
    pub size: [u32; 2],
    pub camera: CameraView,
    pub player_feet: [f32; 3],
    /// The brush at the image centre.
    pub crosshair: Option<HitView>,
    /// Brushes in view, nearest first, at most [`DUMP_LIMIT`].
    pub brushes: Vec<BrushView>,
    /// Props and brush entities around the player, nearest first (messages only).
    pub nearby: Vec<Item>,
}

#[derive(Clone, Debug, Serialize)]
pub struct CameraView {
    pub origin: [f32; 3],
    pub forward: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub vertical_fov_degrees: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct HitView {
    pub brush: usize,
    pub side: String,
    pub point: [f32; 3],
    pub distance: f32,
    /// The generator part that made the brush (`World::provenance`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made_by: Option<String>,
    /// The point in that part's own frame (a map extension wall: along it, up from the floor).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_frame: Option<[f32; 2]>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BrushView {
    pub index: usize,
    pub bounds: [[f32; 3]; 2],
    pub contents: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made_by: Option<String>,
    pub distance: f32,
    /// Image rectangle `[x0, y0, x1, y1]`, clamped to the image.
    pub rect: [f32; 4],
    /// Part of it is behind the camera (the rectangle is then the whole image).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub partial: bool,
    pub sides: Vec<SideView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SideView {
    pub side: String,
    pub material: String,
    /// The face's material, when it differs from the side's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
    /// The face's texture repeat; none when the side has no face.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat: Option<f32>,
}

impl Dump {
    /// JSON with one brush per line, so it reads top to bottom like a list.
    pub fn to_text(&self) -> String {
        let mut text = String::from("{\n");
        text += &format!("  \"map\": {},\n", line(&self.map));
        text += &format!("  \"image\": {},\n", line(&self.image));
        text += &format!("  \"size\": {},\n", line(&self.size));
        text += &format!("  \"camera\": {},\n", line(&self.camera));
        text += &format!("  \"player_feet\": {},\n", line(&self.player_feet));
        text += &format!("  \"crosshair\": {},\n", line(&self.crosshair));
        if !self.nearby.is_empty() {
            text += &format!("  \"nearby\": {},\n", list(&self.nearby));
        }
        text + &format!("  \"brushes\": {}\n}}\n", list(&self.brushes))
    }
}

/// One-line JSON of a value.
pub(crate) fn line<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".into())
}

/// JSON list with one element per line, inside an object.
pub(crate) fn list<T: Serialize>(values: &[T]) -> String {
    let lines: Vec<String> = values.iter().map(|v| format!("    {}", line(v))).collect();
    match lines.is_empty() {
        true => "[\n  ]".into(),
        false => format!("[\n{}\n  ]", lines.join(",\n")),
    }
}

/// A tenth of a unit is as close as a dump needs.
pub(crate) fn tenth(v: f32) -> f32 {
    (v * 10.).round() / 10.
}

pub(crate) fn tenths(v: Vec3) -> [f32; 3] {
    v.to_array().map(tenth)
}

/// The dump of a shot.
pub fn dump(world: &World, camera: &Camera, feet: Vec3) -> Dump {
    let brushes = in_view(world, camera)
        .into_iter()
        .take(DUMP_LIMIT)
        .map(|(index, distance, rect)| brush_view(world, index, distance, rect))
        .collect();
    let axis = |v: Vec3| v.to_array().map(|c| (c * 1000.).round() / 1000.);
    Dump {
        map: world.name.clone(),
        image: None,
        size: camera.size,
        camera: CameraView {
            origin: tenths(camera.origin),
            forward: axis(camera.forward),
            right: axis(camera.right),
            up: axis(camera.up),
            vertical_fov_degrees: tenth(camera.vertical_fov.to_degrees()),
        },
        player_feet: tenths(feet),
        crosshair: hit_view(world, camera, camera.centre()),
        brushes,
        nearby: Vec::new(),
    }
}

/// `debug_pick`: what a pixel of the shot shows.
pub fn pick(world: &World, camera: &Camera, pixel: Vec2) -> Vec<String> {
    let (origin, direction) = camera.ray(pixel);
    match brush::hit(
        world,
        (origin, direction),
        command::LOOK_RANGE,
        brush::VISIBLE,
    ) {
        Some(hit) => command::info(world, hit.brush, Some((hit, "at that pixel"))),
        None => vec![format!(
            "debug_pick {} {}: no brush there",
            pixel.x, pixel.y
        )],
    }
}

fn hit_view(world: &World, camera: &Camera, pixel: Vec2) -> Option<HitView> {
    let ray = camera.ray(pixel);
    let hit = brush::hit(world, ray, command::LOOK_RANGE, brush::VISIBLE)?;
    let part = modkit_core::Provenance::of(&world.provenance, hit.brush);
    Some(HitView {
        brush: hit.brush,
        side: command::side_name(command::facing_of(hit.normal)),
        point: tenths(hit.point),
        distance: tenth(hit.distance),
        made_by: part.map(|p| p.path.clone()),
        in_frame: part
            .and_then(|p| p.frame)
            .map(|f| f.local(hit.point).map(tenth)),
    })
}

/// Visible brushes in range, nearest first, with their distance and image rectangle. A brush
/// counts as visible when a ray through the centre or a corner of its rectangle meets it first.
fn in_view(world: &World, camera: &Camera) -> Vec<(usize, f32, (Rect, bool))> {
    let picker = brush::Picker::new(world, brush::VISIBLE);
    let mut found: Vec<(usize, f32, (Rect, bool))> = (0..world.brushes.len())
        .filter(|&i| world.brushes[i].contents & brush::VISIBLE != 0)
        .filter_map(|i| {
            let b = bounds(world, i)?;
            let distance = distance_to(b, camera.origin);
            if distance > RANGE {
                return None;
            }
            let rect = screen_rect(b, camera)?;
            visible(&picker, camera, i, rect.0).then_some((i, distance, rect))
        })
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found
}

fn visible(picker: &brush::Picker, camera: &Camera, index: usize, [x0, y0, x1, y1]: Rect) -> bool {
    let inset = |a: f32, b: f32| (a + (b - a) * 0.1, b - (b - a) * 0.1);
    let ((x0, x1), (y0, y1)) = (inset(x0, x1), inset(y0, y1));
    let centre = Vec2::new((x0 + x1) / 2., (y0 + y1) / 2.);
    [
        centre,
        Vec2::new(x0, y0),
        Vec2::new(x1, y0),
        Vec2::new(x0, y1),
        Vec2::new(x1, y1),
    ]
    .into_iter()
    .any(|pixel| {
        let ray = camera.ray(pixel);
        picker.hit(ray, RANGE).is_some_and(|hit| hit.brush == index)
    })
}

/// The part of the image a box covers, clamped to it; `None` when it is off the image or
/// wholly behind the camera. A box reaching behind the camera is taken to cover the whole
/// image (and marked partial).
fn screen_rect(b: Aabb, camera: &Camera) -> Option<(Rect, bool)> {
    let [w, h] = camera.size.map(|v| v as f32);
    let corners = (0..8).map(|i| {
        Vec3::new(
            if i & 1 == 0 { b.min.x } else { b.max.x },
            if i & 2 == 0 { b.min.y } else { b.max.y },
            if i & 4 == 0 { b.min.z } else { b.max.z },
        )
    });
    let (mut lo, mut hi, mut behind) = (Vec2::MAX, Vec2::MIN, false);
    for corner in corners {
        match camera.project(corner) {
            Some(p) => (lo, hi) = (lo.min(p), hi.max(p)),
            None => behind = true,
        }
    }
    if behind {
        if lo.x > hi.x {
            return None;
        }
        (lo, hi) = (Vec2::ZERO, Vec2::new(w, h));
    }
    let (lo, hi) = (lo.max(Vec2::ZERO), hi.min(Vec2::new(w, h)));
    (lo.x < hi.x && lo.y < hi.y).then_some(([lo.x, lo.y, hi.x, hi.y], behind))
}

fn distance_to(b: Aabb, point: Vec3) -> f32 {
    (point.clamp(b.min, b.max) - point).length()
}

/// The box of a brush: its axial box, or the enclosing one for a turned brush.
fn bounds(world: &World, index: usize) -> Option<Aabb> {
    brush::bounds(world, index).or_else(|| world.brushes.get(index).and_then(Aabb::enclosing))
}

fn brush_view(
    world: &World,
    index: usize,
    distance: f32,
    (rect, partial): (Rect, bool),
) -> BrushView {
    let b = bounds(world, index).expect("a brush with a box");
    let sides = brush::sides(world, index)
        .unwrap_or_default()
        .into_iter()
        .map(|side| {
            let (face, repeat) = side.face.map_or((None, None), |(m, r)| (Some(m), Some(r)));
            SideView {
                side: command::side_name(side.facing),
                face: face.filter(|f| *f != side.material),
                material: side.material,
                repeat: repeat.map(tenth),
            }
        })
        .collect();
    BrushView {
        index,
        bounds: [tenths(b.min), tenths(b.max)],
        contents: world.brushes[index].contents,
        made_by: modkit_core::Provenance::of(&world.provenance, index).map(|p| p.path.clone()),
        distance: tenth(distance),
        rect: rect.map(f32::round),
        partial,
        sides,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hl2_map_edit::brush::{Sides, Texture};

    fn camera() -> Camera {
        Camera {
            origin: Vec3::new(-200., 32., 32.),
            forward: Vec3::X,
            right: -Vec3::Y,
            up: Vec3::Z,
            vertical_fov: 90f32.to_radians(),
            size: [800, 600],
        }
    }

    fn world() -> World {
        let mut world = World::default();
        let sides = Sides::all("m/a", Texture::default());
        let cube = |min: f32, max: f32| Aabb {
            min: Vec3::splat(min),
            max: Vec3::splat(max),
        };
        brush::add(&mut world, cube(0., 64.), &sides, brush::SOLID);
        // Hidden behind the first.
        let behind = Aabb {
            min: Vec3::new(100., 16., 16.),
            max: Vec3::new(120., 48., 48.),
        };
        brush::add(&mut world, behind, &sides, brush::SOLID);
        world
    }

    #[test]
    fn pixels_and_points_round_trip() {
        let camera = camera();
        for pixel in [
            Vec2::new(400., 300.),
            Vec2::new(10., 590.),
            Vec2::new(700., 40.),
        ] {
            let (origin, direction) = camera.ray(pixel);
            let back = camera.project(origin + direction * 300.).unwrap();
            assert!((back - pixel).length() < 1e-2, "{pixel} -> {back}");
        }
        assert!(camera.project(Vec3::new(-300., 0., 0.)).is_none());
    }

    fn dump_of(world: &World) -> Dump {
        dump(world, &camera(), Vec3::ZERO)
    }

    #[test]
    fn the_dump_lists_what_is_seen_and_the_crosshair() {
        let world = world();
        let dump = dump(&world, &camera(), Vec3::ZERO);
        let crosshair = dump.crosshair.as_ref().unwrap();
        assert_eq!((crosshair.brush, crosshair.side.as_str()), (0, "-x"));
        let brushes = &dump.brushes;
        assert_eq!(
            brushes.len(),
            1,
            "the hidden brush is left out: {brushes:?}"
        );
        let rect = brushes[0].rect;
        let x0 = rect[0];
        // The cube's near face spans y 0..64 seen from 200 units: 64 / 400 of the 800-unit width
        // either side of the centre (the frame is 4:3 at 90 degrees vertical).
        assert!((x0 - (400. - 32. / 200. * 300.)).abs() < 2., "{rect:?}");
        assert_eq!(brushes[0].sides[0].material, "m/a");
        // One brush per line; a face that shows the side's own material is not repeated.
        let text = dump.to_text();
        let line = text.lines().find(|l| l.contains("\"index\":0")).unwrap();
        assert!(
            line.trim_start().starts_with("{\"index\":0,\"bounds\""),
            "{line}"
        );
        assert!(!line.contains("\"face\"") && !line.ends_with(','), "{line}");
        assert!(
            serde_json::from_str::<serde_json::Value>(&text).is_ok(),
            "{text}"
        );
        let lines = pick(&world, &camera(), Vec2::new(400., 300.));
        assert!(lines[0].starts_with("brush 0 "), "{lines:?}");
        assert!(dump.crosshair.as_ref().unwrap().made_by.is_none());
        // A generator's label: the part's path, and the point in its frame.
        let mut world = world;
        world.provenance.push(modkit_core::Provenance {
            path: "b/g/hall/wall_min_x".into(),
            brushes: 0..1,
            frame: Some(modkit_core::Frame {
                origin: Vec3::new(0., 64., 0.),
                axes: [-Vec3::Y, Vec3::Z],
            }),
        });
        let lines = pick(&world, &camera(), Vec2::new(400., 300.));
        assert_eq!(
            lines[1],
            "  made by b/g/hall/wall_min_x, the point at [32, 32] in its frame"
        );
        assert_eq!(lines[0], "brush 0  64 wide, 64 high, 64 deep");
        // The numbers of a map file's wall: the generator's frame gives the same.
        let on = "  on its -x side: 32 right, 32 up from its bottom left corner";
        assert_eq!(lines[3], on);
        let crosshair = dump_of(&world).crosshair.unwrap();
        assert_eq!(crosshair.made_by.as_deref(), Some("b/g/hall/wall_min_x"));
        assert_eq!(crosshair.in_frame, Some([32., 32.]));
        assert!(pick(&world, &camera(), Vec2::new(5., 5.))[0].contains("no brush"));
    }

    /// The cost of the overlay per frame and of a dump per shot on an installed map (the station
    /// hallway the live checks use).
    #[test]
    #[ignore = "needs the owned installation"]
    fn owned_map_overlay_and_dump_cost() {
        use source_assets::{bsp::Bsp, install, vpk::Vfs};
        let install = install::discover().unwrap();
        let vfs = Vfs::mount_game(&install, "hl2").unwrap();
        let map = vfs.read("maps/d1_trainstation_02.bsp").unwrap().unwrap();
        let world = Bsp::parse(&map)
            .unwrap()
            .world("d1_trainstation_02")
            .unwrap();
        let (pitch, yaw) = (10f32.to_radians(), 30f32.to_radians());
        let forward = Vec3::new(
            yaw.cos() * pitch.cos(),
            yaw.sin() * pitch.cos(),
            -pitch.sin(),
        );
        let right = forward.cross(Vec3::Z).normalize();
        let camera = Camera {
            origin: Vec3::new(-3380., -900., 64.),
            forward,
            right,
            up: right.cross(forward),
            vertical_fov: 59.8f32.to_radians(),
            size: [1280, 720],
        };
        let time = |f: &dyn Fn() -> usize| {
            let start = std::time::Instant::now();
            let found = (0..20).map(|_| f()).last().unwrap();
            (start.elapsed().as_secs_f64() * 1000. / 20., found)
        };
        let centre = Vec2::new(640., 360.);
        let (ms, _) = time(&|| {
            brush::hit(
                &world,
                camera.ray(centre),
                command::LOOK_RANGE,
                brush::VISIBLE,
            )
            .map_or(0, |h| h.brush)
        });
        eprintln!("hit: {ms:.3} ms");
        let index = brush::hit(
            &world,
            camera.ray(centre),
            command::LOOK_RANGE,
            brush::VISIBLE,
        )
        .unwrap()
        .brush;
        let (ms, _) = time(&|| brush::sides(&world, index).map_or(0, |s| s.len()));
        eprintln!("sides: {ms:.3} ms, {} surfaces", world.surfaces.len());
        for mode in [1, 2] {
            let survey = std::cell::RefCell::new(Survey::default());
            let look = || {
                let mut survey = survey.borrow_mut();
                survey.look(&world, &camera, &|_| None, mode).0.len()
            };
            look();
            let (ms, found) = time(&look);
            eprintln!("debug_geometry {mode}: {ms:.3} ms, {found} outlines");
        }
        let (ms, found) = time(&|| dump(&world, &camera, Vec3::ZERO).brushes.len());
        eprintln!(
            "screenshot dump: {ms:.3} ms, {found} brushes, {} in the map",
            world.brushes.len()
        );
    }

    /// What a settled mode draws: mode 2 has swept the whole screen.
    fn look(world: &World, camera: &Camera, mode: u8) -> (Vec<Outline>, Option<Details>) {
        let mut survey = Survey::default();
        let pose = |id: usize| Some((Vec3::new(0., 100. * id as f32, 0.), glam::Quat::IDENTITY));
        (0..16).for_each(|_| drop(survey.look(world, camera, &pose, mode)));
        survey.look(world, camera, &pose, mode)
    }

    #[test]
    fn outlines_follow_the_mode_and_cut_at_the_camera() {
        let world = world();
        assert_eq!(look(&world, &camera(), 0), (Vec::new(), None));
        let (focus, details) = look(&world, &camera(), 1);
        assert_eq!(focus.len(), 1);
        assert!(focus[0].focus && focus[0].shape == Shape::Brush(0));
        assert_eq!(focus[0].segments.len(), 12, "a box has 12 edges");
        let lines = details.unwrap().lines;
        assert!(lines[0].starts_with("brush 0 "), "{lines:?}");
        // Looking past the front cube, mode 2 outlines it and the one behind, which mode 1
        // would not: neither is under the crosshair.
        let aside = Camera {
            origin: Vec3::new(-200., 200., 32.),
            forward: Vec3::new(0.95, -0.3, 0.).normalize(),
            right: Vec3::new(-0.3, -0.95, 0.).normalize(),
            ..camera()
        };
        assert!(look(&world, &aside, 1).0.is_empty());
        let seen = look(&world, &aside, 2).0;
        let shapes: Vec<Shape> = seen.iter().map(|o| o.shape).collect();
        assert_eq!(shapes, [Shape::Brush(0), Shape::Brush(1)]);
        assert!(seen.iter().all(|o| !o.focus && o.label.is_some()));
        // Standing inside the cube: its edges are cut at the camera, the front ones kept.
        let inside = Camera {
            origin: Vec3::new(-0.5, 32., 32.),
            ..camera()
        };
        let cut = look(&world, &inside, 1).0;
        assert!(cut[0].segments.iter().flatten().all(|p| p.is_finite()));
    }

    /// Props count where their mesh is, and stand in front of brushes as they do on the screen.
    #[test]
    fn a_prop_under_the_crosshair_is_the_focus() {
        let mut world = world();
        // Half of a 16-unit square facing -x: one of its two triangles.
        let rect = hl2_map_edit::geometry::Rect {
            min: Vec2::ZERO,
            max: Vec2::splat(16.),
        };
        let facing = hl2_map_edit::geometry::Facing { axis: 0, sign: -1. };
        let mut mesh = hl2_map_edit::geometry::quad("m/b", facing, 0., rect, 1.);
        mesh.indices.truncate(3);
        world
            .model_assets
            .insert("models/a.mdl#0".into(), vec![mesh]);
        let at = |y: f32, z: f32| modkit_core::ModelInstance {
            background: false,
            model: "models/a.mdl".into(),
            origin: Vec3::new(-50., y, z),
            angles: Vec3::ZERO,
            skin: 0,
            body: 0,
            scale: 1.,
            kind: "static_prop".into(),
            solid: true,
            solid_mode: None,
            entity: None,
            look: String::new(),
        };
        // The crosshair meets its box at [3, 11] or [13, 5] of the square: a triangle holds one.
        let places = [(29., 21.), (19., 27.)].map(|(y, z)| {
            world.model_instances = vec![at(y, z)];
            let found = look(&world, &camera(), 1).1.unwrap().shape;
            (matches!(found, Shape::Prop(_)), at(y, z))
        });
        assert_ne!(places[0].0, places[1].0);
        let (_, on) = places.into_iter().find(|p| p.0).unwrap();
        let origin = on.origin;
        world.model_instances = vec![on];
        let (seen, details) = look(&world, &camera(), 2);
        assert_eq!((seen[0].shape, seen[0].focus), (Shape::Prop(0), true));
        assert_eq!(seen[0].segments.len(), 12);
        assert!(seen[1..].iter().any(|o| o.shape == Shape::Brush(0)));
        let lines = details.unwrap().lines;
        assert_eq!(lines[0], "static prop 0 models/a.mdl");
        let origin = format!("origin {} {} {}", origin.x, origin.y, origin.z);
        assert!(lines.contains(&origin), "{lines:?}");
    }

    /// An NPC shows its collider and its hitboxes, and names the one a shot would meet.
    #[test]
    fn an_npc_under_the_crosshair_shows_its_collider_and_hitboxes() {
        use hl2_simulation::physics::hitboxes::{NpcBoxes, NpcHitbox};
        let mut world = world();
        world.entities = vec![modkit_core::Entity {
            properties: vec![("classname".into(), "npc_citizen".into())],
        }];
        let head = NpcHitbox {
            center: Vec3::new(-50., 32., 32.),
            rotation: glam::Quat::from_rotation_z(0.5),
            half: Vec3::splat(4.),
            bone: 2,
            hitgroup: 1,
        };
        let npc = NpcBoxes {
            entity: 0,
            mins: Vec3::new(-63., 19., -20.),
            maxs: Vec3::new(-37., 45., 52.),
            hitboxes: vec![head],
        };
        let mut survey = Survey::default();
        let pose = |_: usize| Some((Vec3::new(-50., 32., -20.), glam::Quat::IDENTITY));
        survey.set_npcs(vec![npc.clone()]);
        let (seen, details) = survey.look(&world, &camera(), &pose, 1);
        assert_eq!((seen[0].shape, seen[0].focus), (Shape::Npc(0), true));
        assert_eq!((seen[0].segments.len(), seen[0].hitboxes.len()), (12, 12));
        let lines = details.unwrap().lines;
        assert_eq!(lines[0], "entity 0 npc_citizen");
        assert!(lines.contains(&"collider 26 x 26 x 72".to_owned()));
        assert_eq!(lines.last().unwrap(), "hitbox head on 2");
        // Gone, it leaves the brush behind it.
        survey.set_npcs(Vec::new());
        let (seen, _) = survey.look(&world, &camera(), &pose, 1);
        assert_eq!(seen[0].shape, Shape::Brush(0));
        assert!(seen[0].hitboxes.is_empty());
    }
}
