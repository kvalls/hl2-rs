//! grenade_helicopter, the bombs of the hunter-chopper (SDK hl2/npc_attackchopper.cpp,
//! CGrenadeHelicopter): they fall and roll as physics objects, wake at the first thing they touch
//! or in water, ping for two and a half seconds and go off. A body or a loose prop sets them off
//! at once.

use super::{Ballistics, Damage, Projectile, ProjectileKind, ProjectileSpawn, Projectiles};
use crate::ai::attack_helicopter::fleet::Drop;
use crate::entities::Scene;
use crate::physics::{projectile_entity, Physics, ProjectileHull};
use crate::sounds::{projectile_emitter, PatchOp, SoundRequest};
use glam::Vec3;
use modkit_core::movement::CollisionWorld;
use modkit_core::World;
use serde::Serialize;

pub const MODEL: &str = "models/combine_helicopter/helicopter_bomb01.mdl";
/// Half the model's hull.
pub const RADIUS: f32 = 16.;
pub const PING: &str = "NPC_AttackHelicopterGrenade.Ping";
/// BOMB_LIFETIME, and BOMB_RAMP_SOUND_TIME before its end the ping rises to this pitch.
const LIFETIME: f64 = 2.5;
const RAMP_TIME: f64 = 1.;
const RAMP_PITCH: f32 = 140.;
/// GetShakeAmplitude 25, over twice the blast's radius.
const SHAKE: (f32, f32, f32) = (25., 150., 1.);
/// sv_gravity, and the lift of the water on all of it over its weight: the .phy's 35 kg of wood
/// float with seven tenths under water.
const GRAVITY: f32 = 600.;
const LIFT: f32 = 1. / 0.7;
/// Water stops it within units: half its density over the body's own, for a ball this wide.
const WATER_STOP: f32 = 5.3;
/// What damps its bobbing, a second.
const WATER_DRAG: f32 = 2.;
/// A jump of its speed that no fall gives: it hit something.
const BUMP: f32 = 40.;

/// World::model_physics key of its solid.
pub fn key() -> String {
    format!("{MODEL}#0")
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Bomb {
    /// One of a bullrush's rows: it makes no sound.
    mega: bool,
    /// m_bExplodeOnContact.
    contact: bool,
    /// When it goes off, once awake.
    ends: Option<f64>,
    rising: bool,
}

/// What a bomb meets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meets {
    Nothing,
    /// The world and what stands fast in it.
    Ground,
    /// A body or a loose prop (ExplodeConcussion).
    Target,
}

/// Whether a box of its size around it meets the player's.
fn meets_player(at: Vec3, (feet, ducked): (Vec3, bool)) -> bool {
    let height = if ducked { 36. } else { 72. };
    let (mins, maxs) = (
        feet - Vec3::new(16., 16., 0.),
        feet + Vec3::new(16., 16., height),
    );
    at.distance(at.clamp(mins, maxs)) <= RADIUS
}

/// What it runs into from where it was.
fn meets(p: &Projectile, world: &World, scene: &Scene, physics: &Physics, dt: f32) -> Meets {
    let id = projectile_entity(p.id);
    let passed = [id, p.npc_owner().unwrap_or(id)];
    let end = p.position + p.velocity * dt;
    let hull = ProjectileHull::Sphere(RADIUS + 1.);
    let Some(hit) = physics.projectile_sweep(p.previous_position, end, hull, &passed) else {
        return Meets::Nothing;
    };
    let class = world.entities.get(hit.entity).map_or("", |e| e.class());
    let lives = scene.states.get(hit.entity).is_some_and(|s| !s.dead());
    let loose = class.starts_with("prop_physics") || class == "func_physbox";
    if class.starts_with("npc_") && lives || loose {
        Meets::Target
    } else {
        Meets::Ground
    }
}

/// How much of it is under water, from none to all.
fn submerged(at: Vec3, physics: &Physics) -> f32 {
    const PROBES: usize = 8;
    let wet = (0..PROBES).filter(|i| {
        let up = (*i as f32 + 0.5) / PROBES as f32 * 2. - 1.;
        physics.liquid(at + Vec3::Z * up * RADIUS).is_some()
    });
    wet.count() as f32 / PROBES as f32
}

impl Projectiles {
    /// The bombs the choppers let go this tick.
    pub(super) fn take_drops(&mut self, scene: &mut Scene) {
        for drop in std::mem::take(&mut scene.parts.helicopters.dropped) {
            self.drop_bomb(&drop, scene);
        }
    }

    fn drop_bomb(&mut self, drop: &Drop, scene: &mut Scene) {
        let blast = Ballistics {
            damage: scene.skill.get("sk_helicopter_grenadedamage", 25.),
            radius: scene.skill.get("sk_helicopter_grenaderadius", 275.),
            mass: 0.,
            lifetime: 0.,
        };
        let kind = ProjectileKind::ChopperBomb;
        let launch = ProjectileSpawn::basic(kind, drop.from, drop.velocity, scene.time, blast);
        if self.spawn_npc(launch, drop.chopper, scene).is_none() {
            return;
        }
        if let Some(projectile) = self.active.last_mut() {
            projectile.bomb = Some(Bomb {
                mega: drop.mega,
                contact: drop.contact,
                ends: None,
                rising: false,
            });
        }
    }

    /// One tick of a bomb; true once it went off.
    pub(super) fn tick_bomb(
        &mut self,
        projectile: &mut Projectile,
        (world, scene, physics): (&World, &mut Scene, &mut Physics),
        player: (Vec3, bool),
        dt: f32,
        damage: &mut Vec<Damage>,
    ) -> bool {
        let Some(mut bomb) = projectile.bomb else {
            return false;
        };
        let (bumped, wet) = follow_body(projectile, world, physics, dt);
        let now = scene.time;
        let meets = if meets_player(projectile.position, player) {
            Meets::Target
        } else {
            meets(projectile, world, scene, physics, dt)
        };
        let touches = meets != Meets::Nothing || bumped;
        if touches || wet > 0. {
            wake(&mut bomb, projectile, scene);
        }
        rise(&mut bomb, projectile, scene);
        projectile.bomb = Some(bomb);
        let over = bomb.ends.is_some_and(|at| now + 1e-6 >= at);
        if !over && meets != Meets::Target && !(bomb.contact && touches) {
            return false;
        }
        stop_ping(projectile, scene);
        self.blow_up(projectile, (world, scene, physics), player, damage);
        true
    }

    /// DoExplosion: its owner's blast, which only that chopper itself does not feel, and a shake
    /// twice as wide.
    fn blow_up(
        &mut self,
        projectile: &Projectile,
        (world, scene, physics): (&World, &mut Scene, &mut Physics),
        player: (Vec3, bool),
        damage: &mut Vec<Damage>,
    ) {
        self.explode(projectile, (world, &mut *scene, physics), player, damage);
        let (amplitude, frequency, duration) = SHAKE;
        let shake = (amplitude, frequency, duration, projectile.radius * 2.);
        scene
            .shakes
            .start(projectile.position, shake, player.0, scene.time);
    }
}

/// Silence an active loop on detonation or any other removal.
pub(super) fn stop_ping(p: &Projectile, scene: &mut Scene) {
    if p.bomb.is_some_and(|bomb| bomb.ends.is_some() && !bomb.mega) {
        let emitter = projectile_emitter(p.id);
        scene
            .sounds
            .push(SoundRequest::patch(PING, emitter, PatchOp::Destroy));
    }
}

/// Return the impact flag and the submerged fraction sampled for buoyancy.
fn follow_body(p: &mut Projectile, world: &World, physics: &mut Physics, dt: f32) -> (bool, f32) {
    let body = *p.body.get_or_insert_with(|| {
        let turn = crate::physics::angles(p.angles);
        let half = Vec3::splat(RADIUS);
        let spin = p.angular_velocity;
        let body =
            physics.add_projectile_body(world, &key(), half, p.position, turn, p.velocity, spin);
        physics.bind_projectile_entity(body, projectile_entity(p.id));
        body
    });
    let Some(state) = physics.body_state(body) else {
        return (false, submerged(p.position, physics));
    };
    let falls = p.velocity - Vec3::Z * GRAVITY * dt;
    let bumped =
        state.velocity.distance(falls) > BUMP && state.velocity.distance(p.velocity) > BUMP;
    p.position = state.position;
    p.velocity = state.velocity;
    p.angles = super::quat_angles(state.rotation);
    p.angular_velocity = state.local_angular_degrees;
    let wet = submerged(p.position, physics);
    if wet > 0. {
        let drag = WATER_DRAG + p.velocity.length() / WATER_STOP;
        let slowed = 1. / (1. + drag * wet * dt);
        p.velocity = (p.velocity + Vec3::Z * GRAVITY * LIFT * wet * dt) * slowed;
        physics.set_body_velocity(body, p.velocity, p.angular_velocity * slowed);
    }
    (bumped, wet)
}

/// BecomeActive.
fn wake(bomb: &mut Bomb, p: &Projectile, scene: &mut Scene) {
    if bomb.ends.is_some() {
        return;
    }
    bomb.ends = Some(scene.time + LIFETIME);
    if !bomb.mega {
        let (volume, pitch) = (1., 100.);
        ping(p, scene, PatchOp::Play { volume, pitch });
    }
}

/// RampSoundThink.
fn rise(bomb: &mut Bomb, p: &Projectile, scene: &mut Scene) {
    let due = bomb.ends.is_some_and(|at| scene.time >= at - RAMP_TIME);
    if due && !bomb.mega && !std::mem::replace(&mut bomb.rising, true) {
        let (pitch, seconds) = (RAMP_PITCH, RAMP_TIME as f32);
        ping(p, scene, PatchOp::Pitch { pitch, seconds });
    }
}

fn ping(p: &Projectile, scene: &mut Scene, op: PatchOp) {
    scene.sounds.push(SoundRequest {
        origin: Some(p.position),
        ..SoundRequest::patch(PING, projectile_emitter(p.id), op)
    });
}

#[cfg(test)]
mod tests {
    use super::super::{Attacker, DamageTarget};
    use super::*;
    use modkit_core::{Brush, Entity, Plane};

    fn block(contents: u32, low: Vec3, high: Vec3) -> Brush {
        let side = |normal: Vec3, distance: f32| Plane { normal, distance };
        Brush {
            contents,
            planes: vec![
                side(Vec3::X, high.x),
                side(-Vec3::X, -low.x),
                side(Vec3::Y, high.y),
                side(-Vec3::Y, -low.y),
                side(Vec3::Z, high.z),
                side(-Vec3::Z, -low.z),
            ],
        }
    }

    /// A floor at 0 and a chopper; with `water`, that deep over the floor.
    fn world(water: f32) -> World {
        let wide = 2000.;
        let low = Vec3::new(-wide, -wide, -64.);
        let mut world = World {
            brushes: vec![block(1, low, Vec3::new(wide, wide, 0.))],
            entities: vec![Entity {
                properties: vec![
                    ("classname".into(), "npc_helicopter".into()),
                    ("origin".into(), "0 0 900".into()),
                ],
            }],
            ..Default::default()
        };
        // Weights as in the model's .phy; the shape is a box.
        world.model_physics.insert(
            key(),
            modkit_core::PhysicsSolid {
                mass: 35.,
                damping: 0.01,
                rotdamping: 2.,
                ..Default::default()
            },
        );
        if water > 0. {
            let (low, high) = (low.with_z(0.), Vec3::new(wide, wide, water));
            world.water_brushes = vec![block(modkit_core::CONTENTS_LIQUID, low, high)];
        }
        world
    }

    struct Run {
        world: World,
        scene: Scene,
        physics: Physics,
        projectiles: Projectiles,
        damage: Vec<Damage>,
        player: Vec3,
    }
    impl Run {
        fn new(world: World, drop: Drop) -> Self {
            let mut scene = Scene::new(&world);
            scene.parts.helicopters.dropped.push(drop);
            Self {
                physics: Physics::new(&world),
                scene,
                projectiles: Projectiles::default(),
                damage: Vec::new(),
                player: Vec3::new(1500., 0., 0.),
                world,
            }
        }
        /// Until it goes off: when it woke and when it ended.
        fn run(&mut self, seconds: f64) -> (Option<f64>, Option<f64>) {
            let (mut woke, mut ended) = (None, None);
            for _ in 0..(seconds / 0.015) as usize {
                self.scene.time += 0.015;
                let (world, scene) = (&self.world, &mut self.scene);
                self.damage.extend(self.projectiles.tick(
                    world,
                    scene,
                    &mut self.physics,
                    self.player,
                    false,
                    0.015,
                ));
                self.physics.tick(0.015);
                let bomb = self.projectiles.active.first().and_then(|p| p.bomb);
                let now = self.scene.time;
                woke = woke.or(bomb.and_then(|b| b.ends).map(|_| now));
                if self.projectiles.active.is_empty() {
                    ended = Some(now);
                    break;
                }
            }
            (woke, ended)
        }
    }

    fn drop() -> Drop {
        Drop {
            chopper: 0,
            from: Vec3::Z * 600.,
            velocity: Vec3::X * 100.,
            mega: false,
            contact: false,
        }
    }

    #[test]
    fn first_tick_contact_releases_only_the_finished_body() {
        let hit = Drop {
            from: Vec3::Z * 40.,
            ..drop()
        };
        let mut r = Run::new(world(0.), hit);
        r.player = Vec3::ZERO;
        r.scene.parts.helicopters.dropped.push(drop());
        r.projectiles.take_drops(&mut r.scene);
        let ids = r
            .projectiles
            .active
            .iter()
            .map(|p| projectile_entity(p.id))
            .collect::<Vec<_>>();
        assert_eq!(ids.len(), 2);
        assert!(r.projectiles.active.iter().all(|p| p.body.is_none()));
        r.run(0.015);
        assert_eq!(r.projectiles.active.len(), 1);
        assert!(
            r.physics.entity_body(ids[0]).is_none(),
            "immediate hit left its collider behind"
        );
        let survivor = r.projectiles.active[0]
            .body
            .expect("the other body still falls");
        assert_eq!(r.physics.entity_body(ids[1]), Some(survivor));
        r.run(8.);
        assert!(r.projectiles.active.is_empty());
        assert!(r.physics.entity_body(ids[1]).is_none());
        assert!(r.physics.body_state(survivor).is_none());
    }

    #[test]
    fn leaving_the_world_stops_an_active_ping_once_and_silent_drops_stay_silent() {
        for mega in [false, true] {
            let mut r = Run::new(world(300.), Drop { mega, ..drop() });
            let (woke, ended) = r.run(1.3);
            assert!(woke.is_some() && ended.is_none());
            let p = &mut r.projectiles.active[0];
            let body = p.body.unwrap();
            let emitter = projectile_emitter(p.id);
            p.position.x = 17000.;
            r.run(0.015);
            r.run(0.015);
            assert_eq!(r.projectiles.diagnostics.out_of_world, 1);
            assert!(r.physics.body_state(body).is_none());
            let pings: Vec<_> = r
                .scene
                .sounds
                .iter()
                .filter(|s| s.name == PING)
                .map(|s| {
                    assert_eq!(s.emitter, Some(emitter));
                    s.patch.expect("loop control")
                })
                .collect();
            if mega {
                assert!(pings.is_empty());
            } else {
                assert!(
                    matches!(pings.as_slice(), [PatchOp::Play { .. }, PatchOp::Destroy]),
                    "{pings:?}"
                );
            }
        }
    }

    #[test]
    fn it_wakes_on_the_ground_and_goes_off_two_and_a_half_seconds_later() {
        let mut r = Run::new(world(0.), drop());
        let (woke, ended) = r.run(8.);
        let (woke, ended) = (woke.expect("woke"), ended.expect("ended"));
        // 584 units down under 600 units a second squared.
        assert!((1.3..1.5).contains(&woke), "{woke}");
        assert!((ended - woke - 2.5).abs() < 0.05, "{woke} {ended}");
        let pings: Vec<_> = (r.scene.sounds.iter())
            .filter(|s| s.name == PING)
            .filter_map(|s| s.patch)
            .collect();
        assert!(matches!(pings[0], PatchOp::Play { .. }));
        assert_eq!(
            pings[1],
            PatchOp::Pitch {
                pitch: 140.,
                seconds: 1.
            }
        );
        assert_eq!(pings[2], PatchOp::Destroy);
        assert!(r.damage.iter().all(|d| d.attacker == Attacker::Entity(0)));
    }

    #[test]
    fn it_goes_off_at_once_on_a_player_and_with_contact_on_the_ground() {
        let mut r = Run::new(world(0.), drop());
        r.player = Vec3::new(130., 0., 0.);
        let (_, ended) = r.run(8.);
        assert!(ended.expect("ended") < 1.4);
        let hurt = |d: &Damage| d.target == DamageTarget::Player && d.amount > 20.;
        assert!(r.damage.iter().any(hurt), "{:?}", r.damage);
        let contact = Drop {
            contact: true,
            ..drop()
        };
        let (_, ended) = Run::new(world(0.), contact).run(8.);
        assert!(ended.expect("ended") < 1.5);
    }

    #[test]
    fn it_wakes_in_water_and_floats() {
        let mut r = Run::new(world(300.), drop());
        let (woke, ended) = r.run(3.);
        assert!((0.9..1.1).contains(&woke.expect("woke")), "{woke:?}");
        assert_eq!(ended, None);
        let z = r.projectiles.active[0].position.z;
        assert!((270. ..310.).contains(&z), "{z}");
    }
}
