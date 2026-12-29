//! What the local player's view follows: SDK `CTriggerCamera` (`point_viewcontrol`) and
//! `CEnvZoom` (`env_zoom`). Every menu background level enables a `point_viewcontrol` from a
//! `logic_auto` and the Half-Life 2 ones lock the field of view with an `env_zoom`.
use glam::{Quat, Vec3};
use modkit_core::World;

/// `SF_CAMERA_PLAYER_POSITION`: start at the player's eye (moves; not implemented).
const START_AT_PLAYER: u32 = 1;
/// `SF_CAMERA_PLAYER_TARGET`: look at the player instead of `target`.
const TARGET_PLAYER: u32 = 2;
/// `SF_CAMERA_PLAYER_TAKECONTROL`: the player is frozen (`EnableControl(FALSE)`).
const TAKE_CONTROL: u32 = 4;
/// `SF_CAMERA_PLAYER_INFINITE_WAIT`: never return to the player after `wait` seconds.
const INFINITE_WAIT: u32 = 8;
/// `SF_CAMERA_PLAYER_SNAP_TO`: the first FollowTarget think snaps to the goal angles.
const SNAP_TO: u32 = 16;

/// A following camera's own angles between FollowTarget thinks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    camera: usize,
    enabled: f64,
    time: f64,
    pitch: f32,
    yaw: f32,
}

/// The view of an enabled camera, in Source units and degrees (pitch positive looks down,
/// roll positive leans right).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    pub origin: Vec3,
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    /// The player takes no input while this camera is active.
    pub freeze_player: bool,
}

/// `env_zoom` `Zoom`: CBasePlayer::SetFOV(this, FOV, Rate) on the player's field of view,
/// from the current one (FOV 0: back to the default).
pub type Zoom = crate::weapon_crossbow::FovRamp;

#[derive(Clone, Debug, Default)]
pub struct ViewControl {
    /// The enabled `point_viewcontrol` and when it was enabled.
    camera: Option<(usize, f64)>,
    /// Every camera that had the view (SDK `m_hPlayer` is set for good).
    used: std::collections::BTreeSet<usize>,
    pub zoom: Option<Zoom>,
}

/// Whether a camera gets anywhere on its `moveto` path. It goes as fast as its own `speed` or that
/// of the last corner with one; d1_trainstation_01's viewcontrol_final has a path and neither.
fn travels(world: &World, camera: &modkit_core::Entity) -> bool {
    let fast = |e: &modkit_core::Entity| {
        let speed = e.get("speed").and_then(|v| v.trim().parse::<f32>().ok());
        speed.is_some_and(|v| v != 0.)
    };
    let corner = |e: &modkit_core::Entity, key| {
        let name = e.get(key).filter(|name| !name.is_empty())?;
        world.entities.iter().find(|e| e.is_named(name))
    };
    // A path may lead back to its start.
    std::iter::successors(corner(camera, "moveto"), |&at| corner(at, "target"))
        .take(world.entities.len())
        .any(|at| fast(camera) || fast(at))
}

/// An entity's `angles` keyvalue as (pitch, yaw).
fn own_angles(e: &modkit_core::Entity) -> (f32, f32) {
    let angles: Vec<f32> = e
        .get("angles")
        .unwrap_or("0 0 0")
        .split_whitespace()
        .filter_map(|v| v.parse().ok())
        .collect();
    (
        angles.first().copied().unwrap_or(0.),
        angles.get(1).copied().unwrap_or(0.),
    )
}

fn flags(world: &World, id: usize) -> u32 {
    world.entities[id]
        .get("spawnflags")
        .and_then(|f| f.trim().parse().ok())
        .unwrap_or(0)
}

/// SDK `VectorAngles`: (pitch, yaw) in degrees looking along `direction`.
pub fn angles_toward(direction: Vec3) -> (f32, f32) {
    let yaw = direction.y.atan2(direction.x).to_degrees();
    let pitch = (-direction.z)
        .atan2(direction.truncate().length())
        .to_degrees();
    (pitch, yaw)
}

impl ViewControl {
    /// `Enable`: this camera takes the view. Returns the camera it replaced, which fires
    /// `OnEndFollow` (SDK: the previous view control is disabled first).
    pub fn enable(&mut self, id: usize, time: f64) -> Option<usize> {
        let previous = self.camera.map(|(c, _)| c).filter(|&c| c != id);
        self.camera = Some((id, time));
        self.used.insert(id);
        previous
    }

    /// `Disable`: the player gets his view back, also from another camera that took it after
    /// this one (Episode One's intro ends so). Returns whether `id` ever had the view; one that
    /// did fires `OnEndFollow`.
    pub fn disable(&mut self, id: usize) -> bool {
        let used = self.used.contains(&id);
        if used {
            self.camera = None;
        }
        used
    }

    pub fn active(&self) -> Option<usize> {
        self.camera.map(|(c, _)| c)
    }

    /// Unsupported keys of a camera being enabled, for the diagnostics.
    pub fn unsupported(world: &World, id: usize) -> Vec<&'static str> {
        let e = &world.entities[id];
        let mut unsupported = Vec::new();
        if travels(world, e) {
            unsupported.push("Enable:moveto");
        }
        if e.get("interpolatepositiontoplayer")
            .is_some_and(|v| v.trim() == "1")
        {
            unsupported.push("Enable:interpolatepositiontoplayer");
        }
        if flags(world, id) & START_AT_PLAYER != 0 {
            unsupported.push("Enable:start-at-player");
        }
        unsupported
    }

    /// The camera to return to the player from: without `INFINITE_WAIT`, a camera that
    /// follows a target gives the view back after `wait` seconds (SDK `FollowTarget`).
    pub fn expired(&self, world: &World, time: f64) -> Option<usize> {
        let (id, enabled) = self.camera?;
        let e = &world.entities[id];
        let follows =
            flags(world, id) & TARGET_PLAYER != 0 || e.get("target").is_some_and(|t| !t.is_empty());
        let wait = e
            .get("wait")
            .and_then(|w| w.trim().parse::<f64>().ok())
            .unwrap_or(0.);
        (follows && flags(world, id) & INFINITE_WAIT == 0 && time >= enabled + wait).then_some(id)
    }

    /// The active camera's view: its position, looking at its `target` (or the player with
    /// `SF_CAMERA_PLAYER_TARGET`), at the target's `targetattachment` when it names one,
    /// else along its own current angles. `pose_of` gives an entity's current position and
    /// rotation (so parented cameras and targets move and turn: Lost Coast's intro camera is
    /// on the eyes of a model that gets up); `attachment_of` an entity's animated attachment.
    /// These are the goal angles; `follow` turns a following camera toward them.
    pub fn view(
        &self,
        world: &World,
        pose_of: impl Fn(usize) -> Option<(Vec3, Quat)>,
        attachment_of: impl Fn(usize, &str) -> Option<Vec3>,
        player_eye: Vec3,
    ) -> Option<View> {
        let (id, _) = self.camera?;
        let (origin, rotation) = pose_of(id)?;
        let e = &world.entities[id];
        let flags = flags(world, id);
        let target = if flags & TARGET_PLAYER != 0 {
            Some(player_eye)
        } else {
            e.get("target")
                .filter(|t| !t.is_empty())
                .and_then(|name| {
                    world.entities.iter().position(|t| {
                        t.get("targetname")
                            .is_some_and(|n| n.eq_ignore_ascii_case(name))
                    })
                })
                .and_then(|target| {
                    e.get("targetattachment")
                        .filter(|a| !a.is_empty())
                        .and_then(|a| attachment_of(target, a))
                        .or_else(|| pose_of(target).map(|(origin, _)| origin))
                })
        };
        let (pitch, yaw, roll) = match target {
            Some(target) => {
                let (pitch, yaw) = angles_toward(target - origin);
                (pitch, yaw, 0.)
            }
            // Without a target FollowTarget never runs: the view has the camera's GetAbsAngles.
            None => crate::projectiles::quat_angles(rotation).into(),
        };
        Some(View {
            origin,
            pitch,
            yaw,
            roll,
            freeze_player: flags & TAKE_CONTROL != 0,
        })
    }

    /// CTriggerCamera::FollowTarget for a camera with a target: the first think after Enable
    /// snaps to the goal with SF_CAMERA_PLAYER_SNAP_TO (else the camera starts from its own
    /// angles); every later think sets the angular velocity to the angle left x 40 x
    /// frametime, which that frame's movement applies. `turn` keeps the camera's angles;
    /// `time` is the scene time of this think.
    pub fn follow(&self, world: &World, turn: &mut Option<Turn>, goal: View, time: f64) -> View {
        let Some((id, enabled)) = self.camera else {
            *turn = None;
            return goal;
        };
        let e = &world.entities[id];
        let flags = flags(world, id);
        if flags & TARGET_PLAYER == 0 && e.get("target").is_none_or(|t| t.is_empty()) {
            *turn = None;
            return goal;
        }
        let current = match turn {
            Some(t) if t.camera == id && t.enabled == enabled => t,
            _ => {
                let (pitch, yaw) = if flags & SNAP_TO != 0 {
                    (goal.pitch, goal.yaw)
                } else {
                    own_angles(e)
                };
                turn.insert(Turn {
                    camera: id,
                    enabled,
                    time,
                    pitch,
                    yaw,
                })
            }
        };
        let dt = (time - current.time).clamp(0., 0.1) as f32;
        current.time = time;
        let left = |goal: f32, now: f32| (goal - now + 180.).rem_euclid(360.) - 180.;
        current.pitch += left(goal.pitch, current.pitch) * 40. * dt * dt;
        current.yaw += left(goal.yaw, current.yaw) * 40. * dt * dt;
        View {
            pitch: current.pitch,
            yaw: current.yaw,
            ..goal
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::Entity;

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        }
    }

    #[test]
    fn a_camera_leaves_its_place_only_with_a_path_and_a_speed() {
        let camera = |path, speed| {
            let class = ("classname", "point_viewcontrol");
            entity(&[class, ("moveto", path), ("speed", speed)])
        };
        let corner = |name, target, speed| {
            let class = ("classname", "path_corner");
            let name = ("targetname", name);
            entity(&[class, name, ("target", target), ("speed", speed)])
        };
        let world = World {
            entities: vec![
                corner("still", "round", "0"),
                corner("round", "still", ""),
                corner("slow", "fast", "0"),
                corner("fast", "", "30"),
            ],
            ..Default::default()
        };
        for (path, speed, goes) in [
            ("still", "0", false),
            ("still", "20", true),
            ("slow", "0", true),
            ("", "20", false),
            ("nowhere", "20", false),
        ] {
            assert_eq!(travels(&world, &camera(path, speed)), goes, "{path}");
        }
    }

    #[test]
    fn cameras_look_at_their_target_or_along_their_angles() {
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "point_viewcontrol"),
                    ("target", "view_target"),
                    ("spawnflags", "28"),
                    ("wait", "100"),
                ]),
                entity(&[("classname", "info_target"), ("targetname", "view_target")]),
                entity(&[
                    ("classname", "point_viewcontrol"),
                    ("angles", "-10 295 0"),
                    ("spawnflags", "28"),
                ]),
            ],
            ..Default::default()
        };
        let origins = [
            Vec3::ZERO,
            Vec3::new(100., 100., -141.42136),
            Vec3::new(1., 2., 3.),
        ];
        // The last camera has turned from its `angles`: it hangs on an attachment that leans.
        let turned = crate::physics::angles(Vec3::new(-20., 60., 35.));
        let pose_of = |id: usize| {
            let rotation = if id == 2 { turned } else { Quat::IDENTITY };
            origins.get(id).map(|&origin| (origin, rotation))
        };
        let mut control = ViewControl::default();
        assert_eq!(control.view(&world, pose_of, |_, _| None, Vec3::ZERO), None);

        assert_eq!(control.enable(0, 1.), None);
        let view = control
            .view(&world, pose_of, |_, _| None, Vec3::ZERO)
            .unwrap();
        assert!(
            (view.yaw - 45.).abs() < 1e-3 && (view.pitch - 45.).abs() < 1e-3,
            "{view:?}"
        );
        assert!(view.freeze_player);
        // Infinite hold: never returns to the player.
        assert_eq!(control.expired(&world, 1000.), None);

        assert_eq!(control.enable(2, 2.), Some(0));
        let view = control
            .view(&world, pose_of, |_, _| None, Vec3::ZERO)
            .unwrap();
        assert_eq!(view.origin, origins[2]);
        let angles = Vec3::new(view.pitch, view.yaw, view.roll);
        assert!(
            angles.distance(Vec3::new(-20., 60., 35.)) < 1e-3,
            "{view:?}"
        );
        assert!(!control.disable(1), "never had the view");
        assert!(control.disable(2));
        assert_eq!(control.active(), None);
        // Episode One's intro ends with Disable to a camera that another one took over from.
        control.enable(0, 3.);
        control.enable(2, 4.);
        assert!(control.disable(0));
        assert_eq!(control.active(), None);
    }

    #[test]
    fn cameras_with_a_finite_wait_return_and_zoom_blends_over_its_rate() {
        let world = World {
            entities: vec![
                entity(&[
                    ("classname", "point_viewcontrol"),
                    ("target", "t"),
                    ("wait", "3"),
                ]),
                entity(&[("classname", "info_target"), ("targetname", "t")]),
            ],
            ..Default::default()
        };
        let mut control = ViewControl::default();
        control.enable(0, 10.);
        assert_eq!(control.expired(&world, 12.9), None);
        assert_eq!(control.expired(&world, 13.), Some(0));
        let view = control
            .view(
                &world,
                |_| Some(Default::default()),
                |_, _| None,
                Vec3::ZERO,
            )
            .unwrap();
        assert!(!view.freeze_player);

        // env_zoom: an instant zoom, then eased ramps from the current FOV (SimpleSpline);
        // FOV 0 returns to the default (d1_trainstation_01's zoom_final).
        let mut zoom = Zoom::default();
        zoom.set(75, 0., 0.);
        assert_eq!(zoom.get(0.), 75.);
        zoom.set(50, 2., 1.);
        assert_eq!(zoom.get(2.), 62.5);
        assert_eq!(zoom.get(9.), 50.);
        zoom.default_fov = 90.;
        zoom.set(0, 14., 10.);
        assert_eq!(zoom.get(17.), 70.);
        assert_eq!(zoom.get(30.), 90.);
        // The intro's snap to 1 draws at HL2's minimum 5; a ramp from 1 starts from 1.
        zoom.set(1, 0.1, 40.);
        assert_eq!(zoom.get(41.), 5.);
        zoom.set(40, 12., 41.);
        assert_eq!(zoom.start, 1);
        assert_eq!(zoom.get(47.), 20.5);
    }

    #[test]
    fn following_cameras_snap_once_then_ease_toward_the_goal() {
        let camera = |flags: &str| {
            entity(&[
                ("classname", "point_viewcontrol"),
                ("target", "gman"),
                ("spawnflags", flags),
                ("angles", "0 90 0"),
            ])
        };
        let world = World {
            entities: vec![camera("28"), camera("12")],
            ..Default::default()
        };
        let goal = |yaw: f32| View {
            yaw,
            freeze_player: true,
            ..Default::default()
        };
        let mut control = ViewControl::default();
        control.enable(0, 1.);
        let mut turn = None;
        // SF_CAMERA_PLAYER_SNAP_TO: the first think takes the goal.
        assert_eq!(control.follow(&world, &mut turn, goal(30.), 1.).yaw, 30.);
        // Then 40 x frametime of the angle left per second, for one 15 ms frame.
        let eased = control.follow(&world, &mut turn, goal(40.), 1.015).yaw;
        assert!(
            (eased - (30. + 10. * 40. * 0.015 * 0.015)).abs() < 1e-4,
            "{eased}"
        );
        // Across 360: the short way round.
        let mut turn = None;
        control.follow(&world, &mut turn, goal(350.), 2.);
        assert!(control.follow(&world, &mut turn, goal(10.), 2.015).yaw > 350.);
        // Without SNAP_TO the camera starts from its own angles.
        control.enable(1, 3.);
        assert_eq!(control.follow(&world, &mut turn, goal(30.), 3.).yaw, 90.);
    }
}
