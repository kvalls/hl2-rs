//! Player aim assist (SDK `CBasePlayer::GetAutoaimVector` / `AutoaimDeflection`,
//! player.cpp): on Easy and Normal, bullet fire bends toward the best-scoring
//! hostile NPC near the view line. The score is the autoaim center's
//! perpendicular distance to the view line against the target disc
//! (`GetAutoaimScore`: radius 24, ours scaled by the weapon), gated by range
//! (`autoaim_max_dist` 2160, 2D), the weapon's max deflection (cosine 0.99),
//! and a clear bullet trace to the center. The shot takes 90% of the winning
//! deflection, clamped to pitch ±25° / yaw ±12° (`GetAutoaimVector`).
//!
//! Recorded simplifications vs the SDK: the host direction carries no punch
//! angle (camera-only kick), so punch is 0 here; the `FL_FLY` deflection-gate
//! exemption and water boundary are not modeled.
use crate::{ai_hull, entities::Scene, gameplay::npc_health, physics::Physics};
use glam::Vec3;
use modkit_core::World;

/// `autoaim_max_dist` (player.cpp): 2160 units, measured in 2D.
const MAX_DIST_2D: f32 = 2160.;
/// `CBaseEntity::GetAutoAimRadius` on PC (48 on console).
const TARGET_RADIUS: f32 = 24.;
/// `CBaseCombatWeapon::GetMaxAutoAimDeflection` default (cosine).
const MAX_DEFLECTION_COS: f32 = 0.99;
/// Per-weapon score radius scale (`WeaponAutoAimScale`); only the .357 differs.
fn weapon_scale(weapon_class: &str) -> f32 {
    if weapon_class == "weapon_357" {
        0.6
    } else {
        1.0
    }
}

/// Resolve input only after the inventory accepts an attack. Tests and scripted
/// callers can pass a plain direction without constructing an AI runtime.
pub struct PlayerAim<'a> {
    pub direction: Vec3,
    pub ai: Option<&'a crate::ai::runtime::AiRuntime>,
}

impl From<Vec3> for PlayerAim<'_> {
    fn from(direction: Vec3) -> Self {
        Self {
            direction,
            ai: None,
        }
    }
}

impl PlayerAim<'_> {
    pub(crate) fn resolve(
        self,
        world: &World,
        scene: &Scene,
        physics: &Physics,
        eye: Vec3,
        active: &str,
    ) -> Vec3 {
        let Some(ai) = self.ai else {
            return self.direction;
        };
        if !matches!(
            active,
            "weapon_pistol"
                | "weapon_smg1"
                | "weapon_ar2"
                | "weapon_shotgun"
                | "weapon_357"
                | "weapon_rpg"
        ) {
            return self.direction;
        }
        let precriminal = scene.globals.is_on("gordon_precriminal");
        autoaim_direction(world, scene, physics, eye, self.direction, active, &|id| {
            ai.npc_disposition(world, id, crate::ai::metropolice::PLAYER, precriminal)
                == crate::ai::relationships::Disposition::HT
        })
    }
}

/// The shot direction with aim assist applied, or `direction` unchanged.
/// `hostile` reports whether an NPC id hates the player (the host's
/// `AiRuntime::npc_disposition` vs the player, ai_relationship included).
pub fn autoaim_direction(
    world: &World,
    scene: &Scene,
    physics: &Physics,
    eye: Vec3,
    direction: Vec3,
    weapon_class: &str,
    hostile: &dyn Fn(usize) -> bool,
) -> Vec3 {
    // ShouldAutoaim: PC autoaims on Easy and Medium only.
    if scene.skill.level >= 3 {
        return direction;
    }
    let forward = direction.normalize_or_zero();
    if forward == Vec3::ZERO {
        return direction;
    }
    let eligible = |id: usize| {
        scene
            .states
            .get(id)
            .is_some_and(|s| s.collides() && !s.ai_sleeping)
            && world.entities.get(id).is_some_and(|entity| {
                entity.class().starts_with("npc_")
                    && npc_health(scene, entity, id) > 0.
                    && hostile(id)
            })
    };
    // The natural line of sight takes priority over a higher-scoring neighbor.
    if physics
        .bullet_ray(eye, forward, crate::gameplay::MAX_TRACE_LENGTH, &[])
        .is_some_and(|hit| eligible(hit.entity))
    {
        return direction;
    }
    let radius = TARGET_RADIUS * weapon_scale(weapon_class);
    let radius_sqr = radius * radius;
    let mut best: Option<(f32, Vec3)> = None;
    for (id, entity) in world.entities.iter().enumerate() {
        let class = entity.class();
        if !class.starts_with("npc_") || !eligible(id) {
            continue;
        }
        let origin = scene.states[id].origin;
        let center_height = ai_hull::center_height(class);
        let world_center = origin + Vec3::Z * center_height;
        // BodyTarget(false): halfway from the world center lowered a quarter
        // toward the origin up to the eye.
        let aim_center =
            origin + Vec3::Z * ((center_height * 0.75 + ai_hull::eye_height(class)) * 0.5);
        let to_center = world_center - eye;
        if to_center.truncate().length() > MAX_DIST_2D {
            continue;
        }
        let dir = to_center.normalize_or_zero();
        if dir == Vec3::ZERO || dir.dot(forward) < MAX_DEFLECTION_COS {
            continue;
        }
        // GetAutoaimScore: perpendicular distance from the autoaim center to
        // the view ray (the SDK segment runs 8192 units out).
        let along = ((aim_center - eye).dot(forward)).clamp(0., 8192.);
        let perp_sqr = (aim_center - (eye + forward * along)).length_squared();
        if perp_sqr >= radius_sqr {
            continue;
        }
        let score = 1. - perp_sqr / radius_sqr;
        if best.is_some_and(|(best_score, _)| score <= best_score) {
            continue;
        }
        // Clear line to the center (the SDK's MASK_SHOT trace).
        let blocked = physics
            .bullet_ray(eye, dir, to_center.length(), &[])
            .is_some_and(|hit| hit.entity != id);
        if blocked {
            continue;
        }
        best = Some((score, world_center));
    }
    let Some((_, target_center)) = best else {
        return direction;
    };
    deflected(forward, target_center - eye)
}

fn deflected(forward: Vec3, to_target: Vec3) -> Vec3 {
    let to_target = to_target.normalize_or_zero();
    let (eye_yaw, eye_pitch) = (forward.y.atan2(forward.x), forward.z.clamp(-1., 1.).asin());
    let (target_yaw, target_pitch) = (
        to_target.y.atan2(to_target.x),
        to_target.z.clamp(-1., 1.).asin(),
    );
    let wrap = |angle: f32| {
        (angle + std::f32::consts::PI).rem_euclid(2. * std::f32::consts::PI) - std::f32::consts::PI
    };
    let pitch =
        eye_pitch + (target_pitch - eye_pitch).clamp(-25f32.to_radians(), 25f32.to_radians()) * 0.9;
    let yaw =
        eye_yaw + wrap(target_yaw - eye_yaw).clamp(-12f32.to_radians(), 12f32.to_radians()) * 0.9;
    let (sp, cp) = pitch.sin_cos();
    let (sy, cy) = yaw.sin_cos();
    Vec3::new(cp * cy, cp * sy, sp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::{Brush, Entity, Plane};

    fn solid_box(min: Vec3, max: Vec3) -> Brush {
        Brush {
            contents: 1,
            planes: vec![
                Plane {
                    normal: Vec3::X,
                    distance: max.x,
                },
                Plane {
                    normal: -Vec3::X,
                    distance: -min.x,
                },
                Plane {
                    normal: Vec3::Y,
                    distance: max.y,
                },
                Plane {
                    normal: -Vec3::Y,
                    distance: -min.y,
                },
                Plane {
                    normal: Vec3::Z,
                    distance: max.z,
                },
                Plane {
                    normal: -Vec3::Z,
                    distance: -min.z,
                },
            ],
        }
    }

    /// One combine at `(200, lateral, 0)` (feet); the eye (`eye()`) is level
    /// with its autoaim center, so the lateral offset is the perpendicular
    /// distance from the view line.
    fn scene_with(lateral: f32, level: u32) -> (World, Scene, Physics) {
        let mut world = World::default();
        world.entities.push(Entity {
            properties: vec![
                ("classname".into(), "npc_combine_s".into()),
                ("origin".into(), format!("200 {lateral} 0")),
                ("health".into(), "30".into()),
            ],
        });
        let mut scene = Scene::new(&world);
        scene.skill.level = level;
        let physics = Physics::new(&world);
        (world, scene, physics)
    }

    /// The combine's autoaim center for a lateral offset; the human hull's
    /// center is 36 and its eye 64, so the center sits 45.5 above the feet.
    fn center(lateral: f32) -> Vec3 {
        Vec3::new(200., lateral, 45.5)
    }

    /// The shooter's eye: level with the autoaim center, 200 units back.
    fn eye() -> Vec3 {
        Vec3::new(0., 0., 45.5)
    }

    #[test]
    fn bends_ninety_percent_toward_a_target_inside_the_disc() {
        // Lateral 12 at 200 out: perpendicular distance 12 < radius 24.
        let (world, scene, physics) = scene_with(12., 2);
        let eye = eye();
        let bent = autoaim_direction(
            &world,
            &scene,
            &physics,
            eye,
            Vec3::X,
            "weapon_pistol",
            &|_| true,
        );
        let target_dir = (center(12.) - eye).normalize();
        let (eye_yaw, target_yaw) = (0., target_dir.y.atan2(target_dir.x));
        let expected_yaw = eye_yaw + (target_yaw - eye_yaw) * 0.9;
        // The SDK aims at the world center (36 high), hand-derived here from
        // the same geometry: identical yaw, pitch from the lower center.
        let world_dir = (Vec3::new(200., 12., 36.) - eye).normalize();
        let expected_pitch = world_dir.z.asin() * 0.9;
        assert!(
            (bent.y.atan2(bent.x) - expected_yaw).abs() < 1e-5,
            "{bent:?}"
        );
        assert!(
            (bent.z.clamp(-1., 1.).asin() - expected_pitch).abs() < 1e-5,
            "{bent:?}"
        );
        assert!(bent.x > 0.99);
    }

    #[test]
    fn stays_straight_outside_the_disc_on_hard_for_friendlies_and_blocked() {
        let eye = eye();
        // Outside the 24-unit disc.
        let (world, scene, physics) = scene_with(30., 2);
        assert_eq!(
            autoaim_direction(
                &world,
                &scene,
                &physics,
                eye,
                Vec3::X,
                "weapon_pistol",
                &|_| true
            ),
            Vec3::X
        );
        // Hard skill: no autoaim.
        let (world, scene, physics) = scene_with(12., 3);
        assert_eq!(
            autoaim_direction(
                &world,
                &scene,
                &physics,
                eye,
                Vec3::X,
                "weapon_pistol",
                &|_| true
            ),
            Vec3::X
        );
        // Friendly: disposition says no.
        let (world, scene, physics) = scene_with(12., 2);
        assert_eq!(
            autoaim_direction(
                &world,
                &scene,
                &physics,
                eye,
                Vec3::X,
                "weapon_pistol",
                &|_| false
            ),
            Vec3::X
        );
        // Blocked line of sight: a solid brush between eye and target.
        let (mut world, scene, _) = scene_with(12., 2);
        world.brushes.push(solid_box(
            Vec3::new(40., -50., 0.),
            Vec3::new(60., 50., 100.),
        ));
        let physics = Physics::new(&world);
        assert_eq!(
            autoaim_direction(
                &world,
                &scene,
                &physics,
                eye,
                Vec3::X,
                "weapon_pistol",
                &|_| true
            ),
            Vec3::X
        );
    }

    #[test]
    fn natural_contact_inactive_entities_and_zero_score_leave_input_alone() {
        let (world, mut scene, mut physics) = scene_with(12., 2);
        let resolve = |scene: &Scene, physics: &Physics| {
            autoaim_direction(
                &world,
                scene,
                physics,
                eye(),
                Vec3::X,
                "weapon_pistol",
                &|_| true,
            )
        };
        scene.states[0].visible = false;
        assert_eq!(resolve(&scene, &physics), Vec3::X);
        scene.states[0].visible = true;
        scene.states[0].origin.y = TARGET_RADIUS;
        assert_eq!(resolve(&scene, &physics), Vec3::X);
        scene.states[0].origin.y = 12.;
        assert_ne!(resolve(&scene, &physics), Vec3::X);
        physics.add_entity_hull(0, Vec3::splat(-16.), Vec3::splat(16.), center(12.));
        physics.refresh_queries();
        assert_eq!(resolve(&scene, &physics), Vec3::X);
    }

    #[test]
    fn the_357_disc_is_smaller() {
        // Lateral 20: inside the pistol's 24 disc, outside the .357's 14.4.
        let eye = eye();
        let (world, scene, physics) = scene_with(20., 2);
        assert_ne!(
            autoaim_direction(
                &world,
                &scene,
                &physics,
                eye,
                Vec3::X,
                "weapon_pistol",
                &|_| true
            ),
            Vec3::X
        );
        assert_eq!(
            autoaim_direction(
                &world,
                &scene,
                &physics,
                eye,
                Vec3::X,
                "weapon_357",
                &|_| true
            ),
            Vec3::X
        );
    }

    #[test]
    fn beyond_max_distance_stays_straight() {
        let mut world = World::default();
        world.entities.push(Entity {
            properties: vec![
                ("classname".into(), "npc_combine_s".into()),
                ("origin".into(), "3000 12 0".into()),
                ("health".into(), "30".into()),
            ],
        });
        let scene = Scene::new(&world);
        let physics = Physics::new(&world);
        let eye = eye();
        assert_eq!(
            autoaim_direction(
                &world,
                &scene,
                &physics,
                eye,
                Vec3::X,
                "weapon_pistol",
                &|_| true
            ),
            Vec3::X
        );
    }
}
