//! `env_entity_maker` (Source SDK `game/server/env_entity_maker.cpp`): creates copies of a
//! named `point_template`'s entities at the maker (or at another entity named by
//! `ForceSpawnAtEntityOrigin`), with the template's `CreateInstance` transform. The
//! simulation queues `CopyRequest`s; the host instantiates them and reports the created ids
//! back through [`EntityMakers::adopt`], mirroring `npc_template_maker` (DESIGN 14r).
//! Inputs arrive on `Scene::entity_maker_inputs` and run in [`tick`] with physics and the
//! viewer, so the CHECK_FOR_SPACE / CHECK_PLAYER_LOOKING gates and their
//! `OnEntityFailedSpawn` output land in the tick the input arrives.
use super::{named, number, Scene, State};
use crate::npc_makers::Viewer;
use crate::npc_probe::{Hull, NpcCollisionWorld, Query, NPC_SOLID_MASK};
use crate::physics::Physics;
use crate::projectiles::quat_angles;
use glam::{Quat, Vec3};
use modkit_core::{parse_vec3, World};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const SF_AUTOSPAWN: u32 = 0x0001;
pub const SF_WAIT_FOR_DESTRUCTION: u32 = 0x0002;
pub const SF_IGNORE_FACING: u32 = 0x0004;
pub const SF_CHECK_FOR_SPACE: u32 = 0x0008;
pub const SF_CHECK_PLAYER_LOOKING: u32 = 0x0010;

/// One template copy for the host to create: the source entity to clone, its world pose
/// (the CreateInstance transform applied), the post-spawn velocity (zero without a
/// post-spawn speed) and the template's internal name fixups.
#[derive(Clone, Debug)]
pub struct CopyRequest {
    pub maker: usize,
    pub source: usize,
    pub origin: Vec3,
    /// Pitch, yaw, roll in degrees.
    pub angles: Vec3,
    pub velocity: Vec3,
    names: Arc<[String]>,
    instance: u32,
    /// The maker's first copied child becomes its current instance.
    pub first: bool,
}

/// TemplateEntities.cpp reconnects references within the group. Unreferenced
/// names stay visible to outside I/O. The first field can be a bare name, an
/// output target or a parent name followed by an attachment.
fn referenced_name(value: &str) -> &str {
    let separator = if value.contains('\x1b') { '\x1b' } else { ',' };
    value.split_once(separator).map_or(value, |(head, _)| head)
}

fn internal_names(world: &World, children: &[usize], preserve: bool) -> Arc<[String]> {
    if preserve {
        return Arc::default();
    }
    let group = || children.iter().map(|&id| &world.entities[id]);
    group()
        .filter_map(|e| e.get("targetname"))
        .filter(|name| {
            !name.is_empty()
                && group().any(|e| {
                    e.properties.iter().any(|(key, value)| {
                        !key.eq_ignore_ascii_case("targetname")
                            && referenced_name(value).eq_ignore_ascii_case(name)
                    })
                })
        })
        .map(str::to_owned)
        .collect()
}

impl CopyRequest {
    pub fn instantiate(
        &self,
        world: &World,
        id: usize,
    ) -> (modkit_core::Entity, Option<modkit_core::ModelInstance>) {
        let (mut copy, model) =
            crate::ai::spawn::instantiate_angles(world, self.source, id, self.origin, self.angles);
        if !self.names.is_empty() {
            let suffix = format!("&{:04}", self.instance);
            for (_, value) in &mut copy.properties {
                let head = referenced_name(value);
                if self
                    .names
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(head))
                {
                    value.insert_str(head.len(), &suffix);
                }
            }
        }
        (copy, model)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Diagnostics {
    pub spawned: u32,
    pub copies: u32,
    pub failed: u32,
    pub missing_template: u32,
    /// Makers removed at Activate for naming no template.
    pub removed: u32,
}

#[derive(Clone, Debug)]
struct Maker {
    template: Option<usize>,
    children: Vec<usize>,
    names: Arc<[String]>,
    flags: u32,
    current: Option<usize>,
    blocker: Option<usize>,
    blocker_origin: Vec3,
    /// The first instance's bounds relative to its origin (SDK m_vecEntityMins/Maxs).
    bounds: Option<(Vec3, Vec3)>,
    /// Failed bounds lookups for the current instance (zero-size fallback after 3).
    bounds_attempts: u32,
    post_dir: Vec3,
    post_variance: f32,
    post_speed: f32,
    post_use_angles: bool,
    next_think: f64,
}

/// `env_entity_maker` states by entity id, plus the copy requests for the host.
#[derive(Default)]
pub struct EntityMakers {
    makers: BTreeMap<usize, Maker>,
    instance: u32,
    pub requests: Vec<CopyRequest>,
    pub diagnostics: Diagnostics,
    /// Makers that already spawned this tick: a second gate evaluation in the same tick
    /// sees the first spawn (retail updates current/blocker synchronously).
    spawned_this_tick: std::collections::BTreeSet<usize>,
}

impl EntityMakers {
    /// A maker naming no template is removed at activation.
    pub(super) fn spawn_one(&mut self, world: &World, states: &mut [State], id: usize) {
        let e = &world.entities[id];
        let template_name = e.get("EntityTemplate").unwrap_or("").trim();
        if template_name.is_empty() {
            states[id].killed = true;
            self.diagnostics.removed += 1;
            return;
        }
        let template =
            named(world, template_name).filter(|&t| world.entities[t].class() == "point_template");
        let flags = number(e, "spawnflags", 0.) as u32;
        let (children, preserve_names) = template
            .map(|t| {
                (
                    template_children(world, t),
                    number(&world.entities[t], "spawnflags", 0.) as u32 & 2 != 0,
                )
            })
            .unwrap_or_default();
        self.makers.insert(
            id,
            Maker {
                template,
                names: internal_names(world, &children, preserve_names),
                children,
                flags,
                current: None,
                blocker: None,
                blocker_origin: Vec3::ZERO,
                bounds: None,
                bounds_attempts: 0,
                post_dir: e
                    .get("PostSpawnDirection")
                    .and_then(parse_vec3)
                    .unwrap_or(Vec3::ZERO),
                post_variance: number(e, "PostSpawnDirectionVariance", 0.),
                post_speed: number(e, "PostSpawnSpeed", 0.),
                post_use_angles: number(e, "PostSpawnInheritAngles", 0.) != 0.,
                next_think: 0.,
            },
        );
    }

    /// Whether the template's first instance still sits unmoved where it can block a spawn
    /// (SDK HasRoomToSpawn's blocker shortcut), or the hull trace at `origin` is blocked.
    fn has_room(&self, scene: &Scene, physics: &Physics, maker_id: usize, origin: Vec3) -> bool {
        if self.spawned_this_tick.contains(&maker_id) {
            return false;
        }
        let maker = &self.makers[&maker_id];
        if let Some(blocker) = maker.blocker {
            if !scene.states[blocker].killed && scene.states[blocker].origin == maker.blocker_origin
            {
                return false;
            }
        }
        let Some((mins, maxs)) = maker.bounds else {
            return true;
        };
        let trace = physics.npc_trace_hull(
            origin,
            origin + Vec3::Z * 0.01,
            Hull { mins, maxs },
            Query {
                contents_mask: NPC_SOLID_MASK,
                excluded_entities: &[maker_id],
                transients: &[],
                ..Default::default()
            },
        );
        trace.trace.fraction >= 1. && !trace.trace.start_solid
    }

    fn player_looking(viewer: &Option<Viewer>, eye_target: Vec3) -> bool {
        let Some(viewer) = viewer else {
            return false;
        };
        let to_target = eye_target - viewer.eye;
        to_target.length_squared() > 0. && viewer.forward.dot(to_target.normalize()) > 0.
    }

    /// SDK SpawnEntity: queue a copy of every template child at `origin`/`rotation` (the
    /// CreateInstance transform from the template's) and return whether anything was
    /// queued. `OnEntitySpawned` fires at adoption, when the host reports the first
    /// copy actually created (retail fires it only after a successful CreateInstance).
    fn spawn_at(
        &mut self,
        scene: &mut Scene,
        maker_id: usize,
        origin: Vec3,
        rotation: Quat,
    ) -> bool {
        let maker = &self.makers[&maker_id];
        let Some(template) = maker.template else {
            self.diagnostics.missing_template += 1;
            return false;
        };
        if maker.children.is_empty() {
            self.diagnostics.missing_template += 1;
            return false;
        }
        let t_state = &scene.states[template];
        // CreateInstance uses the saved entity-to-template transform. A live
        // original can have moved since map activation (PRESERVE_ENTITIES).
        let (t_origin, t_rotation) = (t_state.base_origin, t_state.base_rotation);
        let delta = rotation * t_rotation.inverse();
        self.instance = (self.instance + 1) % 10_000;
        let mut first = true;
        for &child in &maker.children {
            let c_state = &scene.states[child];
            let new_origin = origin + delta * (c_state.base_origin - t_origin);
            let new_rotation = delta * c_state.base_rotation;
            let velocity = if maker.post_speed != 0. {
                Self::post_velocity(scene, maker_id, maker)
            } else {
                Vec3::ZERO
            };
            self.requests.push(CopyRequest {
                maker: maker_id,
                source: child,
                origin: new_origin,
                angles: quat_angles(new_rotation),
                velocity,
                names: maker.names.clone(),
                instance: self.instance,
                first,
            });
            first = false;
        }
        self.spawned_this_tick.insert(maker_id);
        true
    }

    /// CPointTemplate::CreateInstance at the template itself (ForceSpawn after the held
    /// originals were released, or of a template that keeps them): queue a copy of every
    /// child at its authored pose.
    pub(super) fn copy_template(&mut self, scene: &Scene, world: &World, template: usize) {
        let children = template_children(world, template);
        let flags = number(&world.entities[template], "spawnflags", 0.) as u32;
        let names = internal_names(world, &children, flags & 2 != 0);
        self.instance = (self.instance + 1) % 10_000;
        for (index, &source) in children.iter().enumerate() {
            let state = &scene.states[source];
            self.requests.push(CopyRequest {
                maker: template,
                source,
                origin: state.base_origin,
                angles: quat_angles(state.base_rotation),
                velocity: Vec3::ZERO,
                names: names.clone(),
                instance: self.instance,
                first: index == 0,
            });
        }
    }

    /// PostSpawnDirection with variance: forward perturbed per axis (SDK SpawnEntity),
    /// scaled by PostSpawnSpeed. InheritAngles adds the maker's (or its parent's) angles.
    fn post_velocity(scene: &mut Scene, maker_id: usize, maker: &Maker) -> Vec3 {
        let mut dir = maker.post_dir;
        if maker.post_use_angles {
            let base = scene.states[maker_id]
                .parent
                .as_ref()
                .map_or(scene.states[maker_id].rotation, |p| {
                    scene.states[p.entity].rotation
                });
            dir += quat_angles(base);
        }
        let q = crate::physics::angles(dir);
        let (forward, right, up) = (q * Vec3::X, q * Vec3::NEG_Y, q * Vec3::Z);
        let variance = maker.post_variance;
        let shot = forward
            + right * scene.random_range(-1., 1.) * variance
            + forward * scene.random_range(-1., 1.) * variance
            + up * scene.random_range(-1., 1.) * variance;
        shot.normalize_or_zero() * maker.post_speed
    }

    /// The host created (or failed to create) one queued copy: record the maker's current
    /// instance and blocker from its first child, and fire OnEntitySpawned once the first
    /// copy actually exists.
    pub fn adopt(&mut self, scene: &mut Scene, request: &CopyRequest, child: Option<usize>) {
        let Some(child) = child else {
            return;
        };
        self.diagnostics.copies += 1;
        if request.first {
            self.diagnostics.spawned += 1;
            if let Some(maker) = self.makers.get_mut(&request.maker) {
                maker.current = Some(child);
                maker.blocker = Some(child);
                maker.blocker_origin = scene.states[child].origin;
            }
            scene.fire(request.maker, "OnEntitySpawned", request.maker);
        }
    }

    fn input(
        &mut self,
        scene: &mut Scene,
        physics: &Physics,
        viewer: &Option<Viewer>,
        id: usize,
        target: Option<usize>,
    ) {
        let Some(maker) = self.makers.get(&id) else {
            return;
        };
        if let Some(target) = target {
            // ForceSpawnAtEntityOrigin bypasses the normal space and view gates.
            if target == usize::MAX {
                if let Some(viewer) = viewer {
                    let yaw = viewer.forward.y.atan2(viewer.forward.x);
                    self.spawn_at(scene, id, viewer.feet, Quat::from_rotation_z(yaw));
                }
            } else if !scene.states[target].killed {
                let (origin, rotation) =
                    (scene.states[target].origin, scene.states[target].rotation);
                self.spawn_at(scene, id, origin, rotation);
            }
            return;
        }
        // Retail returns on a missing template before either gate (no output).
        if maker.template.is_none() || maker.children.is_empty() {
            self.diagnostics.missing_template += 1;
            return;
        }
        let origin = scene.states[id].origin;
        let blocked =
            maker.flags & SF_CHECK_FOR_SPACE != 0 && !self.has_room(scene, physics, id, origin);
        let watched =
            maker.flags & SF_CHECK_PLAYER_LOOKING != 0 && Self::player_looking(viewer, origin);
        if blocked || watched {
            self.diagnostics.failed += 1;
            scene.fire(id, "OnEntityFailedSpawn", id);
            return;
        }
        let rotation = scene.states[id].rotation;
        self.spawn_at(scene, id, origin, rotation);
    }

    fn think(&mut self, scene: &mut Scene, physics: &Physics, viewer: &Option<Viewer>) {
        let due: Vec<usize> = self
            .makers
            .iter()
            .filter(|(_, m)| m.flags & SF_AUTOSPAWN != 0 && scene.time >= m.next_think)
            .map(|(&id, _)| id)
            .collect();
        for id in due {
            if let Some(maker) = self.makers.get_mut(&id) {
                maker.next_think = scene.time + 0.5;
            }
            let maker = &self.makers[&id];
            if maker.flags & SF_WAIT_FOR_DESTRUCTION != 0
                && maker.current.is_some_and(|c| !scene.states[c].killed)
            {
                continue;
            }
            let origin = scene.states[id].origin;
            if !self.has_room(scene, physics, id, origin) {
                continue;
            }
            if maker.flags & SF_IGNORE_FACING == 0 && Self::player_looking(viewer, origin) {
                continue;
            }
            let rotation = scene.states[id].rotation;
            self.spawn_at(scene, id, origin, rotation);
        }
    }

    /// Record the first instance's relative bounds once its body exists (SDK stores the
    /// WorldSpaceAABB minus the instance origin at first spawn).
    fn capture_bounds(&mut self, scene: &Scene, physics: &Physics) {
        for maker in self.makers.values_mut() {
            let Some(current) = maker.current.filter(|_| maker.bounds.is_none()) else {
                continue;
            };
            if let Some((mins, maxs)) = physics.entity_world_bounds(current) {
                let origin = scene.states[current].origin;
                maker.bounds = Some((mins - origin, maxs - origin));
            } else {
                // A bodiless first instance never yields bounds: fall back to a point
                // hull instead of rescanning every tick forever (the blocker shortcut
                // above still gates respawns while it sits unmoved).
                maker.bounds_attempts += 1;
                if maker.bounds_attempts >= 3 {
                    maker.bounds = Some((Vec3::ZERO, Vec3::ZERO));
                }
            }
        }
    }

    fn tick(&mut self, scene: &mut Scene, physics: &Physics, viewer: Option<Viewer>) {
        self.spawned_this_tick.clear();
        self.makers.retain(|&id, _| !scene.states[id].killed);
        self.capture_bounds(scene, physics);
        for (id, target) in std::mem::take(&mut scene.entity_maker_inputs) {
            self.input(scene, physics, &viewer, id, target);
        }
        self.think(scene, physics, &viewer);
    }
}

/// One host tick of `env_entity_maker` (after the scene tick's inputs, with the makers'
/// copy requests drained by the host right after).
pub fn tick(
    _world: &World,
    scene: &mut Scene,
    physics: &Physics,
    viewer: Option<Viewer>,
    _dt: f32,
) {
    let mut makers = std::mem::take(&mut scene.entity_makers);
    makers.tick(scene, physics, viewer);
    scene.entity_makers = makers;
}

/// A point_template's Template01..16 children, by targetname (the startup scan, without
/// holding them: maker copies read these entities' keyvalues and states directly).
pub(super) fn template_children(world: &World, template: usize) -> Vec<usize> {
    let mut children = Vec::new();
    for slot in 1..=16 {
        let Some(name) = world.entities[template]
            .get(&format!("Template{slot:02}"))
            .filter(|n| !n.is_empty())
        else {
            continue;
        };
        for (child, c) in world.entities.iter().enumerate() {
            if child != template
                && c.get("targetname")
                    .is_some_and(|t| t.eq_ignore_ascii_case(name))
                && !children.contains(&child)
            {
                children.push(child);
            }
        }
    }
    children
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::Physics;
    use modkit_core::{Entity, World};

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }

    fn maker_world(extra: &[(&str, &str)]) -> World {
        let mut maker = vec![
            ("classname", "env_entity_maker"),
            ("targetname", "maker"),
            ("origin", "500 0 0"),
            ("angles", "0 90 0"),
            ("EntityTemplate", "tmpl"),
        ];
        maker.extend(extra.iter().copied());
        World {
            entities: vec![
                entity(&[
                    ("classname", "worldspawn"),
                    ("origin", "0 0 0"),
                    ("angles", "0 0 0"),
                ]),
                // The template entity at the origin, yaw 0; its child prop sits 100 units
                // east. The maker stands at (500, 0, 0) turned yaw 90.
                entity(&[
                    ("classname", "point_template"),
                    ("targetname", "tmpl"),
                    ("origin", "0 0 0"),
                    ("angles", "0 0 0"),
                    ("Template01", "child_a"),
                    ("Template02", "child_b"),
                ]),
                entity(&[
                    ("classname", "prop_physics"),
                    ("targetname", "child_a"),
                    ("origin", "100 0 0"),
                    ("angles", "0 0 0"),
                    ("model", "props_junk/wood_crate001a.mdl"),
                ]),
                entity(&[
                    ("classname", "prop_physics"),
                    ("targetname", "child_b"),
                    ("origin", "0 100 0"),
                    ("angles", "0 30 0"),
                    ("model", "props_junk/wood_crate001a.mdl"),
                ]),
                entity(&maker),
                entity(&[
                    ("classname", "math_counter"),
                    ("targetname", "counter"),
                    ("origin", "600 0 0"),
                ]),
            ],
            ..Default::default()
        }
    }

    /// The host's part: instantiate each queued copy and adopt it.
    fn fulfill(world: &mut World, scene: &mut Scene) {
        for request in std::mem::take(&mut scene.entity_makers.requests) {
            let (copy, _) = request.instantiate(world, world.entities.len());
            let id = scene.spawn_entity(world, copy);
            let mut makers = std::mem::take(&mut scene.entity_makers);
            makers.adopt(scene, &request, Some(id));
            scene.entity_makers = makers;
        }
    }

    fn viewer(eye: Vec3, forward: Vec3) -> Option<Viewer> {
        Some(Viewer {
            eye,
            forward,
            feet: eye,
            crouched: false,
            notarget: false,
        })
    }

    #[test]
    fn forcespawn_queues_template_copies_at_the_maker_transform() {
        let world = maker_world(&[]);
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        scene.send_named("maker", "ForceSpawn", "", 0.);
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        tick(&world, &mut scene, &physics, None, 0.015);
        let requests = &scene.entity_makers.requests;
        assert_eq!(requests.len(), 2, "{requests:?}");
        // Child A at template-relative (100,0,0), maker yaw 90 -> north of the maker.
        assert!((requests[0].origin - Vec3::new(500., 100., 0.)).length() < 0.01);
        assert!((requests[0].angles.y - 90.).abs() < 0.01);
        assert!(requests[0].first && !requests[1].first);
        // Child B at relative (0,100,0) -> west; its yaw 30 gains the maker's 90.
        assert!((requests[1].origin - Vec3::new(400., 0., 0.)).length() < 0.01);
        assert!((requests[1].angles.y - 120.).abs() < 0.01);
        assert_eq!(
            scene.entity_makers.diagnostics.spawned, 0,
            "pending adoption"
        );
    }

    #[test]
    fn instance_outputs_resolve_only_inside_their_group_unless_names_are_preserved() {
        for preserve in [false, true] {
            let mut world = maker_world(&[]);
            if preserve {
                world.entities[1]
                    .properties
                    .push(("spawnflags".into(), "2".into()));
            }
            world.entities[2].properties.extend([
                ("OnUser1".into(), "CHILD_B,Kill,,0,-1".into()),
                ("OnUser2".into(), "child_b\x1bKill\x1b\x1b0\x1b-1".into()),
                ("OnUser3".into(), "counter,Add,1,0,-1".into()),
            ]);
            let mut scene = Scene::new(&world);
            let physics = Physics::new(&world);
            let base = world.entities.len();
            for _ in 0..2 {
                scene.send(4, "ForceSpawn", "");
                scene.tick(&world, Vec3::ZERO, 0.015);
                tick(&world, &mut scene, &physics, None, 0.015);
                fulfill(&mut world, &mut scene);
            }
            let first = &world.entities[base];
            assert_eq!(first.get("targetname"), Some("child_a"));
            assert_eq!(first.get("OnUser3"), Some("counter,Add,1,0,-1"));
            let suffix = if preserve { "" } else { "&0001" };
            assert_eq!(
                first.get("OnUser2").unwrap(),
                format!("child_b{suffix}\x1bKill\x1b\x1b0\x1b-1")
            );
            scene.fire(base, "OnUser1", base);
            scene.tick(&world, Vec3::ZERO, 0.015);
            assert!(scene.states[base + 1].killed);
            assert_eq!(scene.states[base + 3].killed, preserve);
        }
    }

    #[test]
    fn looking_gate_fails_force_spawn_until_the_player_looks_away() {
        let world = maker_world(&[
            ("spawnflags", "16"),
            ("OnEntityFailedSpawn", "counter,Add,1,0,-1"),
        ]);
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        scene.send_named("maker", "ForceSpawn", "", 0.);
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        tick(
            &world,
            &mut scene,
            &physics,
            viewer(Vec3::new(400., 0., 0.), Vec3::X),
            0.015,
        );
        assert!(scene.entity_makers.requests.is_empty());
        assert_eq!(scene.entity_makers.diagnostics.failed, 1);
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        assert_eq!(scene.states[5].value, 1., "OnEntityFailedSpawn fired");
        // Looking away: the same input spawns.
        scene.send_named("maker", "ForceSpawn", "", 0.);
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        tick(
            &world,
            &mut scene,
            &physics,
            viewer(Vec3::new(400., 0., 0.), Vec3::NEG_X),
            0.015,
        );
        assert_eq!(scene.entity_makers.requests.len(), 2);
    }

    #[test]
    fn two_force_spawns_in_one_tick_spawn_once_with_check_for_space() {
        let mut world = maker_world(&[
            ("spawnflags", "8"),
            ("OnEntitySpawned", "counter,Add,1,0,-1"),
            ("OnEntityFailedSpawn", "counter,Add,10,0,-1"),
        ]);
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        scene.send_named("maker", "ForceSpawn", "", 0.);
        scene.send_named("maker", "ForceSpawn", "", 0.);
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        tick(&world, &mut scene, &physics, None, 0.015);
        assert_eq!(
            scene.entity_makers.requests.len(),
            2,
            "one spawn of two children"
        );
        assert_eq!(scene.entity_makers.diagnostics.failed, 1);
        fulfill(&mut world, &mut scene);
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        assert_eq!(scene.states[5].value, 11., "both outputs fired once each");
    }

    #[test]
    fn force_spawn_at_entity_origin_ignores_the_gates() {
        let world = maker_world(&[("spawnflags", "16")]);
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        scene.send_named("maker", "ForceSpawnAtEntityOrigin", "counter", 0.);
        scene.tick(&world, Vec3::splat(9999.), 0.015);
        tick(
            &world,
            &mut scene,
            &physics,
            viewer(Vec3::new(400., 0., 0.), Vec3::X),
            0.015,
        );
        let requests = &scene.entity_makers.requests;
        assert_eq!(requests.len(), 2, "{requests:?}");
        assert!((requests[0].origin - Vec3::new(700., 0., 0.)).length() < 0.01);
        assert!((requests[1].origin - Vec3::new(600., 100., 0.)).length() < 0.01);
    }

    #[test]
    fn post_spawn_velocity_uses_the_direction_and_optional_inherit_angles() {
        for (extra, expected) in [
            (vec![("PostSpawnSpeed", "100")], Vec3::new(100., 0., 0.)),
            (
                vec![("PostSpawnSpeed", "100"), ("PostSpawnInheritAngles", "1")],
                Vec3::new(0., 100., 0.),
            ),
        ] {
            let world = maker_world(&extra);
            let mut scene = Scene::new(&world);
            let physics = Physics::new(&world);
            scene.send_named("maker", "ForceSpawn", "", 0.);
            scene.tick(&world, Vec3::splat(9999.), 0.015);
            tick(&world, &mut scene, &physics, None, 0.015);
            let velocity = scene.entity_makers.requests[0].velocity;
            assert!(
                (velocity - expected).length() < 0.01,
                "velocity {velocity:?}, expected {expected:?}"
            );
        }
    }

    #[test]
    fn autospace_respawns_after_the_instance_dies() {
        let mut world = maker_world(&[("spawnflags", "1")]);
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        tick(&world, &mut scene, &physics, None, 0.015);
        fulfill(&mut world, &mut scene);
        assert_eq!(scene.entity_makers.diagnostics.spawned, 1);
        let current = scene.entity_makers.makers[&4].current.unwrap();
        assert!(!scene.states[current].killed);
        // Bounds recorded (as capture_bounds would from the real body): the unmoved
        // instance now blocks the think's room check.
        scene.entity_makers.makers.get_mut(&4).unwrap().bounds =
            Some((Vec3::splat(-24.), Vec3::splat(24.)));
        for _ in 0..40 {
            scene.tick(&world, Vec3::splat(9999.), 0.015);
            tick(&world, &mut scene, &physics, None, 0.015);
        }
        assert_eq!(
            scene.entity_makers.diagnostics.spawned, 1,
            "no respawn while the instance sits at the maker"
        );
        scene.states[current].killed = true;
        for _ in 0..40 {
            scene.tick(&world, Vec3::splat(9999.), 0.015);
            tick(&world, &mut scene, &physics, None, 0.015);
        }
        assert_eq!(scene.entity_makers.requests.len(), 2);
        fulfill(&mut world, &mut scene);
        assert_eq!(scene.entity_makers.diagnostics.spawned, 2);
    }

    #[test]
    fn adjacent_force_spawns_block_before_first_bounds_lookup_succeeds() {
        let mut world = maker_world(&[("spawnflags", "8")]);
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        for _ in 0..2 {
            scene.send(4, "ForceSpawn", "");
            scene.tick(&world, Vec3::ZERO, 0.015);
            tick(&world, &mut scene, &physics, None, 0.015);
            fulfill(&mut world, &mut scene);
        }
        assert_eq!(scene.entity_makers.diagnostics.spawned, 1);
        assert_eq!(scene.entity_makers.diagnostics.failed, 1);
    }

    #[test]
    fn preserved_original_motion_does_not_move_the_template() {
        let mut world = maker_world(&[]);
        world.entities[1]
            .properties
            .push(("spawnflags".into(), "1".into()));
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        assert!(!scene.states[2].killed);
        scene.states[2].origin = Vec3::splat(91.);
        scene.states[2].rotation = Quat::from_rotation_x(1.);
        scene.send(4, "ForceSpawn", "");
        scene.tick(&world, Vec3::ZERO, 0.015);
        tick(&world, &mut scene, &physics, None, 0.015);
        let a = &scene.entity_makers.requests[0];
        assert!(a.origin.abs_diff_eq(Vec3::new(500., 100., 0.), 0.01));
        assert!(a.angles.abs_diff_eq(Vec3::new(0., 90., 0.), 0.01));
    }

    #[test]
    fn kill_stops_autospawn_and_a_runtime_copy_owns_its_own_think() {
        let mut world = maker_world(&[("spawnflags", "1")]);
        let mut scene = Scene::new(&world);
        let physics = Physics::new(&world);
        scene.send(4, "Kill", "");
        scene.tick(&world, Vec3::ZERO, 0.015);
        tick(&world, &mut scene, &physics, None, 0.015);
        assert!(scene.states[4].killed);
        assert!(scene.entity_makers.requests.is_empty());
        let copy = world.entities[4].clone();
        let spawned = scene.spawn_entity(&mut world, copy);
        tick(&world, &mut scene, &physics, None, 0.015);
        assert_eq!(scene.entity_makers.requests.len(), 2);
        assert!(scene
            .entity_makers
            .requests
            .iter()
            .all(|req| req.maker == spawned));
    }

    #[test]
    fn a_maker_without_a_template_is_removed() {
        let world = World {
            entities: vec![
                entity(&[("classname", "worldspawn"), ("origin", "0 0 0")]),
                entity(&[
                    ("classname", "env_entity_maker"),
                    ("targetname", "bare"),
                    ("origin", "0 0 0"),
                ]),
            ],
            ..Default::default()
        };
        let scene = Scene::new(&world);
        assert!(scene.states[1].killed);
        assert_eq!(scene.entity_makers.diagnostics.removed, 1);
    }
}
