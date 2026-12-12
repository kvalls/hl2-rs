//! What a projectile's end does besides its blast: the grenades' view shake
//! (CBaseGrenade::Detonate, which npc_grenade_frag inherits, and CGrenadeAR2::Detonate both
//! call UTIL_ScreenShake(origin, 25, 150, 1 s, 750, SHAKE_START); env_explosion, explosive
//! props and the RPG missile do not), explosion scorch decals, and leaving the world.
use super::{Projectile, ProjectileKind, Projectiles};
use crate::{
    entities::Scene,
    physics::{is_projectile_entity, Physics, RayHit},
};
use glam::Vec3;
use modkit_core::World;

/// The grenades' UTIL_ScreenShake: amplitude, frequency, duration (s) and radius
/// (GetShakeAmplitude 25, GetShakeRadius 750; the retail server holds the same 750).
pub const GRENADE_SHAKE: (f32, f32, f32, f32) = (25., 150., 1., 750.);

/// Large explosion scorch decals (`Scorch` group in scripts/decals_subrect.txt).
pub const SCORCH_DECALS: [&str; 2] = ["decals/scorch1_subrect", "decals/scorch2_subrect"];
/// Small scorch decals (`SmallScorch` group in scripts/decals_subrect.txt).
pub const SMALL_SCORCH_DECALS: [&str; 3] = [
    "decals/smscorch1_subrect",
    "decals/smscorch2_subrect",
    "decals/smscorch3_subrect",
];

impl Projectiles {
    /// A projectile past the world's bounds is removed; a missile reports that it died.
    pub(super) fn left_world(&mut self, projectile: &Projectile) {
        self.diagnostics.out_of_world += 1;
        if projectile.kind == ProjectileKind::RpgMissile {
            if let Some(owner) = projectile.npc_owner() {
                self.npc_missiles_died.push(owner);
            } else {
                self.missile_events
                    .push(crate::weapon_rpg::MissileEvent::Removed);
            }
        }
    }
    /// Queues a blast explosion, entity/world scorch, and optional grenade shake.
    pub(super) fn detonate_grenade(
        &mut self,
        (projectile, normal): (&Projectile, Vec3),
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        (player_feet, player_ducked): (Vec3, bool),
        damage: &mut Vec<super::Damage>,
    ) {
        self.grenade_explosion(
            projectile.position,
            projectile.damage,
            projectile.radius,
            normal,
            projectile.owner,
            world,
            scene,
            physics,
            player_feet,
            player_ducked,
            damage,
        );
        grenade_scorch(projectile, world, physics, &mut self.decals);
        grenade_shake(scene, projectile.position, player_feet);
    }

    /// RPG missile impact explosion, scorch trace, sound stop, and shooter notification.
    pub(super) fn detonate_missile(
        &mut self,
        projectile: &Projectile,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        (player_feet, player_ducked): (Vec3, bool),
        damage: &mut Vec<super::Damage>,
    ) {
        scene.sounds.push(crate::sounds::SoundRequest::stop(
            "Missile.Ignite",
            crate::sounds::projectile_emitter(projectile.id),
        ));
        self.grenade_explosion(
            projectile.position,
            projectile.damage,
            projectile.radius,
            Vec3::Z,
            projectile.owner,
            world,
            scene,
            physics,
            player_feet,
            player_ducked,
            damage,
        );
        rpg_scorch(
            projectile.position,
            projectile.previous_position,
            projectile.velocity,
            world,
            physics,
            &mut self.decals,
        );
        if let Some(owner) = projectile.npc_owner() {
            self.npc_missiles_died.push(owner);
        } else {
            self.missile_events
                .push(crate::weapon_rpg::MissileEvent::Died);
        }
    }
}

/// A grenade's detonation shake for the player standing at `player_feet`.
pub(super) fn grenade_shake(scene: &mut Scene, origin: Vec3, player_feet: Vec3) {
    let now = scene.time;
    scene.shakes.start(origin, GRENADE_SHAKE, player_feet, now);
}

fn pick_scorch(origin: Vec3, small: bool) -> &'static str {
    let hash =
        origin.x.to_bits() ^ origin.y.to_bits().rotate_left(7) ^ origin.z.to_bits().rotate_left(13);
    if small {
        SMALL_SCORCH_DECALS[hash as usize % SMALL_SCORCH_DECALS.len()]
    } else {
        SCORCH_DECALS[hash as usize % SCORCH_DECALS.len()]
    }
}

/// Trace for explosion scorch marks, skipping NPCs and thrown grenade physics colliders.
fn scorch_ray(start: Vec3, end: Vec3, world: &World, physics: &Physics) -> Option<RayHit> {
    physics.filtered_ray(start, end, &|entity| {
        !is_projectile_entity(entity)
            && !world
                .entities
                .get(entity)
                .is_some_and(|e| e.class().starts_with("npc_"))
    })
}

const FRAG_WALL_SCORCH_RANGE: f32 = 48.0;

const FRAG_WALL_DIRS: [Vec3; 8] = [
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::new(
        std::f32::consts::FRAC_1_SQRT_2,
        std::f32::consts::FRAC_1_SQRT_2,
        0.0,
    ),
    Vec3::new(
        -std::f32::consts::FRAC_1_SQRT_2,
        std::f32::consts::FRAC_1_SQRT_2,
        0.0,
    ),
    Vec3::new(
        std::f32::consts::FRAC_1_SQRT_2,
        -std::f32::consts::FRAC_1_SQRT_2,
        0.0,
    ),
    Vec3::new(
        -std::f32::consts::FRAC_1_SQRT_2,
        -std::f32::consts::FRAC_1_SQRT_2,
        0.0,
    ),
];

/// Frag grenade detonation scorch (`CBaseGrenade::Explode` in `basegrenade_shared.cpp`):
/// traces downward for floor scorch (`origin + 8 Z -> origin - 24 Z`, fallback
/// `origin -> origin - 32 Z`), probes nearby walls within 48 units so wall-adjacent
/// blasts also scorch walls, and falls back to an upward ceiling probe in mid-air.
pub(super) fn frag_scorch(
    origin: Vec3,
    world: &World,
    physics: &Physics,
    decals: &mut Vec<(RayHit, &'static str)>,
) {
    let before = decals.len();
    let start = origin + Vec3::Z * 8.0;
    let end = origin - Vec3::Z * 24.0;
    let floor_hit = match scorch_ray(start, end, world, physics) {
        Some(h) if h.position.distance_squared(start) < 1e-4 => {
            scorch_ray(origin, origin - Vec3::Z * 32.0, world, physics)
        }
        other => other,
    };
    if let Some(hit) = floor_hit {
        decals.push((hit, pick_scorch(origin, false)));
    }

    let probe_start = origin + Vec3::Z * 4.0;
    let mut best_wall: Option<(f32, RayHit)> = None;
    for dir in FRAG_WALL_DIRS {
        let hit = match scorch_ray(
            probe_start,
            probe_start + dir * FRAG_WALL_SCORCH_RANGE,
            world,
            physics,
        ) {
            Some(h) if h.position.distance_squared(probe_start) < 1e-4 => scorch_ray(
                origin,
                origin + dir * FRAG_WALL_SCORCH_RANGE,
                world,
                physics,
            )
            .filter(|fb| fb.position.distance_squared(origin) >= 1e-4),
            other => other,
        };
        if let Some(hit) = hit.filter(|h| h.normal.z.abs() < 0.7) {
            let d2 = hit.position.distance_squared(origin);
            if best_wall.as_ref().is_none_or(|(best, _)| d2 < *best) {
                best_wall = Some((d2, hit));
            }
        }
    }
    if let Some((_, wall_hit)) = best_wall {
        let pos = wall_hit.position;
        decals.push((wall_hit, pick_scorch(pos, false)));
    } else if decals.len() == before {
        if let Some(ceiling_hit) = scorch_ray(origin, origin + Vec3::Z * 32.0, world, physics) {
            decals.push((ceiling_hit, pick_scorch(origin, false)));
        }
    }
}

/// SMG1 grenade impact scorch (`CGrenadeAR2::Detonate` in `grenade_ar2.cpp`):
/// traces `origin` along velocity (`60` units), retrying from slightly behind `origin` if
/// the impact point lies flush with solid geometry; places `Scorch` on world BSP brushes
/// and `SmallScorch` on brush entities / props.
pub(super) fn smg_grenade_scorch(
    origin: Vec3,
    velocity: Vec3,
    world: &World,
    physics: &Physics,
    decals: &mut Vec<(RayHit, &'static str)>,
) {
    let dir = velocity.normalize_or_zero();
    if dir.length_squared() < 0.5 {
        return;
    }
    let hit = match scorch_ray(origin, origin + dir * 60.0, world, physics) {
        Some(h) if h.position.distance_squared(origin) < 1e-4 => {
            scorch_ray(origin - dir * 4.0, origin + dir * 60.0, world, physics)
        }
        None => scorch_ray(origin - dir * 4.0, origin + dir * 60.0, world, physics),
        other => other,
    };
    if let Some(hit) = hit {
        let world_brush = hit.entity == usize::MAX && physics.static_surfaceprop(&hit).is_none();
        decals.push((hit, pick_scorch(origin, !world_brush)));
    }
}

/// RPG missile scorch: traces along the missile's flight direction across the impact point
/// (backing up 1..8 units so a point-hull impact against a wall or ceiling still clears the
/// surface), falling back to `explosion_entity_scorch` (downward floor probe) when hitting an NPC.
pub(super) fn rpg_scorch(
    origin: Vec3,
    previous_position: Vec3,
    velocity: Vec3,
    world: &World,
    physics: &Physics,
    decals: &mut Vec<(RayHit, &'static str)>,
) {
    let dir = velocity.normalize_or_zero();
    if dir.length_squared() >= 0.5 {
        let backup = origin.distance(previous_position).clamp(1.0, 8.0);
        if let Some(hit) = scorch_ray(origin - dir * backup, origin + dir * 48.0, world, physics) {
            decals.push((hit, pick_scorch(origin, false)));
            return;
        }
    }
    explosion_entity_scorch(origin, world, physics, decals);
}

/// Explosive prop and fallback downward scorch (`CEnvExplosion::InputExplode` in
/// `explode.cpp`): traces `origin + 8 Z` down `40` units to `origin - 32 Z`.
pub(super) fn explosion_entity_scorch(
    origin: Vec3,
    world: &World,
    physics: &Physics,
    decals: &mut Vec<(RayHit, &'static str)>,
) {
    if let Some(hit) = scorch_ray(
        origin + Vec3::Z * 8.0,
        origin - Vec3::Z * 32.0,
        world,
        physics,
    ) {
        decals.push((hit, pick_scorch(origin, false)));
    }
}

/// Queues the retail scorch decal trace for a detonated grenade projectile.
pub(super) fn grenade_scorch(
    projectile: &Projectile,
    world: &World,
    physics: &Physics,
    decals: &mut Vec<(RayHit, &'static str)>,
) {
    match projectile.kind {
        ProjectileKind::SmgGrenade => smg_grenade_scorch(
            projectile.position,
            projectile.velocity,
            world,
            physics,
            decals,
        ),
        ProjectileKind::FragGrenade => frag_scorch(projectile.position, world, physics, decals),
        _ => {}
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use modkit_core::{Brush, Entity, PhysicsSolid, Plane};

    /// An axis-aligned solid box brush (test worlds).
    pub(crate) fn box_brush(min: Vec3, max: Vec3) -> Brush {
        Brush {
            planes: vec![
                Plane {
                    normal: Vec3::Z,
                    distance: max.z,
                },
                Plane {
                    normal: Vec3::NEG_Z,
                    distance: -min.z,
                },
                Plane {
                    normal: Vec3::X,
                    distance: max.x,
                },
                Plane {
                    normal: Vec3::NEG_X,
                    distance: -min.x,
                },
                Plane {
                    normal: Vec3::Y,
                    distance: max.y,
                },
                Plane {
                    normal: Vec3::NEG_Y,
                    distance: -min.y,
                },
            ],
            contents: 1,
        }
    }

    fn floor_world(entities: Vec<Entity>) -> World {
        World {
            brushes: vec![box_brush(
                Vec3::new(-256.0, -256.0, -32.0),
                Vec3::new(256.0, 256.0, 0.0),
            )],
            entities,
            ..World::default()
        }
    }

    #[test]
    fn frag_explosion_and_start_in_solid_leave_scorch() {
        let mut world = floor_world(vec![]);
        world.brushes.push(box_brush(
            Vec3::new(-256.0, -256.0, 12.0),
            Vec3::new(256.0, 256.0, 64.0),
        ));
        let physics = Physics::new(&world);

        let mut decals = Vec::new();
        frag_scorch(Vec3::new(0.0, 0.0, 2.0), &world, &physics, &mut decals);
        assert_eq!(decals.len(), 1);
        assert!(SCORCH_DECALS.contains(&decals[0].1));

        // Origin at Z = 8 starts inside ceiling [12, 64] when shifted +8 Z -> falls back to origin.
        let mut solid_decals = Vec::new();
        frag_scorch(
            Vec3::new(0.0, 0.0, 8.0),
            &world,
            &physics,
            &mut solid_decals,
        );
        assert_eq!(solid_decals.len(), 1);
        assert!(SCORCH_DECALS.contains(&solid_decals[0].1));
    }

    #[test]
    fn smg_grenade_uses_scorch_on_world_and_small_scorch_on_entity() {
        let ent = Entity {
            properties: vec![
                ("classname".into(), "prop_physics".into()),
                ("model".into(), "models/prop.mdl".into()),
            ],
        };
        let mut world = floor_world(vec![ent]);
        world.model_physics.insert(
            "models/prop.mdl#0".into(),
            PhysicsSolid {
                mass: 10.0,
                ..Default::default()
            },
        );
        let mut physics = Physics::new(&world);
        let body = physics.add_prop_body(
            &world,
            "models/prop.mdl#0",
            Vec3::splat(16.0),
            Vec3::new(20.0, 0.0, 20.0),
            glam::Quat::IDENTITY,
            Vec3::ZERO,
            Vec3::ZERO,
        );
        physics.bind_projectile_entity(body, 0);
        physics.refresh_queries();

        let mut world_decals = Vec::new();
        smg_grenade_scorch(
            Vec3::new(-40.0, 0.0, 20.0),
            Vec3::new(0.0, 0.0, -500.0),
            &world,
            &physics,
            &mut world_decals,
        );
        assert_eq!(world_decals.len(), 1);
        assert!(SCORCH_DECALS.contains(&world_decals[0].1));

        let mut ent_decals = Vec::new();
        smg_grenade_scorch(
            Vec3::new(-4.0, 0.0, 20.0),
            Vec3::X * 500.0,
            &world,
            &physics,
            &mut ent_decals,
        );
        assert_eq!(ent_decals.len(), 1);
        assert_eq!(ent_decals[0].0.entity, 0);
        assert!(SMALL_SCORCH_DECALS.contains(&ent_decals[0].1));
    }

    #[test]
    fn rpg_and_prop_scorch_misses_above_32_units_and_skips_npcs() {
        let npc = Entity {
            properties: vec![("classname".into(), "npc_combine_s".into())],
        };
        let mut world = floor_world(vec![npc]);
        world.model_physics.insert(
            "models/npc.mdl#0".into(),
            PhysicsSolid {
                mass: 50.0,
                ..Default::default()
            },
        );
        let mut physics = Physics::new(&world);
        let body = physics.add_prop_body(
            &world,
            "models/npc.mdl#0",
            Vec3::splat(8.0),
            Vec3::new(0.0, 0.0, 8.0),
            glam::Quat::IDENTITY,
            Vec3::ZERO,
            Vec3::ZERO,
        );
        physics.bind_projectile_entity(body, 0);
        physics.refresh_queries();

        // Within 32 u of floor with an NPC collider in between: skips NPC, scorches floor.
        let mut near = Vec::new();
        explosion_entity_scorch(Vec3::new(0.0, 0.0, 20.0), &world, &physics, &mut near);
        assert_eq!(near.len(), 1);
        assert_eq!(near[0].0.entity, usize::MAX);
        assert!(SCORCH_DECALS.contains(&near[0].1));

        // High above floor (> 32 u): no scorch left, matching retail CEnvExplosion.
        let mut high = Vec::new();
        explosion_entity_scorch(Vec3::new(0.0, 0.0, 48.0), &world, &physics, &mut high);
        assert!(high.is_empty());
    }

    #[test]
    fn rpg_wall_hit_leaves_scorch_on_vertical_wall() {
        let mut world = floor_world(vec![]);
        world.brushes.push(box_brush(
            Vec3::new(100.0, -256.0, 0.0),
            Vec3::new(132.0, 256.0, 256.0),
        ));
        let physics = Physics::new(&world);

        let mut decals = Vec::new();
        rpg_scorch(
            Vec3::new(99.99, 0.0, 120.0),
            Vec3::new(75.0, 0.0, 120.0),
            Vec3::X * 1500.0,
            &world,
            &physics,
            &mut decals,
        );
        assert_eq!(decals.len(), 1);
        assert!(decals[0].0.normal.x < -0.9, "{:?}", decals[0].0.normal);
        assert!(SCORCH_DECALS.contains(&decals[0].1));
    }

    #[test]
    fn rpg_npc_hit_above_floor_falls_back_to_floor_scorch() {
        let npc = Entity {
            properties: vec![("classname".into(), "npc_combine_s".into())],
        };
        let mut world = floor_world(vec![npc]);
        world.model_physics.insert(
            "models/npc.mdl#0".into(),
            PhysicsSolid {
                mass: 50.0,
                ..Default::default()
            },
        );
        let mut physics = Physics::new(&world);
        let body = physics.add_prop_body(
            &world,
            "models/npc.mdl#0",
            Vec3::splat(8.0),
            Vec3::new(10.0, 0.0, 20.0),
            glam::Quat::IDENTITY,
            Vec3::ZERO,
            Vec3::ZERO,
        );
        physics.bind_projectile_entity(body, 0);
        physics.refresh_queries();

        let mut decals = Vec::new();
        rpg_scorch(
            Vec3::new(2.0, 0.0, 20.0),
            Vec3::new(-20.0, 0.0, 20.0),
            Vec3::X * 1500.0,
            &world,
            &physics,
            &mut decals,
        );
        assert_eq!(decals.len(), 1);
        assert!(decals[0].0.normal.z > 0.9, "{:?}", decals[0].0.normal);
        assert!(SCORCH_DECALS.contains(&decals[0].1));
    }

    #[test]
    fn frag_near_wall_scorches_both_floor_and_wall() {
        let mut world = floor_world(vec![]);
        world.brushes.push(box_brush(
            Vec3::new(100.0, -256.0, 0.0),
            Vec3::new(132.0, 256.0, 256.0),
        ));
        let physics = Physics::new(&world);

        let mut decals = Vec::new();
        frag_scorch(Vec3::new(80.0, 0.0, 4.0), &world, &physics, &mut decals);
        assert_eq!(decals.len(), 2, "{decals:?}");
        assert!(decals.iter().any(|(h, _)| h.normal.z > 0.9));
        assert!(decals.iter().any(|(h, _)| h.normal.x < -0.9));
        assert!(decals.iter().all(|(_, m)| SCORCH_DECALS.contains(m)));
    }

    #[test]
    fn frag_midair_near_wall_scorches_wall() {
        let mut world = floor_world(vec![]);
        world.brushes.push(box_brush(
            Vec3::new(100.0, -256.0, 0.0),
            Vec3::new(132.0, 256.0, 256.0),
        ));
        let physics = Physics::new(&world);

        let mut decals = Vec::new();
        frag_scorch(Vec3::new(80.0, 0.0, 100.0), &world, &physics, &mut decals);
        assert_eq!(decals.len(), 1);
        assert!(decals[0].0.normal.x < -0.9, "{:?}", decals[0].0.normal);
        assert!(SCORCH_DECALS.contains(&decals[0].1));
    }

    #[test]
    fn frag_open_floor_leaves_only_floor_scorch() {
        let world = floor_world(vec![]);
        let physics = Physics::new(&world);

        let mut decals = Vec::new();
        frag_scorch(Vec3::new(0.0, 0.0, 4.0), &world, &physics, &mut decals);
        assert_eq!(decals.len(), 1);
        assert!(decals[0].0.normal.z > 0.9);
    }
}
