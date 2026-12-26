//! What a projectile's end does besides its blast: the grenades' view shake
//! (CBaseGrenade::Detonate, which npc_grenade_frag inherits, and CGrenadeAR2::Detonate both
//! call UTIL_ScreenShake(origin, 25, 150, 1 s, 750, SHAKE_START); env_explosion, explosive
//! props and the RPG missile do not), explosion scorch decals, and leaving the world.
use super::{
    ball_hittable_entity, guide_ball, whiz_near_player, Attacker, Damage, Effect, EffectKind, Fuse,
    Projectile, ProjectileHull, ProjectileKind, ProjectileSpawn, Projectiles, FRAG_BLIP, FRAG_WARN,
};
use crate::{
    entities::Scene,
    physics::{is_projectile_entity, Physics, RayHit},
    sounds::SoundRequest,
};
use glam::Vec3;
use modkit_core::{Entity, World};

/// One decal trace queued by a projectile (preserving impact direction for prop projection).
#[derive(Clone, Debug)]
pub struct ProjectileDecal {
    pub hit: RayHit,
    pub direction: Vec3,
    pub material: &'static str,
}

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
            (
                projectile.position,
                projectile.damage,
                projectile.radius,
                normal,
                projectile.owner,
            ),
            world,
            scene,
            physics,
            (player_feet, player_ducked),
            damage,
        );
        grenade_scorch(projectile, world, physics, &mut self.decals);
        grenade_shake(scene, projectile.position, player_feet);
    }

    /// RPG missile impact explosion, scorch trace, sound stop, and shooter notification.
    /// The blast of a projectile that carries its damage and radius.
    pub(super) fn explode(
        &mut self,
        projectile: &Projectile,
        (world, scene, physics): (&World, &mut Scene, &mut Physics),
        player: (Vec3, bool),
        damage: &mut Vec<super::Damage>,
    ) {
        let blast = (
            projectile.position,
            projectile.damage,
            projectile.radius,
            Vec3::Z,
            projectile.owner,
        );
        self.grenade_explosion(blast, world, scene, physics, player, damage);
    }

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
        let before = damage.len();
        let player = (player_feet, player_ducked);
        self.explode(
            projectile,
            (world, &mut *scene, &mut *physics),
            player,
            damage,
        );
        let blast = damage[before..].iter_mut();
        blast.for_each(|d| d.kind |= super::FROM_MISSILE);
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

    /// BugBaitTouch: spore explosion, BeerSplash decal, splat sound, and antlion lure.
    pub(super) fn detonate_bugbait(
        &mut self,
        at: Vec3,
        direction: Vec3,
        world: &World,
        scene: &mut Scene,
        physics: &Physics,
    ) {
        self.effect(super::Effect {
            id: 0,
            magnitude: 0.,
            kind: super::EffectKind::SporeExplosion,
            position: at,
            normal: -direction,
            at: scene.time,
            radius: 32.,
        });
        if let Some(hit) = physics.projectile_ray(at, at + direction * 64., &[]) {
            self.decals.push(ProjectileDecal {
                hit,
                direction,
                material: crate::weapon_bugbait::SPLAT_DECAL,
            });
        }
        scene.sounds.push(crate::sounds::SoundRequest {
            origin: Some(at),
            .."GrenadeBugBait.Splat".into()
        });
        let (suppress, combine) =
            crate::weapon_bugbait::activate_targets(world, scene, Some(physics), at, false);
        self.bugbait_events
            .push(crate::weapon_bugbait::BugBaitEvent {
                position: at,
                squeezed: false,
                call: !suppress,
                combine,
            });
    }

    pub(super) fn grenade_explosion(
        &mut self,
        (position, magnitude, radius, normal, attacker): (Vec3, f32, f32, Vec3, super::Attacker),
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        (player_feet, player_ducked): (Vec3, bool),
        damage: &mut Vec<super::Damage>,
    ) {
        self.diagnostics.grenade_detonations += 1;
        self.effect(super::Effect {
            id: 0,
            magnitude,
            kind: super::EffectKind::GrenadeExplosion,
            position,
            normal,
            at: scene.time,
            radius,
        });
        scene.sounds.push("BaseExplosionEffect.Sound".into());
        scene.ragdoll_impacts.push(crate::ragdolls::Impact::Blast {
            origin: position,
            magnitude,
            radius,
        });
        let origin = blast_origin(position, normal, physics);
        self.radius_damage(
            (origin, magnitude, radius, attacker),
            (world, scene, physics),
            (player_feet, player_ducked),
            damage,
        );
    }

    /// CEnvExplosion::InputExplode for every env_explosion told to. Debris without a fireball,
    /// the smoke and spark flags and the scorch flag are not told apart yet.
    pub(super) fn explode_entities(
        &mut self,
        (world, scene, physics): (&World, &mut Scene, &mut Physics),
        player: (Vec3, bool),
        damage: &mut Vec<Damage>,
    ) {
        for explosion in std::mem::take(&mut scene.env_explosions) {
            let EnvExplosion {
                origin,
                magnitude,
                radius,
                ..
            } = explosion;
            // The picture stands 24 units off a floor less than 32 below; the damage does not.
            let above = origin + Vec3::Z * 8.;
            // MASK_SOLID_BRUSHONLY: the world and brush entities.
            let brush = |id: usize| {
                let model = world.entities.get(id).map(|e| e.get("model"));
                model.is_none_or(|m| m.is_some_and(|m| m.starts_with('*')))
            };
            let floor = physics.filtered_ray(above, above - Vec3::Z * 40., &brush);
            let position = floor.map_or(origin, |hit| hit.position + hit.normal * 24.);
            if !explosion.has(EnvExplosion::NO_FIREBALL) {
                self.effect(Effect {
                    id: 0,
                    magnitude,
                    kind: EffectKind::GrenadeExplosion,
                    position,
                    normal: floor.map_or(Vec3::Z, |hit| hit.normal),
                    at: scene.time,
                    radius,
                });
            }
            if !explosion.has(EnvExplosion::NO_SOUND) {
                scene.sounds.push(SoundRequest {
                    origin: Some(position),
                    .."BaseExplosionEffect.Sound".into()
                });
            }
            scene.ragdoll_impacts.push(crate::ragdolls::Impact::Blast {
                origin: position,
                magnitude,
                radius,
            });
            if !explosion.has(EnvExplosion::NO_DAMAGE) {
                let blast = (
                    blast_origin(origin, Vec3::Z, physics),
                    magnitude,
                    radius,
                    Attacker::None,
                );
                self.radius_damage(blast, (world, scene, physics), player, damage);
            }
        }
    }

    /// CGameRules::RadiusDamage from `origin`: less with the distance, and behind what is in the
    /// way.
    fn radius_damage(
        &mut self,
        (origin, magnitude, radius, attacker): (Vec3, f32, f32, Attacker),
        (world, scene, physics): (&World, &mut Scene, &mut Physics),
        (player_feet, player_ducked): (Vec3, bool),
        damage: &mut Vec<Damage>,
    ) {
        if radius <= 0. {
            return;
        }
        self.diagnostics.occluded_blast_targets += blast_entities(
            (origin, magnitude, radius, attacker),
            world,
            scene,
            physics,
            damage,
        );
        let (mins, maxs) = player_bounds(player_feet, player_ducked);
        let target = origin.clamp(mins, maxs);
        let amount = magnitude * (1. - origin.distance(target) / radius);
        if amount > 0. && physics.projectile_ray(origin, target, &[]).is_none() {
            damage.push(Damage {
                target: super::DamageTarget::Player,
                amount,
                kind: crate::player_damage::DMG_BLAST,
                dissolve: false,
                direction: (target - origin).normalize_or_zero(),
                origin,
                attacker,
            });
        }
    }
}

/// An env_explosion that was told to explode (SDK explode.cpp).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvExplosion {
    pub origin: Vec3,
    pub magnitude: f32,
    pub radius: f32,
    pub flags: u32,
}
impl EnvExplosion {
    const NO_DAMAGE: u32 = 1;
    const REPEATABLE: u32 = 2;
    const NO_FIREBALL: u32 = 4;
    const NO_SOUND: u32 = 0x40;

    pub fn of(entity: &Entity, origin: Vec3) -> Self {
        let number = |key| crate::entities::number(entity, key, 0.);
        let magnitude = number("iMagnitude").trunc();
        let radius = number("iRadiusOverride").trunc();
        Self {
            origin,
            magnitude,
            radius: if radius > 0. {
                radius
            } else {
                (magnitude * 2.5).trunc()
            },
            flags: number("spawnflags") as u32,
        }
    }
    fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
    pub fn repeats(&self) -> bool {
        self.has(Self::REPEATABLE)
    }
}
impl Scene {
    /// Whether something still has to explode this tick.
    pub fn explosions_wait(&self) -> bool {
        !self.prop_explosions.is_empty() || !self.env_explosions.is_empty()
    }
}

/// Build the live projectile from a spawn request (CBaseGrenade::Spawn state).
pub(super) fn projectile_from(launch: ProjectileSpawn, id: u64) -> Projectile {
    let ball = launch.kind == ProjectileKind::CombineBall;
    let bolt = launch.kind == ProjectileKind::CrossbowBolt;
    let frag = launch.kind == ProjectileKind::FragGrenade;
    // CMissile::Create keeps the aim angles while the launch velocity is
    // forward x 300 + 128 up; recover forward from that.
    let direction = if launch.kind == ProjectileKind::RpgMissile {
        ((launch.velocity - Vec3::Z * 128.) / 300.).normalize_or_zero()
    } else {
        launch.velocity.normalize_or_zero()
    };
    Projectile {
        id,
        kind: launch.kind,
        position: launch.position,
        previous_position: launch.position,
        velocity: launch.velocity,
        angles: if let Some(angles) = launch.angles {
            angles
        } else {
            Vec3::new(
                (-direction.z)
                    .atan2(direction.truncate().length())
                    .to_degrees(),
                direction.y.atan2(direction.x).to_degrees(),
                0.,
            )
        },
        angular_velocity: launch.angular_velocity,
        spawned_at: launch.at,
        radius: if ball {
            launch.radius.clamp(1., 12.)
        } else {
            launch.radius.max(0.)
        },
        mass: launch.mass,
        expires_at: ball.then_some(launch.at + launch.lifetime.max(0.) as f64),
        damage: launch.damage.max(0.),
        last_bounce: -1.,
        struck_entity: false,
        next_whiz: launch.at + 0.03,
        hit_entities: Vec::new(),
        fuse: frag.then(|| {
            let detonate = launch.at + f64::from(launch.lifetime.max(0.));
            Fuse {
                detonate,
                warn: detonate - FRAG_WARN,
                next_blip: launch.at + FRAG_BLIP,
                warned: false,
                next_think: launch.at,
            }
        }),
        gravity: if bolt {
            crate::weapon_crossbow::INITIAL_GRAVITY
        } else if launch.kind == ProjectileKind::Homer {
            launch.gravity_scale
        } else {
            1.
        },
        // CCrossbowBolt::Spawn: BubbleThink 0.1 s after spawn; CMissile::Spawn:
        // IgniteThink after 0.3 s.
        next_think: launch.at
            + if launch.kind == ProjectileKind::RpgMissile {
                0.3
            } else {
                0.1
            },
        ignited: false,
        // The missile's grace period travels in `lifetime`.
        solid_at: if matches!(
            launch.kind,
            ProjectileKind::RpgMissile | ProjectileKind::BugBait
        ) {
            launch.at + f64::from(launch.lifetime.max(0.))
        } else {
            launch.at
        },
        body: None,
        grounded: false,
        owner: crate::projectiles::Attacker::Player,
        npc_dot: None,
        bomb: None,
        guidance: None,
        model_path: launch.model,
        path: launch.path,
        fly_speed: launch.speed,
        fly_sound: launch.fly_sound,
        homing: launch.homing,
        target: launch.target,
    }
}

pub(super) fn player_bounds(feet: Vec3, ducked: bool) -> (Vec3, Vec3) {
    (
        feet - Vec3::new(16., 16., 0.),
        feet + Vec3::new(16., 16., if ducked { 36. } else { 72. }),
    )
}

/// The world-side inputs of one combine-ball tick.
pub(super) struct BallTick<'a> {
    pub world: &'a World,
    pub physics: &'a mut Physics,
    pub player_feet: Vec3,
    pub dt: f32,
}

impl Projectiles {
    /// One combine-ball tick (extracted from `tick`): elastic sweeps with
    /// NPC dissolution hits, impact effects, guidance and whiz audio.
    /// Returns false when the ball is spent.
    pub(super) fn ball_tick(
        &mut self,
        projectile: &mut Projectile,
        scene: &mut Scene,
        ctx: BallTick<'_>,
        damage: &mut Vec<Damage>,
    ) -> bool {
        let BallTick {
            world,
            physics,
            player_feet,
            dt,
        } = ctx;
        let mut remaining = dt;
        let mut excluded = projectile.hit_entities.clone();
        for attempt in 0..8 {
            let end = projectile.position + projectile.velocity * remaining;
            let Some(hit) = physics.projectile_sweep(
                projectile.position,
                end,
                ProjectileHull::Sphere(projectile.radius),
                &excluded,
            ) else {
                projectile.position = end;
                break;
            };
            projectile.position = hit.position;
            let entity = world.entities.get(hit.entity);
            if let Some(entity) = entity.filter(|e| {
                e.class().starts_with("npc_") && !projectile.hit_entities.contains(&hit.entity)
            }) {
                excluded.push(hit.entity);
                if self.ball_hit_npc(projectile, entity, hit.entity, world, scene, damage) {
                    return false;
                }
            }
            physics.impulse(
                hit.entity,
                projectile.velocity.normalize_or_zero(),
                projectile.mass * projectile.velocity.length() / 39.37,
            );
            // Elastic reflection preserves the reviewed desired speed.
            // Full VPhysics post-collision velocity/materials are absent.
            let normal = hit.normal.normalize_or_zero();
            let reflected = projectile.velocity - 2. * projectile.velocity.dot(normal) * normal;
            if reflected.length_squared() < 1e-6 {
                self.ball_explosion(projectile, scene, false);
                return false;
            }
            projectile.velocity = reflected.normalize() * projectile.velocity.length();
            projectile.position += normal * 0.03125;
            remaining *= 1. - hit.fraction.clamp(0., 1.);
            // Movable props/characters return after OnHitEntity;
            // world and non-damageable push brushes dispatch effects.
            if !entity.is_some_and(ball_hittable_entity) {
                self.effect(Effect {
                    id: 0,
                    magnitude: 0.,
                    kind: EffectKind::BallImpact,
                    position: projectile.position,
                    normal,
                    at: scene.time,
                    radius: 16.,
                });
                scene.sounds.push("NPC_CombineBall.Impact".into());
                if scene.time - projectile.last_bounce >= 0.25 {
                    projectile.last_bounce = scene.time;
                    self.diagnostics.ball_bounces += 1;
                    guide_ball(projectile, world, scene, physics);
                }
            }
            if remaining <= 1e-6 {
                break;
            }
            if attempt == 7 {
                self.diagnostics.collision_budget_exhaustions += 1;
            }
        }
        // Whiz audio is not emitted every frame; one nearby pass has
        // the native half-second sound throttle. Mixing is still 2D.
        if scene.time >= projectile.next_whiz {
            if whiz_near_player(projectile.position, projectile.velocity, player_feet) {
                scene.sounds.push("NPC_CombineBall.WhizFlyby".into());
                projectile.next_whiz = scene.time + 0.5;
            } else {
                projectile.next_whiz = scene.time + 0.03;
            }
        }
        true
    }
}

/// One frag-grenade tick (extracted from `tick`): fuse blips, then VPhysics
/// or swept motion. Returns (alive, detonation normal if it went off).
pub(super) fn frag_tick(
    projectile: &mut Projectile,
    world: &World,
    scene: &mut Scene,
    physics: &mut Physics,
    dt: f32,
) -> (bool, Option<Vec3>) {
    let mut fuse = projectile.fuse.expect("frag fuse");
    // Think times are whole ticks (TIME_TO_TICKS); compare without float drift.
    let think = scene.time + 1e-6 >= fuse.next_think;
    if think {
        fuse.next_think = scene.time + 0.1;
    }
    if think && scene.time > fuse.detonate {
        return (false, Some(Vec3::Z));
    }
    fuse.warned |= think && scene.time >= fuse.warn;
    if think && scene.time > fuse.next_blip {
        scene.sounds.push(crate::sounds::SoundRequest {
            origin: Some(projectile.position),
            .."Grenade.Blip".into()
        });
        fuse.next_blip = scene.time
            + if fuse.warned {
                super::FRAG_BLIP_FAST
            } else {
                FRAG_BLIP
            };
    }
    projectile.fuse = Some(fuse);
    let npc = |id: usize| {
        world
            .entities
            .get(id)
            .is_some_and(|e| e.class().starts_with("npc_"))
    };
    if world.model_physics.contains_key(&super::frag_key()) {
        // VPhysics body: contacts, sounds (physics collision events)
        // and rotation come from the rigid-body step.
        let body = *projectile.body.get_or_insert_with(|| {
            let body = physics.add_projectile_body(
                world,
                &super::frag_key(),
                Vec3::splat(4.),
                projectile.position,
                crate::physics::angles(projectile.angles),
                projectile.velocity,
                projectile.angular_velocity,
            );
            // CBaseGrenade: FCAP_IMPULSE_USE | FCAP_USE_IN_RADIUS, and
            // Use(USE_TOGGLE) -> PickupObject; gravity guns hold it too.
            physics.bind_projectile_entity(body, crate::physics::projectile_entity(projectile.id));
            body
        });
        super::frag_vphysics_update(projectile, body, physics, dt, &npc);
        projectile.fuse = Some(fuse);
        return (true, None);
    }
    let impact = super::frag_motion(projectile, physics, dt, &npc);
    // PhysCollisionSound: >= 70 u/s and 0.05 s since the last collision,
    // volume (speed / 320)^2; the grenade surfaceprop always picks its
    // ImpactHard sound (hardness 1.0, no hard thresholds).
    if impact >= 70. && scene.time - projectile.last_bounce >= 0.05 {
        projectile.last_bounce = scene.time;
        scene.sounds.push(crate::sounds::SoundRequest {
            origin: Some(projectile.position),
            volume: Some((impact / 320.).powi(2).min(1.)),
            .."Grenade.ImpactHard".into()
        });
    }
    (true, None)
}

/// A grenade's detonation shake for the player standing at `player_feet`.
pub(super) fn grenade_shake(scene: &mut Scene, origin: Vec3, player_feet: Vec3) {
    let now = scene.time;
    scene.shakes.start(origin, GRENADE_SHAKE, player_feet, now);
}

/// Raises the blast origin 1 unit along +Z unless that hits a ceiling, in which case it
/// nudges 1 unit along the impact normal.
pub(super) fn blast_origin(position: Vec3, normal: Vec3, physics: &Physics) -> Vec3 {
    let up = position + Vec3::Z;
    if physics.projectile_ray(position, up, &[]).is_none() {
        up
    } else if normal.length_squared() > 0.25 {
        position + normal.normalize()
    } else {
        position
    }
}

/// Occlusion fraction for `target`; for NPCs whose closest collision point is blocked by a
/// small floor/curb edge, retries against chest height (`entity_origin + 36 Z`).
pub(super) fn blast_target_occlusion(
    world: &World,
    physics: &Physics,
    origin: Vec3,
    target: Vec3,
    id: usize,
    npc: bool,
    entity_origin: Vec3,
) -> Option<f32> {
    blast_blocked_fraction(world, physics, origin, target, id).or_else(|| {
        npc.then(|| entity_origin + Vec3::Z * 36.)
            .and_then(|center| blast_blocked_fraction(world, physics, origin, center, id))
    })
}

/// Applies radial blast impulse and damage events to live entities within `radius`.
pub(super) fn blast_entities(
    (origin, magnitude, radius, attacker): (Vec3, f32, f32, super::Attacker),
    world: &World,
    scene: &Scene,
    physics: &mut Physics,
    damage: &mut Vec<super::Damage>,
) -> u64 {
    let mut occluded = 0;
    for (id, entity) in world.entities.iter().enumerate() {
        let state = &scene.states[id];
        if state.killed || !state.enabled {
            continue;
        }
        let npc = entity.class().starts_with("npc_");
        let damageable = npc
            || crate::brush_solidity::takes_non_npc_damage(entity)
            || crate::brush_solidity::is_breakable_prop(entity.class());
        let fallback = || scene.blast_target(entity, id);
        let target = physics
            .entity_closest_point(id, origin)
            .unwrap_or_else(fallback);
        let delta = target - origin;
        let mut amount = magnitude * (1. - delta.length() / radius);
        if amount <= 0. {
            continue;
        }
        match blast_target_occlusion(world, physics, origin, target, id, npc, state.origin) {
            Some(blocked) => amount -= amount * blocked,
            None => {
                occluded += 1;
                continue;
            }
        }
        physics.impulse(id, delta.normalize_or_zero(), amount);
        if damageable
            && scene.passes_damage_filter(world, id, attacker, crate::player_damage::DMG_BLAST)
        {
            damage.push(super::Damage {
                target: super::DamageTarget::Entity(id),
                amount,
                kind: crate::player_damage::DMG_BLAST,
                dissolve: false,
                direction: delta.normalize_or_zero(),
                origin,
                attacker,
            });
        }
    }
    occluded
}

/// CGameRules::RadiusDamage line of sight (MASK_RADIUS_DAMAGE, then the CONTENTS_SOLID
/// re-trace): `None` when the world or a brush entity blocks the blast, else the
/// fraction of the damage an interposing entity absorbs.
pub(super) fn blast_blocked_fraction(
    world: &World,
    physics: &Physics,
    origin: Vec3,
    target: Vec3,
    id: usize,
) -> Option<f32> {
    let Some(hit) = physics.projectile_ray(origin, target, &[id]) else {
        return Some(0.);
    };
    let brush = |entity: usize| {
        world
            .entities
            .get(entity)
            .map_or(entity == usize::MAX, |e| {
                e.get("model").is_some_and(|m| m.starts_with('*'))
            })
    };
    if brush(hit.entity)
        || physics
            .filtered_ray(origin, target, &|entity| entity != id && brush(entity))
            .is_some()
    {
        return None;
    }
    match physics.entity_mass(hit.entity) {
        Some(mass) if mass >= 350. => None,
        Some(mass) => Some(mass / 350.),
        None => Some(0.25),
    }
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
    decals: &mut Vec<super::ProjectileDecal>,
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
        decals.push(super::ProjectileDecal {
            hit,
            direction: Vec3::NEG_Z,
            material: pick_scorch(origin, false),
        });
    }

    let probe_start = origin + Vec3::Z * 4.0;
    let mut best_wall: Option<(f32, RayHit, Vec3)> = None;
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
        if let Some(hit) =
            hit.filter(|h| h.normal.z.abs() < 0.7 || physics.static_prop_index(h).is_some())
        {
            let d2 = hit.position.distance_squared(origin);
            if best_wall.as_ref().is_none_or(|(best, _, _)| d2 < *best) {
                best_wall = Some((d2, hit, dir));
            }
        }
    }
    if let Some((_, wall_hit, dir)) = best_wall {
        let pos = wall_hit.position;
        decals.push(super::ProjectileDecal {
            hit: wall_hit,
            direction: dir,
            material: pick_scorch(pos, false),
        });
    } else if decals.len() == before {
        if let Some(ceiling_hit) = scorch_ray(origin, origin + Vec3::Z * 32.0, world, physics) {
            decals.push(super::ProjectileDecal {
                hit: ceiling_hit,
                direction: Vec3::Z,
                material: pick_scorch(origin, false),
            });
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
    decals: &mut Vec<super::ProjectileDecal>,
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
        decals.push(super::ProjectileDecal {
            hit,
            direction: dir,
            material: pick_scorch(origin, !world_brush),
        });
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
    decals: &mut Vec<super::ProjectileDecal>,
) {
    let dir = velocity.normalize_or_zero();
    if dir.length_squared() >= 0.5 {
        let backup = origin.distance(previous_position).clamp(1.0, 8.0);
        if let Some(hit) = scorch_ray(origin - dir * backup, origin + dir * 48.0, world, physics) {
            decals.push(super::ProjectileDecal {
                hit,
                direction: dir,
                material: pick_scorch(origin, false),
            });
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
    decals: &mut Vec<super::ProjectileDecal>,
) {
    if let Some(hit) = scorch_ray(
        origin + Vec3::Z * 8.0,
        origin - Vec3::Z * 32.0,
        world,
        physics,
    ) {
        decals.push(super::ProjectileDecal {
            hit,
            direction: Vec3::NEG_Z,
            material: pick_scorch(origin, false),
        });
    }
}

/// Queues the retail scorch decal trace for a detonated grenade projectile.
pub(super) fn grenade_scorch(
    projectile: &Projectile,
    world: &World,
    physics: &Physics,
    decals: &mut Vec<super::ProjectileDecal>,
) {
    match projectile.kind {
        ProjectileKind::SmgGrenade | ProjectileKind::PathMissile | ProjectileKind::Homer => {
            smg_grenade_scorch(
                projectile.position,
                projectile.velocity,
                world,
                physics,
                decals,
            )
        }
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
        assert!(SCORCH_DECALS.contains(&decals[0].material));

        // Origin at Z = 8 starts inside ceiling [12, 64] when shifted +8 Z -> falls back to origin.
        let mut solid_decals = Vec::new();
        frag_scorch(
            Vec3::new(0.0, 0.0, 8.0),
            &world,
            &physics,
            &mut solid_decals,
        );
        assert_eq!(solid_decals.len(), 1);
        assert!(SCORCH_DECALS.contains(&solid_decals[0].material));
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
        assert!(SCORCH_DECALS.contains(&world_decals[0].material));

        let mut ent_decals = Vec::new();
        smg_grenade_scorch(
            Vec3::new(-4.0, 0.0, 20.0),
            Vec3::X * 500.0,
            &world,
            &physics,
            &mut ent_decals,
        );
        assert_eq!(ent_decals.len(), 1);
        assert_eq!(ent_decals[0].hit.entity, 0);
        assert!(SMALL_SCORCH_DECALS.contains(&ent_decals[0].material));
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
        assert_eq!(near[0].hit.entity, usize::MAX);
        assert!(SCORCH_DECALS.contains(&near[0].material));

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
        assert!(decals[0].hit.normal.x < -0.9, "{:?}", decals[0].hit.normal);
        assert!(SCORCH_DECALS.contains(&decals[0].material));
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
        assert!(decals[0].hit.normal.z > 0.9, "{:?}", decals[0].hit.normal);
        assert!(SCORCH_DECALS.contains(&decals[0].material));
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
        assert!(decals.iter().any(|d| d.hit.normal.z > 0.9));
        assert!(decals.iter().any(|d| d.hit.normal.x < -0.9));
        assert!(decals.iter().all(|d| SCORCH_DECALS.contains(&d.material)));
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
        assert!(decals[0].hit.normal.x < -0.9, "{:?}", decals[0].hit.normal);
        assert!(SCORCH_DECALS.contains(&decals[0].material));
    }

    #[test]
    fn frag_open_floor_leaves_only_floor_scorch() {
        let world = floor_world(vec![]);
        let physics = Physics::new(&world);

        let mut decals = Vec::new();
        frag_scorch(Vec3::new(0.0, 0.0, 4.0), &world, &physics, &mut decals);
        assert_eq!(decals.len(), 1);
        assert!(decals[0].hit.normal.z > 0.9);
    }

    /// d1_canals_01a's barrels: one with damage, one for show (flags 1), one for its sound only.
    #[test]
    fn an_env_explosion_hurts_shows_and_sounds_as_its_flags_say() {
        let entity = |pairs: &[(&str, &str)]| Entity {
            properties: (pairs.iter())
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        let explode = |flags: &str| {
            let world = World {
                entities: vec![entity(&[
                    ("classname", "env_explosion"),
                    ("targetname", "boom"),
                    ("iMagnitude", "100"),
                    ("spawnflags", flags),
                ])],
                ..Default::default()
            };
            let mut scene = Scene::new(&world);
            let mut physics = Physics::new(&world);
            let mut projectiles = Projectiles::default();
            assert!(scene.send_named("boom", "Explode", "", 0.));
            let mut result = None;
            for _ in 0..30 {
                scene.tick(&world, Vec3::ZERO, 0.015);
                if scene.explosions_wait() {
                    scene.sounds.clear();
                    let feet = Vec3::new(100., 0., 0.);
                    let damage =
                        projectiles.explode_props(&world, &mut scene, &mut physics, feet, false);
                    let shown = projectiles.effects.len();
                    result = Some((damage.len(), shown, scene.sounds.len()));
                }
            }
            (result.unwrap(), scene.states[0].killed)
        };
        assert_eq!(explode("0"), ((1, 1, 1), true));
        assert_eq!(explode("3"), ((0, 1, 1), false));
        assert_eq!(explode("69"), ((0, 0, 0), true));
    }
}
