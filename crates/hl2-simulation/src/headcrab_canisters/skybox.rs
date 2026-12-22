//! The canister's miniature-skybox flight segment (SDK `InitInSkybox` /
//! `HeadcrabCanisterSkyboxThink`): launch-course selection at fire time, the
//! parametric pose across the skybox/world boundary, and the per-tick segment
//! handling (miniature flight, conversion, skybox-only end).
use super::{trace_end, Canister, Course, HeadcrabCanisters, SF_LAND_AT_INITIAL_POSITION};
use crate::entities::{named, number, Scene};
use glam::{Quat, Vec3};
use modkit_core::World;

/// One launch's courses: the world segment, the impact point, and the
/// miniature-skybox segment when the flight starts in the 3D sky.
pub(super) struct LaunchCourses {
    pub(super) course: Option<Course>,
    pub(super) impact: Vec3,
    pub(super) skybox: Option<SkyboxSegment>,
}

/// The miniature-skybox segment of a flight (SDK InitInSkybox).
pub(super) struct SkyboxSegment {
    pub(super) course: Course,
    pub(super) enter: f32,
    pub(super) only: bool,
}

impl HeadcrabCanisters {
    /// The launch courses for `fire_canister`. None means the launch already
    /// failed (missing LaunchPosition entity, diagnostic recorded by the caller).
    pub(super) fn launch_courses(
        &mut self,
        world: &World,
        scene: &mut Scene,
        id: usize,
        origin: Vec3,
        forward: Vec3,
    ) -> Option<LaunchCourses> {
        let canister = &self.canisters[&id];
        let (flight_time, flight_speed, flags) =
            (canister.flight_time, canister.flight_speed, canister.flags);
        let entity = &world.entities[id];
        let launch_height = number(entity, "StartingHeight", 0.);
        let launch_name = entity
            .get("LaunchPositionName")
            .map(str::trim)
            .filter(|n| !n.is_empty());
        let sky = |entry: Vec3, impact: Vec3| {
            world.background_camera.as_ref().and_then(|bg| {
                skybox_init(SkyboxInit {
                    entry,
                    impact,
                    direction: -forward,
                    flight_time,
                    flight_speed,
                    launch_height,
                    sky_origin: bg.origin,
                    sky_scale: bg.scale,
                })
            })
        };
        if let Some(name) = launch_name {
            let launch_id = named(world, name)?;
            let start = scene.states[launch_id].origin;
            return Some(LaunchCourses {
                course: Some(super::parabola_course(start, origin, -forward, flight_time)),
                impact: origin,
                skybox: None,
            });
        }
        if world.background_entities.contains(&id) {
            // Skybox-only (SDK DetectInSkybox): the whole flight is the
            // miniature parabola to the authored origin, then a refire loop.
            let authored = entity.origin();
            return Some(match sky(authored, authored) {
                Some((course, enter)) => LaunchCourses {
                    course: None,
                    impact: authored,
                    skybox: Some(SkyboxSegment {
                        course,
                        enter,
                        only: true,
                    }),
                },
                None => LaunchCourses {
                    course: Some(Course::Straight {
                        start: authored,
                        direction: -forward,
                    }),
                    impact: authored,
                    skybox: None,
                },
            });
        }
        let impact = if flags & SF_LAND_AT_INITIAL_POSITION != 0 {
            origin
        } else {
            trace_end(world, origin, -forward * 10000.)
        };
        let entry = trace_end(world, origin + forward * 100., forward * 9900.);
        Some(match sky(entry, impact) {
            Some((course, enter)) => LaunchCourses {
                course: Some(Course::Straight {
                    start: entry,
                    direction: -forward,
                }),
                impact,
                skybox: Some(SkyboxSegment {
                    course,
                    enter,
                    only: false,
                }),
            },
            None => {
                let delta = (entry - impact).normalize_or_zero();
                LaunchCourses {
                    course: Some(Course::Straight {
                        start: impact + delta * (flight_time * flight_speed),
                        direction: -forward,
                    }),
                    impact,
                    skybox: None,
                }
            }
        })
    }

    /// The SDK parametric position/rotation at flight time `t` (spin about local X).
    /// With a skybox segment, `t` before entry flies the miniature parabola and
    /// the remainder flies the world course from the entry point.
    pub(super) fn flight_pose(canister: &Canister, t: f32) -> (Vec3, Quat) {
        let t = t.min(canister.flight_time);
        let position = if let Some(sky) = &canister.skybox_course {
            if canister.skybox_only {
                Self::course_position(canister, Some(sky), t.min(canister.enter_world_time))
            } else if t < canister.enter_world_time {
                Self::course_position(canister, Some(sky), t)
            } else {
                Self::course_position(
                    canister,
                    canister.course.as_ref(),
                    t - canister.enter_world_time,
                )
            }
        } else {
            Self::course_position(canister, canister.course.as_ref(), t)
        };
        let spin = Quat::from_axis_angle(Vec3::X, (t * super::ROTATION_SPEED).to_radians());
        (position, canister.start_rotation * spin)
    }

    fn course_position(canister: &Canister, course: Option<&Course>, t: f32) -> Vec3 {
        match course {
            Some(Course::Straight { start, direction }) => {
                *start + *direction * canister.flight_speed * t
            }
            Some(Course::Parabola {
                start,
                horiz_dir,
                horiz_speed,
                initial_z_speed,
                z_accel,
            }) => {
                let mut p = *start + *horiz_dir * horiz_speed * t;
                p.z += initial_z_speed * t + 0.5 * z_accel * t * t;
                p
            }
            None => Vec3::ZERO,
        }
    }

    /// Per-tick skybox-segment handling while Flying. True when the tick is
    /// fully handled (miniature flight or skybox-only end); false when the
    /// world segment should proceed this tick (converting first if needed).
    pub(super) fn tick_skybox_segment(
        &mut self,
        scene: &mut Scene,
        id: usize,
        canister: &Canister,
        t: f32,
    ) -> bool {
        if canister.skybox_course.is_some() && t < canister.enter_world_time {
            // Still in the miniature sky: no strikes, no impact checks.
            let (position, rotation) = Self::flight_pose(canister, t);
            scene.states[id].origin = position;
            scene.states[id].rotation = rotation;
            return true;
        }
        if canister.skybox_only {
            self.finish_skybox_only(scene, id, canister, t);
            return true;
        }
        if canister.skybox_course.is_some() && !canister.converted {
            // HeadcrabCanisterSkyboxThink: leave the skybox, take the world model.
            // The strike sweep restarts at the entry point (not the miniature start).
            let entry = match &canister.course {
                Some(Course::Straight { start, .. }) => *start,
                _ => canister.impact,
            };
            let live = self.canisters.get_mut(&id).unwrap();
            live.converted = true;
            live.in_skybox = false;
            live.last_strike_pos = entry;
            live.last_strike_at = scene.time;
            scene
                .model_swaps
                .insert(id, source_assets::models::CANISTER_MODEL.into());
            self.diagnostics.skybox_conversions += 1;
        }
        false
    }
}

/// SDK InitInSkybox inputs (world entry/impact/direction, the flight keyvalues,
/// and the sky camera's miniature transform).
struct SkyboxInit {
    entry: Vec3,
    impact: Vec3,
    direction: Vec3,
    flight_time: f32,
    flight_speed: f32,
    launch_height: f32,
    sky_origin: Vec3,
    sky_scale: f32,
}

/// SDK InitInSkybox: the miniature-space parabola from the mapped entry point,
/// ending at the world entry point after `enter` seconds. Returns None when the
/// flight fits inside FlightTime (the SDK falls back to InitInWorld). All
/// positions in the returned course are miniature-skybox coordinates.
fn skybox_init(init: SkyboxInit) -> Option<(Course, f32)> {
    let SkyboxInit {
        entry,
        impact,
        direction,
        flight_time,
        flight_speed,
        launch_height,
        sky_origin,
        sky_scale,
    } = init;
    let parabola_dir = Vec3::new(direction.x, direction.y, 0.);
    let fl_length = parabola_dir.length();
    let horiz_dir = parabola_dir.normalize_or_zero();
    let horiz_speed = fl_length * flight_speed;
    if horiz_speed <= 0. {
        return None;
    }
    let total_distance =
        flight_time * horiz_speed - (entry.truncate() - impact.truncate()).length();
    if total_distance <= 0. {
        return None;
    }
    let enter = total_distance / horiz_speed;
    let scaled_speed = horiz_speed / sky_scale;
    let mut start = sky_origin + entry / sky_scale - horiz_dir * scaled_speed * enter;
    let launch_height = launch_height / sky_scale;
    let final_z_speed = direction.z * flight_speed / sky_scale;
    start.z += launch_height;
    let z_accel = 2. * (launch_height + final_z_speed * enter) / (enter * enter);
    let initial_z_speed = final_z_speed - z_accel * enter;
    Some((
        Course::Parabola {
            start,
            horiz_dir,
            horiz_speed: scaled_speed,
            initial_z_speed,
            z_accel,
        },
        enter,
    ))
}
