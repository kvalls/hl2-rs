//! Rockets in flight: those of an RPG follow their owner's laser dot, those of the Combine's APCs
//! find their own way (`apc::missile`).

use super::{Damage, Projectile, ProjectileKind, ProjectileSpawn, Projectiles, FROM_MISSILE};
use crate::apc::missile::{self, Guidance, Mark, Steering};
use crate::entities::Scene;
use crate::physics::{Physics, ProjectileHull};
use crate::sounds::{projectile_emitter, SoundRequest};
use crate::weapon_rpg::{missile_tick, MissileEvent, MissileOutcome, POINT_HALF_SIZE};
use glam::Vec3;
use modkit_core::World;

type Place<'a> = (&'a World, &'a mut Scene, &'a mut Physics);

/// What a hint or FireMissileAt sends a rocket to: its middle.
fn target(id: usize, world: &World, scene: &Scene, physics: &Physics) -> Option<Mark> {
    let state = scene.states.get(id).filter(|state| !state.killed)?;
    let bounds = physics.entity_world_bounds(id);
    let center = bounds.map_or(state.origin, |(low, high)| (low + high) * 0.5);
    Some(Mark {
        body: center,
        center,
        velocity: Vec3::ZERO,
        bullseye: world.entities[id].class() == "npc_bullseye",
    })
}

/// APCMissileTouch: where a rocket on this way meets something solid, or the player.
fn touched(
    (start, end): (Vec3, Vec3),
    owner: Option<usize>,
    physics: &Physics,
    (feet, ducked): (Vec3, bool),
) -> Option<Vec3> {
    let point = ProjectileHull::Box(Vec3::splat(POINT_HALF_SIZE));
    let hit = physics.projectile_sweep(start, end, point, owner.as_slice());
    let end = hit.as_ref().map_or(end, |hit| hit.position);
    let (way, half) = (end - start, Vec3::new(16., 16., 0.));
    let top = half.with_z(if ducked { 36. } else { 72. });
    let along = way.normalize_or_zero();
    let his = crate::gameplay::ray_box(start, along, feet - half, feet + top);
    let his = his.filter(|far| *far <= way.length());
    his.map(|far| start + along * far)
        .or(hit.map(|hit| hit.position))
}

impl Projectiles {
    /// The rockets that the APCs fired this tick.
    pub(super) fn take_rockets(&mut self, scene: &mut Scene) {
        for rocket in std::mem::take(&mut scene.parts.apcs.rockets) {
            let velocity = rocket.launch.velocity;
            let guidance = Guidance::new(&rocket.launch, scene.time);
            let launch = ProjectileSpawn {
                angles: Some(crate::weapon_crossbow::velocity_angles(velocity)),
                kind: ProjectileKind::RpgMissile,
                position: rocket.from,
                velocity,
                angular_velocity: Vec3::ZERO,
                at: scene.time,
                damage: missile::DAMAGE,
                radius: missile::RADIUS,
                mass: 0.,
                lifetime: 0.,
            };
            if self.spawn_npc(launch, rocket.apc, scene).is_none() {
                continue;
            }
            if let Some(projectile) = self.active.last_mut() {
                projectile.ignited = true;
                projectile.homing = Some(guidance);
            }
        }
    }

    /// One tick of a rocket; false once it went off.
    pub(super) fn tick_missile(
        &mut self,
        projectile: &mut Projectile,
        (world, scene, physics): Place,
        player: (Vec3, bool),
        dt: f32,
        damage: &mut Vec<Damage>,
    ) -> bool {
        if let Some(homing) = projectile.homing.take() {
            let place = (world, scene, physics);
            return self.tick_homing((projectile, homing), place, player, dt, damage);
        }
        // SeekThink follows only dots of the missile's own owner.
        let dot = match projectile.npc_owner() {
            Some(_) => projectile.npc_dot,
            None => self.laser_dot,
        };
        let outcome = missile_tick(projectile, dot.as_ref(), scene, physics, dt);
        if matches!(outcome, MissileOutcome::Flying) {
            return true;
        }
        // Explode: StopSound("Missile.Ignite"), DoExplosion (ExplosionCreate 200/200) through the
        // shared blast, then NotifyRocketDied.
        let emitter = projectile_emitter(projectile.id);
        scene
            .sounds
            .push(SoundRequest::stop("Missile.Ignite", emitter));
        let before = damage.len();
        self.explode(projectile, (world, scene, physics), player, damage);
        let blast = damage[before..].iter_mut();
        blast.for_each(|d| d.kind |= FROM_MISSILE);
        match projectile.npc_owner() {
            Some(owner) => self.npc_missiles_died.push(owner),
            None => self.missile_events.push(MissileEvent::Died),
        }
        false
    }

    /// An APC's rocket: it hurts nobody under water.
    fn tick_homing(
        &mut self,
        (projectile, mut homing): (&mut Projectile, Guidance),
        (world, scene, physics): Place,
        player: (Vec3, bool),
        dt: f32,
        damage: &mut Vec<Damage>,
    ) -> bool {
        let (id, now) = (projectile.id, scene.time);
        let mut rolls = 0;
        let mut roll = || {
            rolls += 1;
            crate::fire::roll(id as usize, now, rolls)
        };
        let owner = projectile.npc_owner();
        let steering = homing.steer(
            (projectile.position, projectile.velocity),
            owner.and_then(|apc| scene.parts.apcs.lasers.get(&apc)),
            &|id| target(id, world, scene, physics),
            now,
            dt,
            &mut roll,
        );
        if let Steering::Turn(velocity) = steering {
            projectile.velocity = velocity;
            projectile.angles = crate::weapon_crossbow::velocity_angles(velocity);
        }
        let mut flies = steering != Steering::Explode;
        if flies {
            let start = projectile.position;
            let end = start + projectile.velocity * dt;
            let touches = now + 1e-6 >= homing.ignites;
            let hit = (touches.then(|| touched((start, end), owner, physics, player))).flatten();
            projectile.position = hit.unwrap_or(end);
            flies = hit.is_none();
        }
        projectile.homing = Some(homing);
        if !flies && !physics.meets_liquid(projectile.position, projectile.position) {
            self.explode(projectile, (world, scene, physics), player, damage);
        }
        flies
    }
}
