//! Combine balls in flight: the AR2's and the elites', and those of the map's generators and
//! launchers with what the gravity gun does to them (Source SDK server/hl2/prop_combine_ball.cpp).
//! A ball has no rigid body: this tick alone moves it, free, held or in its generator.
use super::{
    Attacker, Damage, DamageTarget, Effect, EffectKind, Projectile, ProjectileHull, ProjectileKind,
    ProjectileSpawn, Projectiles,
};
use crate::combine_balls::{entity_of, BallState, Birth, Order, Seen};
use crate::entities::Scene;
use crate::physics::{Physics, ProjectileHit};
use crate::sounds::{projectile_emitter, PatchOp, SoundRequest};
use glam::Vec3;
use modkit_core::World;

/// PROP_COMBINE_BALL_LIFETIME: what a ball the gun let go has left.
const LIFETIME: f64 = 4.;
/// PROP_COMBINE_BALL_HOLD_DISSOLVE_TIME: how long the gun can hold one, and when its hum rises.
const HOLD_TIME: f64 = 8.;
const HOLD_TIME_EASY: f64 = 12.;
const HOLD_RAMP: f64 = 1.;
/// The speed a ball gets back at each hit once the gun has let it go.
const THROWN_SPEED: f32 = 1500.;
/// The mass of a free ball.
pub const MASS: f32 = 750.;
/// How a generator brakes a ball it caught: x 0.4 each 0.01 s, down to 25 units a second.
const CAPTURE_DAMPING: f32 = 0.4;
const CAPTURE_SPEED: f32 = 25.;
/// The ball's fade when it leaves its field by itself.
const FADE: f64 = 0.1;
/// A dissolving ball flies on and is gone after this long (DISSOLVE_FADE_OUT_END_TIME); like a
/// fading one it is seen until its last tenth of a second.
const DISSOLVE: f64 = 2.;
/// An explosion's UTIL_ScreenShake.
const SHAKE: (f32, f32, f32, f32) = (20., 150., 1., 1250.);

/// What makes a projectile a combine ball.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Ball {
    pub state: BallState,
    /// The generator or launcher it belongs to.
    spawner: Option<usize>,
    /// Shot by a weapon: no generator takes it.
    weapon: bool,
    /// The speed every hit gives back.
    speed: f32,
    /// In its field: on the way to the top.
    forward: bool,
    bouncing: bool,
    /// Its generator knows that it is gone.
    grabbed: bool,
    /// When it last left a field.
    left_at: f64,
    captured: bool,
    bounces: i32,
    max_bounces: i32,
    /// Its bounces are used up: it ends without a bang.
    spent: bool,
    hits_player: bool,
    next_player_hit: f64,
    /// When it is gone, once it fades.
    fading: Option<f64>,
    dissolving: bool,
    /// When the hum of a held one rises.
    ramp_at: Option<f64>,
}

impl Ball {
    /// A ball from a weapon.
    pub(super) fn shot(speed: f32) -> Self {
        Self {
            state: BallState::Thrown,
            spawner: None,
            weapon: true,
            speed,
            forward: true,
            bouncing: false,
            grabbed: false,
            left_at: f64::NEG_INFINITY,
            captured: false,
            bounces: 0,
            max_bounces: 0,
            spent: false,
            hits_player: false,
            next_player_hit: 0.,
            fading: None,
            dissolving: false,
            ramp_at: None,
        }
    }
    fn born(birth: &Birth) -> Self {
        Self {
            state: birth.state,
            spawner: Some(birth.spawner),
            weapon: false,
            bouncing: birth.bouncing,
            max_bounces: birth.max_bounces,
            hits_player: birth.hits_player,
            ..Self::shot(birth.velocity.length())
        }
    }
    fn in_field(&self) -> bool {
        self.state == BallState::InField
    }
    fn set_state(&mut self, state: BallState, now: f64) {
        if self.in_field() && state != BallState::InField {
            self.left_at = now;
        }
        self.state = state;
    }
    /// How much of a fading ball is left to see.
    pub fn opacity(&self, now: f64) -> f32 {
        self.fading
            .map_or(1., |end| ((end - now) / FADE).clamp(0., 1.) as f32)
    }
    /// Drawn with a trail of itself: only one that was thrown or launched.
    pub fn blurred(&self) -> bool {
        matches!(self.state, BallState::Thrown) || self.weapon
    }
    fn holds_player_off(&self) -> bool {
        self.hits_player && self.state == BallState::Launched
    }
}

/// The world-side inputs of one combine-ball tick.
pub(super) struct BallTick<'a> {
    pub world: &'a World,
    pub physics: &'a mut Physics,
    /// The player's feet, and whether they duck.
    pub player: (Vec3, bool),
    pub dt: f32,
}

/// A sound of the ball from where it is; the episodes have their own of some.
fn sound(scene: &mut Scene, projectile: &Projectile, name: &str) {
    const EPISODIC: [&str; 3] = ["Explosion", "WhizFlyby", "Impact"];
    let own = scene.combine_balls.episodic && EPISODIC.contains(&name);
    let family = if own { "_Episodic" } else { "" };
    scene.sounds.push(SoundRequest {
        origin: Some(projectile.position),
        ..format!("NPC_CombineBall{family}.{name}").into()
    });
}

/// The hum of a ball in the gun.
fn hum(scene: &mut Scene, id: u64, op: PatchOp) {
    let name = if scene.combine_balls.episodic {
        "NPC_CombineBall_Episodic.HoldingInPhysCannon"
    } else {
        "NPC_CombineBall.HoldingInPhysCannon"
    };
    scene
        .sounds
        .push(SoundRequest::patch(name, projectile_emitter(id), op));
}

impl Projectiles {
    /// Before the projectiles move: what the gravity gun and the map's inputs asked of the balls,
    /// then the balls the generators and launchers make.
    pub(super) fn serve_balls(&mut self, world: &World, scene: &mut Scene) {
        for (entity, order) in std::mem::take(&mut scene.combine_balls.orders) {
            // Kill marks the ball for removal at the end of this command pass.
            let same = |p: &&mut Projectile| {
                p.ball.is_some() && p.radius > 0. && entity_of(p.id) == entity
            };
            if let Some(ball) = self.active.iter_mut().find(same) {
                obey(ball, order, scene);
            }
        }
        self.active
            .retain(|p| p.kind != ProjectileKind::CombineBall || p.radius > 0.);
        scene.think_ball_spawners(world);
        for birth in std::mem::take(&mut scene.combine_balls.births) {
            self.bear(&birth, scene.time);
        }
    }
    fn bear(&mut self, birth: &Birth, at: f64) {
        if self.active.len() >= 128 {
            self.diagnostics.capacity_rejections += 1;
            return;
        }
        self.next_id += 1;
        self.diagnostics.balls_spawned += 1;
        let ballistics = super::Ballistics {
            damage: 0.,
            radius: birth.radius,
            mass: MASS,
            lifetime: 0.,
        };
        let launch = ProjectileSpawn::basic(
            ProjectileKind::CombineBall,
            birth.position,
            birth.velocity,
            at,
            ballistics,
        );
        let mut projectile = super::detonation::projectile_from(launch, self.next_id);
        projectile.ball = Some(Ball::born(birth));
        projectile.owner = Attacker::None;
        projectile.expires_at = None;
        self.active.push(projectile);
    }
    /// After the projectiles moved: those that are left, and the balls among them as the gun and
    /// the triggers find them.
    pub(super) fn keep(&mut self, active: Vec<Projectile>, scene: &mut Scene) {
        self.active = active;
        let seen = &mut scene.combine_balls.seen;
        seen.clear();
        seen.extend(self.active.iter().filter_map(|p| {
            let ball = p.ball.as_ref()?;
            Some(Seen {
                entity: entity_of(p.id),
                position: p.position,
                previous: p.previous_position,
                radius: p.radius,
                state: ball.state,
                from_npc: p.npc_owner().is_some(),
                solid: ball.fading.is_none(),
            })
        }));
    }
    /// One combine-ball tick. Returns false when the ball is gone.
    pub(super) fn ball_tick(
        &mut self,
        projectile: &mut Projectile,
        scene: &mut Scene,
        mut ctx: BallTick<'_>,
        damage: &mut Vec<Damage>,
    ) -> bool {
        let now = scene.time;
        let Some(ball) = projectile.ball.as_mut() else {
            return false;
        };
        if let Some(end) = ball.fading {
            let flies = ball.dissolving;
            if now >= end {
                fade_away(projectile, scene);
                return false;
            }
            return !flies || self.fly(projectile, scene, &mut ctx, damage);
        }
        if ball.state == BallState::Held {
            if ball.ramp_at.is_some_and(|at| now >= at) {
                ball.ramp_at = None;
                let seconds = HOLD_RAMP as f32;
                hum(
                    scene,
                    projectile.id,
                    PatchOp::Pitch {
                        pitch: 150.,
                        seconds,
                    },
                );
            }
            carry(projectile, ctx.physics, ctx.dt);
            return true;
        }
        if ball.captured {
            settle(projectile, ctx.world, scene, ctx.dt);
        }
        if !self.fly(projectile, scene, &mut ctx, damage)
            || !self.strike_player(projectile, scene, &ctx, damage)
        {
            return false;
        }
        if projectile.ball.as_ref().is_some_and(Ball::in_field) {
            return true;
        }
        catch(projectile, ctx.world, scene);
        // Whiz audio is not emitted every frame; one nearby pass has
        // the native half-second sound throttle.
        if now >= projectile.next_whiz {
            let near = whiz_near_player(projectile.position, projectile.velocity, ctx.player.0);
            if near {
                sound(scene, projectile, "WhizFlyby");
            }
            projectile.next_whiz = now + if near { 0.5 } else { 0.03 };
        }
        true
    }
    /// The way of this tick: elastic sweeps with hits, impact effects and guidance.
    fn fly(
        &mut self,
        projectile: &mut Projectile,
        scene: &mut Scene,
        ctx: &mut BallTick<'_>,
        damage: &mut Vec<Damage>,
    ) -> bool {
        let mut remaining = ctx.dt;
        let mut excluded: Option<Vec<usize>> = None;
        for attempt in 0..8 {
            let end = projectile.position + projectile.velocity * remaining;
            let Some(hit) = ctx.physics.projectile_sweep(
                projectile.position,
                end,
                ProjectileHull::Sphere(projectile.radius),
                excluded.as_deref().unwrap_or(&projectile.hit_entities),
            ) else {
                projectile.position = end;
                break;
            };
            projectile.position = hit.position;
            let ignored = excluded.get_or_insert_with(|| projectile.hit_entities.clone());
            if !self.bounce(projectile, scene, ctx, (&hit, ignored), damage) {
                return false;
            }
            remaining *= 1. - hit.fraction.clamp(0., 1.);
            if remaining <= 1e-6 || projectile.velocity == Vec3::ZERO {
                break;
            }
            if attempt == 7 {
                self.diagnostics.collision_budget_exhaustions += 1;
            }
        }
        true
    }
    /// VPhysicsCollision. False when the hit is the ball's end.
    fn bounce(
        &mut self,
        projectile: &mut Projectile,
        scene: &mut Scene,
        ctx: &mut BallTick<'_>,
        (hit, excluded): (&ProjectileHit, &mut Vec<usize>),
        damage: &mut Vec<Damage>,
    ) -> bool {
        let world = ctx.world;
        let normal = hit.normal.normalize_or_zero();
        let ball = projectile.ball.as_mut().expect("a combine ball");
        let (in_field, captured) = (ball.in_field(), ball.captured);
        // One that starts in a wall and moves out of it hits nothing.
        if !ball.weapon && projectile.velocity.dot(normal) > 0. {
            projectile.position += normal * 0.25;
            excluded.push(hit.entity);
            return true;
        }
        let entity = world.entities.get(hit.entity);
        let single = ball.max_bounces == -1;
        if let Some(entity) = entity.filter(|e| {
            e.class().starts_with("npc_") && !projectile.hit_entities.contains(&hit.entity)
        }) {
            excluded.push(hit.entity);
            if self.ball_hit_npc(projectile, entity, hit.entity, world, scene, damage) {
                return false;
            }
        }
        if single {
            lost(projectile, scene);
            self.diagnostics.ball_collision_removals += 1;
            return false;
        }
        projectile.position += normal * 0.03125;
        let hittable = entity.is_some_and(ball_hittable_entity);
        if in_field {
            if hittable {
                excluded.push(hit.entity);
            } else {
                self.turn(projectile, world, scene);
            }
            return true;
        }
        let ball = projectile.ball.as_mut().expect("a combine ball");
        ball.speed = ball.speed.max(projectile.velocity.length());
        let speed = if captured {
            projectile.velocity.length()
        } else {
            ball.speed
        };
        ctx.physics.impulse(
            hit.entity,
            projectile.velocity.normalize_or_zero(),
            projectile.mass * projectile.velocity.length() / 39.37,
        );
        // Elastic reflection preserves the reviewed desired speed.
        // Full VPhysics post-collision velocity/materials are absent.
        let reflected = projectile.velocity - 2. * projectile.velocity.dot(normal) * normal;
        if reflected.length_squared() < 1e-6 {
            self.ball_explosion(projectile, scene, false);
            return false;
        }
        projectile.velocity = reflected.normalize() * speed;
        // Movable props/characters return after OnHitEntity;
        // world and non-damageable push brushes dispatch effects.
        if !hittable && !captured {
            self.ball_impact(projectile, normal, (world, scene, ctx.physics));
        }
        true
    }
    /// A ball in its field turns to the other end, or goes out when nothing keeps it.
    fn turn(&mut self, projectile: &mut Projectile, world: &World, scene: &mut Scene) {
        let id = entity_of(projectile.id);
        let ball = projectile.ball.as_mut().expect("a combine ball");
        let Some(spawner) = ball.spawner.filter(|_| ball.bouncing) else {
            projectile.velocity = Vec3::ZERO;
            ball.fading = Some(scene.time + FADE);
            return;
        };
        let target = scene.ball_reflected(world, (spawner, id), ball.forward);
        ball.forward = !ball.forward;
        let way = (target - projectile.position).normalize_or(Vec3::Z);
        projectile.velocity = way * ball.speed;
    }
    /// DoImpactEffect, then at most four times a second the turn toward an enemy.
    fn ball_impact(
        &mut self,
        projectile: &mut Projectile,
        normal: Vec3,
        (world, scene, physics): (&World, &mut Scene, &Physics),
    ) {
        let now = scene.time;
        self.effect(Effect {
            id: 0,
            magnitude: 0.,
            kind: EffectKind::BallImpact,
            position: projectile.position,
            normal,
            at: now,
            radius: 16.,
        });
        sound(scene, projectile, "Impact");
        if now - projectile.last_bounce < 0.25 {
            return;
        }
        projectile.last_bounce = now;
        self.diagnostics.ball_bounces += 1;
        guide_ball(projectile, world, scene, physics);
        let ball = projectile.ball.as_mut().expect("a combine ball");
        ball.bounces += 1;
        let out = ball.state == BallState::Launched
            && ball.max_bounces != 0
            && ball.bounces >= ball.max_bounces;
        if out && !ball.spent {
            ball.spent = true;
            projectile.expires_at = Some(now + 0.5);
        }
    }
    /// A launcher's ball against the player's box. False when that is its end.
    fn strike_player(
        &mut self,
        projectile: &mut Projectile,
        scene: &mut Scene,
        ctx: &BallTick<'_>,
        damage: &mut Vec<Damage>,
    ) -> bool {
        let ball = projectile.ball.as_mut().expect("a combine ball");
        if !ball.holds_player_off() {
            return true;
        }
        let (low, high) = super::detonation::player_bounds(ctx.player.0, ctx.player.1);
        let way = projectile.position - projectile.previous_position;
        let reach = projectile.radius;
        let near = (0..=4)
            .map(|i| projectile.previous_position + way * (i as f32 / 4.))
            .find(|at| at.distance(at.clamp(low, high)) < reach);
        let Some(at) = near else {
            return true;
        };
        if scene.time >= ball.next_player_hit {
            ball.next_player_hit = scene.time + 0.1;
            damage.push(Damage {
                target: DamageTarget::Player,
                amount: scene.skill.get("sk_npc_dmg_combineball", 15.),
                kind: crate::player_damage::DMG_DISSOLVE,
                dissolve: false,
                direction: projectile.velocity.normalize_or_zero(),
                origin: at,
                attacker: Attacker::None,
            });
            sound(scene, projectile, "KillImpact");
        }
        let ball = projectile.ball.as_mut().expect("a combine ball");
        if ball.max_bounces == -1 {
            lost(projectile, scene);
            return false;
        }
        let away = (at - (low + high) * 0.5).normalize_or(Vec3::Z);
        if projectile.velocity.dot(away) < 0. {
            projectile.velocity -= 2. * projectile.velocity.dot(away) * away;
        }
        true
    }
    fn ball_hit_npc(
        &mut self,
        projectile: &mut Projectile,
        entity: &modkit_core::Entity,
        id: usize,
        world: &World,
        scene: &mut Scene,
        damage: &mut Vec<Damage>,
    ) -> bool {
        if entity.class() == "npc_strider" {
            self.ball_explosion(projectile, scene, false);
            return true;
        }
        let filtered = scene.passes_damage_filter(
            world,
            id,
            projectile.owner,
            crate::player_damage::DMG_DISSOLVE,
        );
        let passive =
            scene.globals.is_on("gordon_precriminal") || scene.globals.is_on("citizens_passive");
        if filtered && ball_dissolves(world, entity.class(), projectile.owner, passive) {
            projectile.hit_entities.push(id);
            damage.push(Damage {
                target: DamageTarget::Entity(id),
                amount: 0.,
                kind: crate::player_damage::DMG_DISSOLVE,
                dissolve: true,
                direction: projectile.velocity.normalize_or_zero(),
                origin: projectile.position,
                attacker: projectile.owner,
            });
            projectile.struck_entity = true;
            sound(scene, projectile, "KillImpact");
        }
        false
    }
    /// DoExplosion: its generator hears of it, and unless its bounces were used up it goes with
    /// a bang that shakes the view.
    pub(super) fn ball_explosion(
        &mut self,
        projectile: &Projectile,
        scene: &mut Scene,
        expired: bool,
    ) {
        if expired {
            self.diagnostics.ball_expirations += 1;
        } else {
            self.diagnostics.ball_collision_removals += 1;
        }
        lost(projectile, scene);
        let spent = projectile.ball.as_ref().is_some_and(|b| b.spent);
        self.effect(Effect {
            id: 0,
            magnitude: 0.,
            kind: if spent {
                EffectKind::BallFizzle
            } else {
                EffectKind::BallExplosion
            },
            position: projectile.position,
            normal: Vec3::Z,
            at: scene.time,
            radius: projectile.radius,
        });
        if !spent {
            // Weapon balls expire with effects, not radial blast damage.
            sound(scene, projectile, "Explosion");
            let (feet, now) = (scene.player_feet(), scene.time);
            scene.shakes.start(projectile.position, SHAKE, feet, now);
        }
    }
}

/// A held object's audio belongs to its emitter, independently of any spawner.
pub(super) fn stop_hum(projectile: &Projectile, scene: &mut Scene) {
    if projectile
        .ball
        .as_ref()
        .is_some_and(|ball| ball.state == BallState::Held)
    {
        hum(scene, projectile.id, PatchOp::Destroy);
    }
}

/// NotifySpawnerOfRemoval, and the hum of one that was in the gun.
fn lost(projectile: &Projectile, scene: &mut Scene) {
    stop_hum(projectile, scene);
    let Some(ball) = &projectile.ball else {
        return;
    };
    if let Some(spawner) = ball.spawner {
        scene.combine_balls.lost(spawner, scene.time);
    }
}

/// DieThink: a new one follows at once. Of one that dissolved only the episodes tell its generator
/// (UpdateOnRemove).
fn fade_away(projectile: &Projectile, scene: &mut Scene) {
    stop_hum(projectile, scene);
    let Some(ball) = &projectile.ball else {
        return;
    };
    let Some(spawner) = ball.spawner else {
        return;
    };
    if scene.combine_balls.episodic && (ball.in_field() || ball.dissolving) {
        scene.ball_grabbed(spawner, entity_of(projectile.id));
    }
    if !ball.dissolving {
        scene.combine_balls.faded(spawner, scene.time);
    } else if scene.combine_balls.episodic {
        scene.combine_balls.lost(spawner, scene.time);
    }
}

/// A held ball goes where the gun wants it, along what is in its way.
fn carry(projectile: &mut Projectile, physics: &Physics, dt: f32) {
    let mut way = projectile.velocity * dt;
    for _ in 0..3 {
        let from = projectile.position;
        let hull = ProjectileHull::Sphere(projectile.radius);
        let Some(hit) = physics.projectile_sweep(from, from + way, hull, &[]) else {
            projectile.position += way;
            return;
        };
        let normal = hit.normal.normalize_or_zero();
        projectile.position = hit.position + normal * 0.03125;
        way *= 1. - hit.fraction.clamp(0., 1.);
        way -= way.dot(normal).min(0.) * normal;
    }
}

/// CaptureThink: the generator that caught a ball brakes it, then sends it on its way.
fn settle(projectile: &mut Projectile, world: &World, scene: &mut Scene, dt: f32) {
    projectile.velocity *= CAPTURE_DAMPING.powf(dt / 0.01);
    if projectile.velocity.length() > CAPTURE_SPEED {
        return;
    }
    let ball = projectile.ball.as_mut().expect("a combine ball");
    let Some(spawner) = ball.spawner else {
        return;
    };
    ball.captured = false;
    ball.state = BallState::InField;
    ball.grabbed = false;
    ball.forward = true;
    ball.spent = false;
    projectile.expires_at = None;
    projectile.velocity = scene.ball_replaced(world, spawner, projectile.position);
    ball.speed = projectile.velocity.length();
}

/// GrabBallTouch: a generator with room takes in a loose ball that touches it.
fn catch(projectile: &mut Projectile, world: &World, scene: &mut Scene) {
    let id = entity_of(projectile.id);
    let ball = projectile.ball.as_mut().expect("a combine ball");
    if ball.weapon || ball.captured {
        return;
    }
    let seen = Seen {
        entity: id,
        position: projectile.position,
        previous: projectile.previous_position,
        radius: projectile.radius,
        state: ball.state,
        from_npc: false,
        solid: true,
    };
    let Some(spawner) = scene.ball_catcher(world, &seen, ball.left_at) else {
        return;
    };
    if let Some(old) = ball.spawner.replace(spawner) {
        scene.combine_balls.lost(old, scene.time);
    }
    ball.captured = true;
    ball.bouncing = true;
    projectile.owner = Attacker::None;
    scene.ball_reinserted(spawner, id);
}

/// OnPhysGunPickup, OnPhysGunDrop and the inputs.
fn obey(projectile: &mut Projectile, order: Order, scene: &mut Scene) {
    let (id, now) = (projectile.id, scene.time);
    let ball = projectile.ball.as_mut().expect("a combine ball");
    if ball.fading.is_some() && order != Order::Kill {
        return;
    }
    if matches!(order, Order::Grab | Order::Punt(_)) {
        ball.max_bounces = ball.max_bounces.max(0);
        if !std::mem::replace(&mut ball.grabbed, true) {
            if let Some(spawner) = ball.spawner {
                scene.ball_grabbed(spawner, entity_of(id));
            }
        }
        ball.captured = false;
        ball.weapon = false;
        projectile.owner = Attacker::Player;
        projectile.hit_entities.clear();
    }
    match order {
        Order::Grab => {
            ball.set_state(BallState::Held, now);
            let easy = scene.combine_balls.episodic && scene.skill.level == 1;
            let time = if easy { HOLD_TIME_EASY } else { HOLD_TIME };
            projectile.expires_at = Some(now + time);
            ball.ramp_at = Some(now + time - HOLD_RAMP);
            projectile.velocity = Vec3::ZERO;
            let (volume, pitch) = (1., 100.);
            hum(scene, id, PatchOp::Play { volume, pitch });
        }
        Order::Carry(velocity) if ball.state == BallState::Held => projectile.velocity = velocity,
        Order::Punt(push) => {
            ball.speed = projectile.velocity.length();
            projectile.velocity += push;
            launched(projectile, scene);
        }
        Order::Drop(forward) if ball.state == BallState::Held => {
            ball.speed = THROWN_SPEED;
            let mut off = || scene.random_range(-55., 56.).floor().min(55.).to_radians();
            let (pitch, yaw) = (off(), off());
            let flat = forward.truncate().length();
            let pitch = (-forward.z).atan2(flat) + pitch;
            let yaw = forward.y.atan2(forward.x) + yaw;
            let way = glam::Quat::from_rotation_z(yaw) * glam::Quat::from_rotation_y(pitch);
            projectile.velocity = way * Vec3::X * THROWN_SPEED;
            launched(projectile, scene);
        }
        Order::Launch(velocity) if ball.state == BallState::Held => {
            ball.speed = THROWN_SPEED;
            projectile.velocity = velocity;
            launched(projectile, scene);
        }
        Order::Push(velocity) => projectile.velocity += velocity,
        Order::Kill => {
            lost(projectile, scene);
            projectile.radius = 0.;
        }
        Order::Explode => projectile.expires_at = Some(now),
        Order::Fade => {
            projectile.velocity = Vec3::ZERO;
            ball.fading = Some(now + FADE);
        }
        Order::Dissolve => {
            ball.dissolving = true;
            ball.fading = Some(now + DISSOLVE);
        }
        Order::Carry(_) | Order::Drop(_) | Order::Launch(_) => {}
    }
}

/// SetBallAsLaunched.
fn launched(projectile: &mut Projectile, scene: &mut Scene) {
    let now = scene.time;
    stop_hum(projectile, scene);
    let ball = projectile.ball.as_mut().expect("a combine ball");
    ball.set_state(BallState::Thrown, now);
    ball.ramp_at = None;
    projectile.expires_at = Some(now + LIFETIME);
    projectile.next_whiz = now;
    sound(scene, projectile, "Launch");
}

/// CPropCombineBall::IsAttractiveTarget for a player's ball: not striders, nor the
/// player's allies (CLASS_PLAYER_ALLY / _VITAL); passive citizens still attract it.
fn ball_attracted(class: &str, citizens_passive: bool) -> bool {
    use crate::ai::relationships::{classify, Class};
    class != "npc_strider"
        && !matches!(
            classify(class, citizens_passive),
            Class::Player | Class::PlayerAlly | Class::PlayerAllyVital
        )
}
/// CPropCombineBall::OnHitEntity for a player's ball: no hit on an NPC whose
/// IRelationType toward the owner (the player) is D_LI; otherwise DissolveEntity, which
/// refuses EFL_NO_DISSOLVE (set in Spawn by every citizen, Alyx, Barney, Breen, Eli,
/// Kleiner, Mossman, the G-Man, scanners, manhacks, rollermines, turrets, gunships,
/// antlion guards and bullseyes; SDK 2013 hl2/npc_*.cpp). The ball bounces either way.
/// F4 per-spawn allegiance is not consulted here yet.
/// CPropCombineBall::OnHitEntity's bShouldHit: the struck character's disposition toward
/// the ball's owner is not D_LI (balls never dissolve the owner's friends).
pub(super) fn ball_dissolves(
    world: &World,
    class: &str,
    owner: Attacker,
    citizens_passive: bool,
) -> bool {
    use crate::ai::relationships::{classify, Class, Disposition, Relationships};
    const NO_DISSOLVE: &[&str] = &[
        "npc_citizen",
        "npc_alyx",
        "npc_barney",
        "npc_breen",
        "npc_eli",
        "npc_kleiner",
        "npc_mossman",
        "npc_gman",
        "npc_fisherman",
        "npc_cscanner",
        "npc_clawscanner",
        "npc_manhack",
        "npc_rollermine",
        "npc_turret_floor",
        "npc_turret_ceiling",
        "npc_turret_ground",
        "npc_combinegunship",
        "npc_antlionguard",
        "npc_bullseye",
        "npc_strider",
    ];
    if NO_DISSOLVE.contains(&class) {
        return false;
    }
    let subject = classify(class, citizens_passive);
    let owner = match owner {
        Attacker::Player => Class::Player,
        Attacker::Entity(id) => world
            .entities
            .get(id)
            .map_or(Class::None, |e| classify(e.class(), citizens_passive)),
        Attacker::None => Class::None,
    };
    subject == Class::None
        || owner == Class::None
        || Relationships::default().get(subject, owner).0 != Disposition::LI
}
fn ball_hittable_entity(entity: &modkit_core::Entity) -> bool {
    let push = matches!(
        entity.class(),
        "func_door"
            | "func_door_rotating"
            | "func_movelinear"
            | "func_rotating"
            | "func_brush"
            | "func_wall"
            | "func_wall_toggle"
            | "prop_door_rotating"
    );
    !push
        || entity
            .get("health")
            .and_then(|value| value.parse::<f32>().ok())
            .is_some_and(|health| health > 0.)
}
pub(super) fn whiz_near_player(position: Vec3, velocity: Vec3, player_feet: Vec3) -> bool {
    let delta = player_feet - position;
    // Native WhizSoundThink uses a normalized target direction dotted with
    // velocity, then distance to the next two Source ticks, not an origin sphere.
    if delta.normalize_or_zero().dot(velocity) <= 0.5 {
        return false;
    }
    let segment = velocity * 0.03;
    let along = (delta.dot(segment) / segment.length_squared().max(1e-6)).clamp(0., 1.);
    player_feet.distance(position + segment * along) < 200.
}
fn guide_ball(projectile: &mut Projectile, world: &World, scene: &Scene, physics: &Physics) {
    let direction = projectile.velocity.normalize_or_zero();
    let mut best = None;
    for (id, entity) in world.entities.iter().enumerate() {
        if !entity.class().starts_with("npc_")
            || !ball_attracted(
                entity.class(),
                scene.globals.is_on("gordon_precriminal")
                    || scene.globals.is_on("citizens_passive"),
            )
            || scene.states[id].killed
            || !scene.states[id].visible
        {
            continue;
        }
        let target = scene.states[id].origin + Vec3::Z * 36.;
        let delta = target - projectile.position;
        let distance = delta.length();
        let dot = direction.dot(delta.normalize_or_zero());
        let attractive = if projectile.struck_entity {
            distance <= 512. && dot > 0.
        } else {
            distance <= 2048. && dot > 0.966
        };
        if attractive
            && physics
                .projectile_ray(projectile.position, target, &[id])
                .is_none()
            && best.is_none_or(|(_, old)| distance < old)
        {
            best = Some((delta, distance));
        }
    }
    if let Some((delta, _)) = best {
        projectile.velocity = delta.normalize_or_zero() * projectile.velocity.length();
    }
}
