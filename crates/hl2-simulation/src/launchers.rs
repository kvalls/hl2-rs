//! `npc_launcher` (Source SDK `game/server/hl2/npc_launcher.cpp`): an
//! invisible point that fires path-following missiles (`CGrenadePathfollower`)
//! along `path_corner` chains. Inputs queue on `Scene::launcher_inputs` and
//! run in [`tick`]; missile spawns queue on `Scene::launcher_shots` for the
//! host's projectile spawn. Explicit enemies take precedence over hostile
//! map relationships. Launch smoke and trails are deferred (docs/DESIGN.md).
use crate::ai::{relationships::Disposition, runtime::AiRuntime};
use crate::entities::{named, number, Scene};
use crate::projectiles::{ProjectileKind, ProjectileSpawn};
use crate::sounds::channels;
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

/// SF_LAUNCHER_CHECK_LOS (npc_launcher.cpp).
const SF_LAUNCHER_CHECK_LOS: u32 = 1 << 16;
/// LAUNCHER_REST_TIME: the post-launch rest before the next shot (seconds).
const REST_TIME: f64 = 3.0;
/// GRENADE_PF_TOLERANCE: path-corner advance radius (grenade_pathfollower.cpp).
const CORNER_TOLERANCE: f32 = 300.0;

/// A launcher has CLASS_NONE. Only authored hostility supplies automatic targets.
pub struct Targets<'a> {
    pub physics: &'a crate::physics::Physics,
    pub ai: &'a AiRuntime,
    pub player: Option<Vec3>,
}

impl Targets<'_> {
    fn acquire(&self, scene: &Scene, id: usize, launcher: &Launcher) -> Option<usize> {
        let origin = scene.states[id].origin;
        let from = origin + Vec3::Z * (0.2 * launcher.launch_speed);
        self.ai
            .relationship_overrides
            .range((id, 0)..=(id, usize::MAX))
            .filter_map(|(&(_, target), disposition)| {
                if *disposition != Disposition::HT || target == id {
                    return None;
                }
                let to = if target == usize::MAX {
                    if scene.player_dead || scene.player_noclip || self.ai.ignore_player {
                        return None;
                    }
                    self.player?
                } else {
                    let state = scene.states.get(target)?;
                    if !state.collides()
                        || state.ai_sleeping
                        || !self.ai.actors.contains_key(&target)
                    {
                        return None;
                    }
                    state.origin
                };
                let distance = origin.distance(to);
                if !(launcher.min_range..=launcher.max_range).contains(&distance) {
                    return None;
                }
                if launcher.check_los {
                    let delta = to - from;
                    // The player sentinel also represents world hits. Never exclude it.
                    let ignored = if target == usize::MAX {
                        &[][..]
                    } else {
                        std::slice::from_ref(&target)
                    };
                    if self
                        .physics
                        .bullet_ray(from, delta.try_normalize()?, delta.length(), ignored)
                        .is_some_and(|hit| hit.position.distance(to) > 0.01)
                    {
                        return None;
                    }
                }
                Some((target, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Diagnostics {
    pub launched: u32,
    pub missing_path: u32,
}

#[derive(Clone)]
struct Launcher {
    on: bool,
    check_los: bool,
    enemy: Option<usize>,
    next_attack: f64,
    next_think: f64,
    missile_model: String,
    launch_sound: String,
    fly_sound: String,
    path_corner: Option<String>,
    launch_delay: f64,
    launch_speed: f32,
    min_range: f32,
    max_range: f32,
    damage: f32,
    damage_radius: f32,
    smoke_launch: bool,
    homing_strength: f32,
    homing_delay: f32,
    homing_ramp_up: f32,
    homing_duration: f32,
    homing_ramp_down: f32,
    homing_speed: f32,
    gravity_scale: f32,
    spin_magnitude: f32,
    spin_speed: f32,
}

/// All `npc_launcher` states by entity id.
#[derive(Default)]
pub struct Launchers {
    launchers: BTreeMap<usize, Launcher>,
    pub diagnostics: Diagnostics,
}

impl Launchers {
    pub(crate) fn spawn_one(&mut self, world: &World, id: usize) {
        let e = &world.entities[id];
        let flags = number(e, "spawnflags", 0.) as u32;
        let text = |key: &str| {
            e.get(key)
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_owned)
        };
        self.launchers.insert(
            id,
            Launcher {
                on: number(e, "StartOn", 0.) != 0.,
                check_los: flags & SF_LAUNCHER_CHECK_LOS != 0,
                enemy: None,
                next_attack: 0.,
                next_think: 0.,
                missile_model: missile_model(e),
                launch_sound: text("LaunchSound").unwrap_or_default(),
                fly_sound: text("FlySound").unwrap_or_default(),
                path_corner: text("PathCornerName"),
                launch_delay: f64::from(number(e, "LaunchDelay", 0.)),
                launch_speed: number(e, "LaunchSpeed", 0.),
                min_range: number(e, "MinRange", 0.),
                max_range: number(e, "MaxRange", 0.),
                damage: number(e, "Damage", 0.),
                damage_radius: number(e, "DamageRadius", 0.),
                smoke_launch: number(e, "LaunchSmoke", 0.) != 0.,
                homing_strength: (number(e, "HomingStrength", 0.) * 0.01).min(1.),
                homing_delay: number(e, "HomingDelay", 0.),
                homing_ramp_up: number(e, "HomingRampUp", 0.),
                homing_duration: number(e, "HomingDuration", 0.),
                homing_ramp_down: number(e, "HomingRampDown", 0.),
                homing_speed: number(e, "HomingSpeed", 0.),
                gravity_scale: number(e, "Gravity", 1.),
                spin_magnitude: number(e, "SpinMagnitude", 0.),
                spin_speed: number(e, "SpinSpeed", 0.),
            },
        );
    }

    fn input(
        &mut self,
        world: &World,
        scene: &mut Scene,
        targets: &Targets<'_>,
        id: usize,
        input: &str,
        enemy: Option<usize>,
    ) {
        if scene.states.get(id).is_none_or(|state| state.killed) {
            return;
        }
        let Some(launcher) = self.launchers.get_mut(&id) else {
            return;
        };
        match input {
            "turnon" => {
                launcher.on = true;
                launcher.next_attack = 0.;
                launcher.next_think = scene.time;
            }
            "turnoff" => launcher.on = false,
            "loscheckon" => launcher.check_los = true,
            "loscheckoff" => launcher.check_los = false,
            "setenemyentity" => launcher.enemy = enemy,
            "clearenemyentity" => launcher.enemy = None,
            "fireonce" => {
                // m_flNextAttack = 0: path missiles launch at once; homing
                // missiles (slice 2) go through the think's enemy check.
                launcher.next_attack = 0.;
                if launcher.path_corner.is_some() {
                    self.launch(world, scene, id, None, REST_TIME);
                } else {
                    self.think_one(world, scene, targets, id, true);
                }
            }
            _ => {}
        }
    }

    /// Resolve the path_corner chain from the launcher's first corner name:
    /// origins in flight order, following each corner's `target`.
    fn path_corners(&self, world: &World, first_name: &str) -> Option<Vec<Vec3>> {
        let mut corners = Vec::new();
        let mut current = named(world, first_name)?;
        for _ in 0..64 {
            let entity = &world.entities[current];
            if entity.class() != "path_corner" {
                break;
            }
            corners.push(entity.origin());
            let Some(next) = entity
                .get("target")
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .and_then(|n| named(world, n))
            else {
                break;
            };
            current = next;
        }
        (!corners.is_empty()).then_some(corners)
    }

    /// SDK LaunchGrenade. `rest` is the post-launch cooldown (LaunchDelay
    /// from the think, REST_TIME from FireOnce).
    fn launch(
        &mut self,
        world: &World,
        scene: &mut Scene,
        id: usize,
        enemy: Option<usize>,
        rest: f64,
    ) {
        let launcher = &self.launchers[&id];
        let origin = scene.states[id].origin;
        let flight = if let Some(corner_name) = launcher.path_corner.as_deref() {
            let Some(corners) = self.path_corners(world, corner_name) else {
                self.diagnostics.missing_path += 1;
                return;
            };
            let to_first = (corners[0] - origin).normalize_or_zero();
            let total: f32 = corners.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>()
                + origin.distance(corners[0]);
            (
                ProjectileKind::PathMissile,
                to_first * launcher.launch_speed,
                corners,
                None,
                None,
                total / launcher.launch_speed.max(1.) + 10.,
            )
        } else {
            // Homing missile: launched along the launcher's up vector.
            let up = scene.states[id].rotation * Vec3::Z;
            (
                ProjectileKind::Homer,
                up * launcher.launch_speed,
                Vec::new(),
                Some(crate::projectiles::Homing {
                    strength: launcher.homing_strength,
                    delay: launcher.homing_delay,
                    ramp_up: launcher.homing_ramp_up,
                    duration: launcher.homing_duration,
                    ramp_down: launcher.homing_ramp_down,
                    speed: launcher.homing_speed,
                    launched_at: scene.time,
                    spin_magnitude: launcher.spin_magnitude,
                    spin_speed: launcher.spin_speed,
                    spin_offset: scene.random_range(-launcher.spin_speed, launcher.spin_speed),
                }),
                enemy,
                0.,
            )
        };
        let (kind, velocity, path, homing, target, lifetime) = flight;
        scene.launcher_shots.push((
            id,
            ProjectileSpawn {
                angles: None,
                kind,
                position: origin,
                velocity,
                angular_velocity: Vec3::ZERO,
                at: scene.time,
                damage: launcher.damage,
                radius: launcher.damage_radius,
                mass: 1.,
                lifetime,
                model: Some(launcher.missile_model.clone()),
                path,
                speed: launcher.launch_speed,
                fly_sound: Some(launcher.fly_sound.clone()).filter(|s| !s.is_empty()),
                homing,
                target,
                gravity_scale: launcher.gravity_scale,
            },
        ));
        if !launcher.launch_sound.is_empty() {
            let mut sound: crate::sounds::SoundRequest = launcher.launch_sound.clone().into();
            sound.channel = channels::raw(&sound.name, channels::WEAPON);
            sound.origin = Some(origin);
            sound.emitter = Some(crate::sounds::entity_emitter(id));
            scene.sounds.push(sound);
        }
        // LaunchSmoke (UTIL_Smoke puffs) is deferred with the smoke systems.
        let _ = launcher.smoke_launch;
        self.diagnostics.launched += 1;
        self.launchers.get_mut(&id).unwrap().next_attack = scene.time + rest;
    }

    /// Range and LOS belong to enemy acquisition. Scripted enemies bypass it.
    fn think_one(
        &mut self,
        world: &World,
        scene: &mut Scene,
        targets: &Targets<'_>,
        id: usize,
        force: bool,
    ) {
        let launcher = self.launchers.get_mut(&id).expect("registered launcher");
        if scene.states[id].killed || (!force && (!launcher.on || scene.time < launcher.next_think))
        {
            return;
        }
        launcher.next_think = scene.time + 0.1;
        if !force && scene.time < launcher.next_attack {
            return;
        }
        let explicit = launcher
            .enemy
            .filter(|&e| e == usize::MAX || scene.states.get(e).is_some_and(|s| !s.killed));
        let Some(enemy) = explicit.or_else(|| targets.acquire(scene, id, launcher)) else {
            return;
        };
        let delay = launcher.launch_delay;
        let before = scene.launcher_shots.len();
        self.launch(world, scene, id, Some(enemy), delay);
        if scene.launcher_shots.len() > before {
            scene.fire(id, "OnLaunch", enemy);
        }
    }

    fn tick(&mut self, world: &World, scene: &mut Scene, targets: &Targets<'_>) {
        for (id, input, enemy) in std::mem::take(&mut scene.launcher_inputs) {
            self.input(world, scene, targets, id, &input, enemy);
        }
        let mut next = self.launchers.keys().next().copied();
        while let Some(id) = next {
            self.think_one(world, scene, targets, id, false);
            next = self.launchers.range(id + 1..).next().map(|(&id, _)| id);
        }
    }
}

fn missile_model(entity: &modkit_core::Entity) -> String {
    entity
        .get("MissileModel")
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .unwrap_or(crate::weapon_rpg::MISSILE_MODEL)
        .replace('\\', "/")
        .to_ascii_lowercase()
}

/// Distinct missile models named by the map's launchers (for precaching).
pub fn missile_models(world: &World) -> Vec<String> {
    let mut models: Vec<String> = world
        .entities
        .iter()
        .filter(|e| e.class() == "npc_launcher")
        .map(missile_model)
        .collect();
    models.sort();
    models.dedup();
    models
}

/// One host tick of `npc_launcher` (after the scene tick's inputs).
pub fn tick(world: &World, scene: &mut Scene, targets: Targets<'_>) {
    let mut launchers = std::mem::take(&mut scene.launchers);
    launchers.tick(world, scene, &targets);
    scene.launchers = launchers;
}

/// The path-corner advance tolerance (grenade_pathfollower.cpp).
pub const PATH_TOLERANCE: f32 = CORNER_TOLERANCE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::Physics;
    use modkit_core::{Brush, Entity, Plane, World};

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    fn ground() -> Brush {
        Brush {
            contents: 1,
            planes: [
                (Vec3::X, 10000.),
                (-Vec3::X, 10000.),
                (Vec3::Y, 10000.),
                (-Vec3::Y, 10000.),
                (Vec3::Z, 0.),
                (-Vec3::Z, 10000.),
            ]
            .into_iter()
            .map(|(normal, distance)| Plane { normal, distance })
            .collect(),
        }
    }

    fn world() -> World {
        World {
            brushes: vec![ground()],
            entities: vec![
                entity(&[
                    ("classname", "worldspawn"),
                    ("origin", "0 0 0"),
                    ("angles", "0 0 0"),
                ]),
                entity(&[
                    ("classname", "npc_launcher"),
                    ("targetname", "launcher"),
                    ("origin", "0 0 100"),
                    ("angles", "0 0 0"),
                    ("MissileModel", "models/Weapons/W_missile.mdl"),
                    ("LaunchSpeed", "400"),
                    ("PathCornerName", "corner1"),
                    ("Damage", "50"),
                    ("DamageRadius", "256"),
                    ("LaunchDelay", "6"),
                    ("MinRange", "100"),
                    ("MaxRange", "2048"),
                    ("StartOn", "1"),
                ]),
                entity(&[
                    ("classname", "path_corner"),
                    ("targetname", "corner1"),
                    ("origin", "400 0 100"),
                    ("target", "corner2"),
                ]),
                entity(&[
                    ("classname", "path_corner"),
                    ("targetname", "corner2"),
                    ("origin", "400 400 100"),
                ]),
                entity(&[
                    ("classname", "npc_citizen"),
                    ("targetname", "enemy"),
                    ("origin", "1500 0 0"),
                ]),
            ],
            ..Default::default()
        }
    }

    fn run(world: &World, scene: &mut Scene, physics: &Physics, ticks: usize) {
        let ai = AiRuntime::new(world, None);
        for _ in 0..ticks {
            scene.time += 0.015;
            tick(
                world,
                scene,
                Targets {
                    physics,
                    ai: &ai,
                    player: None,
                },
            );
        }
    }

    #[test]
    fn fireonce_launches_a_path_missile_along_the_corner_chain() {
        let world = world();
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        run(&world, &mut scene, &physics, 10);
        assert!(
            scene.launcher_shots.is_empty(),
            "no enemy set: think does not fire"
        );
        scene.launcher_inputs.push((1, "fireonce".into(), None));
        run(&world, &mut scene, &physics, 5);
        assert_eq!(scene.launcher_shots.len(), 1);
        let (owner, shot) = &scene.launcher_shots[0];
        assert_eq!(*owner, 1);
        assert_eq!(shot.kind, ProjectileKind::PathMissile);
        assert_eq!(
            shot.path,
            vec![Vec3::new(400., 0., 100.), Vec3::new(400., 400., 100.)]
        );
        assert_eq!(shot.velocity, Vec3::new(400., 0., 0.));
        assert_eq!(shot.model.as_ref(), missile_models(&world).first());
        assert_eq!(scene.launchers.diagnostics.launched, 1);
        // Rest: a second immediate FireOnce still respects the 3 s rest only
        // through the think gate; FireOnce itself relaunches (SDK sets
        // m_flNextAttack=0 first), so just verify no duplicate from think.
        run(&world, &mut scene, &physics, 10);
        assert_eq!(scene.launcher_shots.len(), 1);
    }

    #[test]
    fn path_missile_flies_the_chain_and_detonates_on_the_ground() {
        let mut world = world();
        let cue = "flight/motor.WAV";
        world.entities[1].properties.extend([
            ("LaunchSound".into(), "flight/start.wav".into()),
            ("FlySound".into(), cue.into()),
        ]);
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        scene.launcher_inputs.push((1, "fireonce".into(), None));
        run(&world, &mut scene, &physics, 3);
        let (_, shot) = scene.launcher_shots.drain(..).next().expect("spawn queued");
        let mut projectiles = crate::projectiles::Projectiles::default();
        projectiles.spawn_npc(shot, 1, &mut scene);
        assert_eq!(projectiles.active.len(), 1);
        let emitter = crate::sounds::projectile_emitter(projectiles.active[0].id);
        let launch = scene
            .sounds
            .iter()
            .find(|r| r.name == "flight/start.wav")
            .unwrap();
        assert_eq!((launch.channel, launch.emitter), (Some(1), Some(1)));
        let mut damaged = false;
        for _ in 0..600 {
            scene.time += 0.015;
            let damage = projectiles.tick(
                &world,
                &mut scene,
                &mut physics,
                Vec3::new(430., 430., 0.),
                false,
                0.015,
            );
            damaged |= !damage.is_empty();
            if projectiles.active.is_empty() {
                break;
            }
        }
        assert!(
            projectiles.active.is_empty(),
            "missile detonated at the path end"
        );
        assert!(damaged, "blast reached the player standing at the path end");
        let flight: Vec<_> = scene.sounds.iter().filter(|r| r.name == cue).collect();
        let (stop, plays) = flight.split_last().expect("flight sound");
        assert!(!plays.is_empty());
        assert!(plays.iter().all(|r| !r.stop && r.channel == Some(4)));
        assert!(flight.iter().all(|r| r.emitter == Some(emitter)));
        assert!(stop.stop);
    }

    #[test]
    fn missile_leaving_the_world_stops_its_own_scripted_flight_sound() {
        let mut world = world();
        let cue = "Launcher.Fly";
        world.entities[1]
            .properties
            .push(("FlySound".into(), cue.into()));
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        scene.launcher_inputs.push((1, "fireonce".into(), None));
        run(&world, &mut scene, &physics, 3);
        let (_, shot) = scene.launcher_shots.pop().unwrap();
        let mut shots = crate::projectiles::Projectiles::default();
        shots.spawn_npc(shot, 1, &mut scene);
        let emitter = crate::sounds::projectile_emitter(shots.active[0].id);
        let mut tick = |shots: &mut crate::projectiles::Projectiles, scene: &mut Scene| {
            scene.time += 0.15;
            shots.tick(&world, scene, &mut physics, Vec3::ZERO, false, 0.015);
        };
        tick(&mut shots, &mut scene);
        shots.active[0].position.x = 17000.;
        tick(&mut shots, &mut scene);
        let events: Vec<_> = scene
            .sounds
            .iter()
            .filter(|r| r.name == cue)
            .map(|r| (r.emitter, r.channel, r.stop))
            .collect();
        assert_eq!(
            events,
            [(Some(emitter), None, false), (Some(emitter), None, true)]
        );
        assert!(shots.active.is_empty());
    }

    fn homer_world() -> World {
        World {
            brushes: vec![ground()],
            entities: vec![
                entity(&[
                    ("classname", "worldspawn"),
                    ("origin", "0 0 0"),
                    ("angles", "0 0 0"),
                ]),
                entity(&[
                    ("classname", "npc_launcher"),
                    ("targetname", "launcher"),
                    ("origin", "0 0 100"),
                    ("angles", "100 0 0"),
                    ("MissileModel", "models/Weapons/flare.mdl"),
                    ("LaunchSpeed", "800"),
                    ("Gravity", "0"),
                    ("HomingStrength", "0"),
                    ("HomingSpeed", "2000"),
                    ("HomingDuration", "0.5"),
                    ("Damage", "100"),
                    ("DamageRadius", "100"),
                    ("MinRange", "100"),
                    ("MaxRange", "7000"),
                    ("StartOn", "1"),
                ]),
                entity(&[
                    ("classname", "npc_citizen"),
                    ("targetname", "enemy"),
                    ("origin", "1500 0 0"),
                ]),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn homer_launcher_fires_a_straight_strength_zero_missile() {
        let world = homer_world();
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        scene
            .launcher_inputs
            .push((1, "setenemyentity".into(), Some(2)));
        run(&world, &mut scene, &physics, 10);
        assert!(!scene.launcher_shots.is_empty(), "think fired at the enemy");
        let (owner, shot) = &scene.launcher_shots[0];
        assert_eq!(*owner, 1);
        assert_eq!(shot.kind, ProjectileKind::Homer);
        assert_eq!(shot.target, Some(2));
        assert!(
            shot.velocity.x > 700.,
            "launched along the launcher's up: {:?}",
            shot.velocity
        );
        assert_eq!(shot.homing.expect("homing params").strength, 0.);
        assert_eq!(shot.gravity_scale, 0.);

        // The dummy citizen has no collider. The downward trajectory reaches the floor.
        let mut projectiles = crate::projectiles::Projectiles::default();
        let shot = scene.launcher_shots.drain(..).next().unwrap().1;
        projectiles.spawn_npc(shot, 1, &mut scene);
        for _ in 0..300 {
            scene.time += 0.015;
            projectiles.tick(
                &world,
                &mut scene,
                &mut physics,
                Vec3::splat(9999.),
                false,
                0.015,
            );
            if projectiles.active.is_empty() {
                break;
            }
        }
        assert!(
            projectiles.active.is_empty(),
            "strength-0 missile reached the ground"
        );
    }

    #[test]
    fn homer_envelope_steers_velocity_toward_the_target() {
        let world = homer_world();
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        let mut projectiles = crate::projectiles::Projectiles::default();
        projectiles.spawn_npc(
            crate::projectiles::ProjectileSpawn {
                angles: None,
                kind: ProjectileKind::Homer,
                position: Vec3::new(0., 0., 100.),
                velocity: Vec3::Z * 800.,
                angular_velocity: Vec3::ZERO,
                at: 0.,
                damage: 10.,
                radius: 100.,
                mass: 1.,
                lifetime: 0.,
                model: None,
                path: Vec::new(),
                speed: 0.,
                fly_sound: None,
                homing: Some(crate::projectiles::Homing {
                    strength: 0.5,
                    delay: 0.,
                    ramp_up: 0.,
                    duration: 10.,
                    ramp_down: 0.,
                    speed: 400.,
                    launched_at: 0.,
                    spin_magnitude: 0.,
                    spin_speed: 0.,
                    spin_offset: 0.,
                }),
                target: Some(2),
                gravity_scale: 0.,
            },
            1,
            &mut scene,
        );
        for _ in 0..100 {
            scene.time += 0.015;
            projectiles.tick(
                &world,
                &mut scene,
                &mut physics,
                Vec3::splat(9999.),
                false,
                0.015,
            );
        }
        let missile = &projectiles.active[0];
        assert!(
            missile.velocity.x > 100.,
            "steered east toward the citizen: {:?}",
            missile.velocity
        );
    }

    #[test]
    fn disabled_fireonce_is_immediate_and_kill_cancels_queued_work() {
        let world = homer_world();
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        scene.send(1, "TurnOff", "");
        scene.send(1, "SetEnemyEntity", "!player");
        scene.send(1, "FireOnce", "");
        scene.tick(&world, Vec3::ZERO, 0.015);
        run(&world, &mut scene, &physics, 20);
        assert_eq!(scene.launcher_shots.len(), 1);
        let shot = &scene.launcher_shots[0].1;
        assert_eq!(shot.target, Some(usize::MAX));
        assert_eq!(shot.model.as_ref(), missile_models(&world).first());
        scene.send(1, "FireOnce", "");
        scene.send(1, "Kill", "");
        scene.tick(&world, Vec3::ZERO, 0.015);
        assert!(scene.states[1].killed);
        run(&world, &mut scene, &physics, 1);
        assert_eq!(scene.launcher_shots.len(), 1);
    }

    #[test]
    fn both_launcher_missiles_hit_the_player_before_crossing_the_hull() {
        use crate::projectiles::{Attacker, Ballistics, DamageTarget, Projectiles};
        let world = world();
        for kind in [ProjectileKind::Homer, ProjectileKind::PathMissile] {
            for (crouched, noclip, dead) in [
                (false, false, false),
                (true, false, false),
                (false, true, false),
                (false, false, true),
            ] {
                let mut scene = Scene::new(&world);
                scene.player_noclip = noclip;
                scene.player_dead = dead;
                let mut physics = Physics::new(&world);
                let mut shots = Projectiles::default();
                let mut shot = ProjectileSpawn::basic(
                    kind,
                    Vec3::new(-40., 0., 55.),
                    Vec3::X * 6000.,
                    0.,
                    Ballistics {
                        damage: 50.,
                        radius: 64.,
                        mass: 1.,
                        lifetime: 2.,
                    },
                );
                shot.gravity_scale = 0.;
                shots.spawn_npc(shot, 1, &mut scene).unwrap();
                scene.time = 0.015;
                let hits = shots.tick(
                    &world,
                    &mut scene,
                    &mut physics,
                    Vec3::ZERO,
                    crouched,
                    0.015,
                );
                if crouched || noclip || dead {
                    assert!(hits.is_empty());
                    assert_eq!(shots.active.len(), 1);
                    continue;
                }
                let hit = hits
                    .iter()
                    .find(|d| d.target == DamageTarget::Player)
                    .expect("a missile crossing the standing player must detonate");
                assert_eq!(hit.attacker, Attacker::Entity(1));
                assert!(hit.origin.x < -15. && hit.amount > 0.);
                assert!(shots.active.is_empty());
            }
        }
    }

    #[test]
    fn a_wall_before_the_player_gets_the_impact() {
        let mut world = world();
        let mut wall = ground();
        wall.planes[0].distance = 140.;
        wall.planes[1].distance = -130.;
        wall.planes[4].distance = 220.;
        world.brushes.push(wall);
        let mut physics = Physics::new(&world);
        physics.tick(0.015);
        let embedded = physics.launcher_trace(Vec3::new(135., 0., 60.), Vec3::new(170., 0., 60.));
        assert!(embedded.start_solid);
        assert_eq!(embedded.fraction, 0.);
        assert_eq!(embedded.normal, -Vec3::X);
        let mut scene = Scene::new(&world);
        scene.launcher_inputs.push((1, "fireonce".into(), None));
        run(&world, &mut scene, &physics, 1);
        let (owner, shot) = scene.launcher_shots.pop().unwrap();
        let mut shots = crate::projectiles::Projectiles::default();
        shots.spawn_npc(shot, owner, &mut scene).unwrap();
        let hits = shots.tick(
            &world,
            &mut scene,
            &mut physics,
            Vec3::new(170., 0., 60.),
            false,
            0.5,
        );
        assert!(
            (shots.effects[0].position.x - 130.).abs() < 0.1,
            "{:?}",
            shots.effects[0].position
        );
        assert!(!hits
            .iter()
            .any(|h| h.target == crate::projectiles::DamageTarget::Player));
    }

    #[test]
    fn authored_hostility_obeys_range_and_cover_but_scripted_enemies_override_them() {
        let mut world = world();
        let mut wall = ground();
        wall.planes[0].distance = 410.;
        wall.planes[1].distance = -400.;
        wall.planes[4].distance = 300.;
        world.brushes.push(wall);
        let physics = Physics::new(&world);
        let mut ai = AiRuntime::new(&world, None);
        ai.relationship_overrides.insert((1, 4), Disposition::HT);
        ai.relationship_overrides
            .insert((1, usize::MAX), Disposition::HT);
        let targets = |x| Targets {
            physics: &physics,
            ai: &ai,
            player: Some(Vec3::X * x),
        };
        let mut scene = Scene::new(&world);
        scene.launcher_inputs.push((1, "loscheckon".into(), None));
        tick(&world, &mut scene, targets(3000.));
        assert!(scene.launcher_shots.is_empty());
        scene.time = 0.2;
        tick(&world, &mut scene, targets(1000.));
        assert!(
            scene.launcher_shots.is_empty(),
            "wall also blocks sight to the player"
        );
        scene.time = 0.4;
        tick(&world, &mut scene, targets(200.));
        assert_eq!(scene.launcher_shots.len(), 1);
        scene.time = 7.;
        scene.states[4].origin = Vec3::X * 3000.;
        scene
            .launcher_inputs
            .push((1, "setenemyentity".into(), Some(4)));
        tick(&world, &mut scene, targets(3000.));
        assert_eq!(scene.launcher_shots.len(), 2);
    }

    #[test]
    fn acquiring_an_enemy_waits_for_the_next_launcher_check() {
        let world = world();
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        run(&world, &mut scene, &physics, 1);
        scene
            .launcher_inputs
            .push((1, "setenemyentity".into(), Some(4)));
        run(&world, &mut scene, &physics, 1);
        assert!(scene.launcher_shots.is_empty());
        run(&world, &mut scene, &physics, 7);
        assert_eq!(scene.launcher_shots.len(), 1);
    }

    #[test]
    fn think_fires_at_an_explicit_enemy_in_range() {
        let world = world();
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        scene
            .launcher_inputs
            .push((1, "setenemyentity".into(), Some(4)));
        run(&world, &mut scene, &physics, 10);
        assert_eq!(scene.launcher_shots.len(), 1, "enemy in range: think fires");
    }
}
