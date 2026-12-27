//! Host insertion of prepared runtime entities and copies of map templates.
use super::Gameplay;
use crate::world_swap::{NpcKind, npc_kind};
use glam::Vec3;
use hl2_simulation::{ai::spawn, physics::Physics};
use modkit_core::{BrushModel, Entity, ModelInstance};
use std::sync::{Arc, atomic::Ordering};

impl Gameplay {
    pub(super) fn check_capacity(&self, count: usize, limit: usize) -> Result<(), String> {
        if limit == 0 {
            return Ok(());
        }
        let live = self
            .runtime_entities
            .iter()
            .filter(|id| !self.scene.states[**id].killed)
            .count();
        if count > limit.saturating_sub(live) {
            return Err(format!(
                "{live} runtime entities alive, {count} requested (ED_Alloc: no free edicts; --max-edicts {limit})"
            ));
        }
        Ok(())
    }

    pub(super) fn fulfill_entity_makers(&mut self, physics: &mut Physics) {
        self.fulfill_with_limit(physics, spawn::MAX_EDICTS.load(Ordering::Relaxed));
    }

    fn fulfill_with_limit(&mut self, physics: &mut Physics, limit: usize) {
        let requests = std::mem::take(&mut self.scene.entity_makers.requests);
        // A maker may receive several ForceSpawn inputs in one tick. The
        // first-child marker separates those distinct template instances.
        for group in requests.chunk_by(|_, next| !next.first) {
            if self.check_capacity(group.len(), limit).is_err() {
                // No output here: retail fires OnEntityFailedSpawn only from the
                // space and gaze gates (simulated sim-side); a failed
                // CreateInstance returns silently (SDK env_entity_maker.cpp).
                self.scene.entity_makers.diagnostics.failed += 1;
                continue;
            }
            // From here all insertions are infallible under the same exclusive
            // borrow. In particular, do not re-read the limit partway through.
            let start = self.world.entities.len();
            for request in group {
                let copy = request.instantiate(&self.world, self.world.entities.len());
                let id = self.insert_thing(request.source, copy, physics);
                if request.velocity != Vec3::ZERO {
                    physics.add_entity_velocity(id, request.velocity, Vec3::ZERO);
                }
                let mut makers = std::mem::take(&mut self.scene.entity_makers);
                makers.adopt(&mut self.scene, request, Some(id));
                self.scene.entity_makers = makers;
            }
            // A parent may be a later child in the same template.
            for id in start..self.world.entities.len() {
                self.scene.setup_parent_for(&self.world, id);
            }
        }
    }

    /// What broken crates and resupplies drop: copies of the hidden templates that
    /// `crates::append_pool` had loaded with the map.
    pub(super) fn tick_crates(&mut self, physics: &mut Physics) {
        (self.scene).tick_crates(&self.world, &mut self.inventory, &self.weapons);
        for drop in std::mem::take(&mut self.scene.crates.spawns) {
            let label = hl2_simulation::crates::pool_label(&drop.class);
            let source = spawn::templates(&self.world, &label).first().copied();
            let room = self.check_capacity(1, spawn::MAX_EDICTS.load(Ordering::Relaxed));
            let made = room.and_then(|()| source.ok_or_else(|| "not loaded on this map".into()));
            match made {
                Ok(source) => {
                    let (id, at) = (self.world.entities.len(), (drop.origin, drop.angles));
                    let copy = spawn::instantiate_angles(&self.world, source, id, at.0, at.1);
                    let id = self.insert_thing(source, copy, physics);
                    if drop.settles {
                        self.scene.settle_item(id);
                    }
                }
                Err(error) => bevy::log::warn!("{}: {error}", drop.class),
            }
        }
    }

    /// A copy of a loaded thing: a weapon is an object that falls (CBaseCombatWeapon::FallInit)
    /// and that people pass over (COLLISION_GROUP_WEAPON); a vehicle can be driven.
    fn insert_thing(
        &mut self,
        source: usize,
        mut copy: (Entity, Option<ModelInstance>),
        physics: &mut Physics,
    ) -> usize {
        let weapon = copy.0.class().starts_with("weapon_");
        if let (true, Some(instance)) = (weapon, &mut copy.1) {
            (instance.kind, instance.solid) = ("prop_physics".into(), true);
        }
        let id = self.insert_copy(source, copy, physics);
        self.scene.copy_vehicle(&self.world, source, id);
        physics.add_vehicle_clip(&self.world, id);
        if weapon {
            physics.set_weapon_group(id);
        }
        id
    }

    /// CreateEntityByName + DispatchSpawn + Activate of a copy of a loaded entity (an F4
    /// class template or a maker's template NPC; DESIGN 14r part A): the template's
    /// keyvalues at `origin` facing `yaw` (with `overrides` replacing keys), its model
    /// instance, colliders, AI actor, movement registration and (next frame) draws.
    /// The map's World grows in place (no copy while nothing else holds it).
    pub fn create_from_template(
        &mut self,
        template: usize,
        origin: Vec3,
        yaw: f32,
        overrides: &[(&str, String)],
        physics: &mut Physics,
    ) -> Result<usize, String> {
        self.check_capacity(1, spawn::MAX_EDICTS.load(Ordering::Relaxed))?;
        let (mut new_entity, instance) = spawn::instantiate(
            &self.world,
            template,
            self.world.entities.len(),
            origin,
            yaw,
        );
        // Keyvalues set before DispatchSpawn (maker spawnflags, npc_create's name,
        // ent_create's targetname/squadname).
        for (key, value) in overrides {
            new_entity
                .properties
                .retain(|(k, _)| !k.eq_ignore_ascii_case(key));
            new_entity.properties.push(((*key).into(), value.clone()));
        }
        let id = self.insert_copy(template, (new_entity, instance), physics);
        self.scene.ai_set_yaw(id, yaw);
        Ok(id)
    }

    /// The NPCs that move here, live or waiting in the spawn pool, one of which
    /// `spawn_copied_npc` copies for another of its kind.
    pub(crate) fn npc_kinds(&self) -> std::collections::BTreeSet<NpcKind> {
        let all = self.world.entities.iter().enumerate();
        let moving = all.filter(|(id, _)| self.npcs.has_actor(*id));
        moving.filter_map(|(_, e)| npc_kind(e)).collect()
    }

    /// The NPC to copy for a map file's: one of its class and model, or of its class when
    /// the file names no model.
    pub(crate) fn npc_source(&self, entity: &Entity) -> Option<usize> {
        let kind = npc_kind(entity)?;
        let moving = |&(id, _): &(usize, &Entity)| self.npcs.has_actor(id);
        let all = || self.world.entities.iter().enumerate().filter(moving);
        let same = all().find(|(_, e)| npc_kind(e).as_ref() == Some(&kind));
        let any = || entity.get("model").is_none().then_some(());
        let class = || all().find(|(_, e)| e.class().eq_ignore_ascii_case(&kind.0));
        same.or_else(|| any().and_then(|()| class()))
            .map(|(id, _)| id)
    }

    /// CreateEntityByName + DispatchSpawn of an NPC a map file adds: its own keys, with the
    /// model, movement and draws of one of its kind.
    pub(crate) fn spawn_copied_npc(
        &mut self,
        entity: Entity,
        physics: &mut Physics,
    ) -> Result<usize, String> {
        let class = entity.class().to_ascii_lowercase();
        let source = self.npc_source(&entity);
        let source = source.ok_or_else(|| format!("no {class} to copy"))?;
        self.check_capacity(1, spawn::MAX_EDICTS.load(Ordering::Relaxed))?;
        let yaw = entity.get("angles").and_then(modkit_core::parse_vec3);
        let yaw = yaw.map_or(0., |angles| angles.y);
        let next = self.world.entities.len();
        let (_, instance) = spawn::instantiate(&self.world, source, next, entity.origin(), yaw);
        let weapon = entity.get("additionalequipment").unwrap_or("").to_owned();
        let id = self.insert_copy(source, (entity, instance), physics);
        self.scene.ai_set_yaw(id, yaw);
        self.ai.set_equipment(id, &class, &weapon);
        self.npcs.set_locomotion(id, &weapon);
        let idle = hl2_simulation::entities::weapon_idle_activity(&weapon);
        let world = self.world.clone();
        self.scene.ai_set_activity(&world, id, idle);
        Ok(id)
    }

    fn insert_copy(
        &mut self,
        template: usize,
        (entity, instance): (Entity, Option<ModelInstance>),
        physics: &mut Physics,
    ) -> usize {
        let id = self.insert_reserved(entity, instance, physics);
        self.npcs.copy_actor(template, id);
        self.render_spawns.push((template, id));
        id
    }

    /// CreateEntityByName + DispatchSpawn's simulation part for any runtime entity:
    /// append it (and its model instance, whose id must be the next entity id) to the
    /// map's World in place, its spawn state, colliders and AI actor. The host draws it.
    pub fn insert_entity(
        &mut self,
        entity: modkit_core::Entity,
        instance: Option<modkit_core::ModelInstance>,
        physics: &mut Physics,
    ) -> Result<usize, String> {
        self.check_capacity(1, spawn::MAX_EDICTS.load(Ordering::Relaxed))?;
        Ok(self.insert_reserved(entity, instance, physics))
    }

    /// CreateEntityByName + DispatchSpawn for a brush entity built after the map loaded (an
    /// editor's or a mod's): `model` (its surfaces and brushes local to the entity origin, wound as a decoded map's)
    /// joins `World::brush_models` with the next free id, the entity names it as `*id`, and
    /// gets the colliders and (next frame) the model-lit draws a brush entity of its keys
    /// gets. Returns the entity id.
    pub fn insert_brush_entity(
        &mut self,
        mut model: BrushModel,
        mut entity: Entity,
        physics: &mut Physics,
    ) -> Result<usize, String> {
        self.check_capacity(1, spawn::MAX_EDICTS.load(Ordering::Relaxed))?;
        if Arc::strong_count(&self.world) > 1 {
            self.world_copies += 1;
        }
        let world = Arc::make_mut(&mut self.world);
        // Past every id the map compiled, physics included: a placed model never takes a
        // retail model's compiled solid (`brush_model_physics`, which func_physbox reads).
        let compiled = world.brush_model_physics.keys().map(|id| id + 1);
        let models = world.brush_models.iter().map(|m| m.id + 1);
        model.id = models.chain(compiled).max().unwrap_or(1);
        crate::assets::render_winding(model.surfaces.iter_mut());
        entity
            .properties
            .retain(|(k, _)| !k.eq_ignore_ascii_case("model"));
        entity
            .properties
            .push(("model".into(), format!("*{}", model.id)));
        world.brush_models.push(model);
        let id = self.insert_reserved(entity, None, physics);
        physics.add_brush_entity(&self.world, id);
        self.brush_reshapes.push(id);
        Ok(id)
    }

    /// Removes a brush entity, a map's or a runtime one: its colliders go now, and the
    /// `Kill` input hides its draws and ends its state as any killed entity's.
    pub fn remove_brush_entity(&mut self, id: usize, physics: &mut Physics) -> Result<(), String> {
        self.check_brush_entity(id)?;
        physics.remove_brush_entity(id);
        self.scene.send(id, "Kill", "");
        Ok(())
    }

    /// Puts a brush entity, a map's or a runtime one, at a new origin and/or Source angles
    /// (pitch, yaw, roll in degrees) now: traces meet it there at once and the next frame
    /// draws it there. A simulated physics object's body moves with its velocity kept.
    pub fn place_brush_entity(
        &mut self,
        id: usize,
        origin: Option<Vec3>,
        angles: Option<Vec3>,
        physics: &mut Physics,
    ) -> Result<(), String> {
        self.check_brush_entity(id)?;
        // A body moves in the physics world; its scene state follows only on the next tick.
        if let Some(pose) = physics.entity_pose(id) {
            let state = &mut self.scene.states[id];
            (state.origin, state.rotation) = pose;
        }
        let rotation = angles.map(hl2_simulation::physics::angles);
        self.scene.place_entity(&self.world, id, origin, rotation)?;
        let state = &self.scene.states[id];
        physics.teleport_body(id, state.origin, Some(state.rotation));
        physics.set_entity(id, state.origin, state.rotation, state.collides());
        physics.refresh_entity_queries();
        Ok(())
    }

    /// Gives a brush entity placed after the map loaded (`insert_brush_entity`) the shape
    /// `reshape` makes of its model (surfaces and brushes local to its origin, wound as a
    /// decoded map's; the old ones it reads are wound for rendering): collision changes now
    /// and the next frame draws it, at the same pose. The map's own brush entities are
    /// refused, as their baked light and other load-time data would not follow.
    pub fn reshape_brush_entity(
        &mut self,
        id: usize,
        physics: &mut Physics,
        reshape: impl FnOnce(&BrushModel) -> Result<BrushModel, String>,
    ) -> Result<(), String> {
        self.check_brush_entity(id)?;
        let name = self.world.entities[id].get("model").unwrap_or_default();
        let models = &self.world.brush_models;
        let model = models.iter().position(|m| name == format!("*{}", m.id));
        let sharing = self.world.entities.iter();
        let sharing = sharing.filter(|e| e.get("model") == Some(name)).count();
        // A runtime copy of a map entity shares the map's model.
        let model = model
            .filter(|_| self.runtime_entities.contains(&id) && sharing == 1)
            .ok_or_else(|| format!("entity {id} is not a brush placed after the map loaded"))?;
        if physics.dynamic.contains_key(&id) {
            return Err(format!("entity {id} is a simulated physics object"));
        }
        let mut shape = reshape(&models[model])?;
        shape.id = models[model].id;
        crate::assets::render_winding(shape.surfaces.iter_mut());
        if Arc::strong_count(&self.world) > 1 {
            self.world_copies += 1;
        }
        Arc::make_mut(&mut self.world).brush_models[model] = shape;
        physics.remove_brush_entity(id);
        physics.add_brush_entity(&self.world, id);
        let state = &self.scene.states[id];
        physics.set_entity(id, state.origin, state.rotation, state.collides());
        physics.refresh_entity_queries();
        if !self.brush_reshapes.contains(&id) {
            self.brush_reshapes.push(id);
        }
        Ok(())
    }

    fn check_brush_entity(&self, id: usize) -> Result<(), String> {
        let model = self.world.entities.get(id).and_then(|e| e.get("model"));
        if !model.is_some_and(|m| m.starts_with('*'))
            || self.scene.states.get(id).is_none_or(|s| s.killed)
        {
            return Err(format!("entity {id} is not a live brush entity"));
        }
        Ok(())
    }

    fn insert_reserved(
        &mut self,
        entity: Entity,
        instance: Option<ModelInstance>,
        physics: &mut Physics,
    ) -> usize {
        if Arc::strong_count(&self.world) > 1 {
            self.world_copies += 1;
        }
        let world = Arc::make_mut(&mut self.world);
        let id = self.scene.spawn_entity(world, entity.clone());
        if let Some(instance) = instance {
            debug_assert_eq!(instance.entity, Some(id));
            world.model_instances.push(instance.clone());
            physics.add_spawned_instance(world, &instance);
        }
        self.runtime_entities.push(id);
        self.ai.add_actor(id, &entity);
        self.request_weapon_assets(entity.class());
        id
    }
    /// One crab leaving a landed canister: a copy of the class's pool template at the
    /// attachment, falling to the ground (SDK HeadcrabCanisterSpawnHeadcrabThink).
    pub(super) fn spawn_canister_crab(
        &mut self,
        request: &hl2_simulation::headcrab_canisters::CrabRequest,
        physics: &mut Physics,
    ) {
        let template = if request.class == "npc_headcrab_poison" {
            self.black_crab_template()
        } else {
            spawn::templates(&self.world, request.class)
                .first()
                .copied()
        };
        let Some(template) = template else {
            self.scene.canisters.diagnostics.missing_template += 1;
            return;
        };
        let flags = self.world.entities[template]
            .get("spawnflags")
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(0)
            | hl2_simulation::npc_makers::SF_NPC_FALL_TO_GROUND;
        let _ = self.create_from_template(
            template,
            request.origin,
            request.yaw,
            &[("spawnflags", flags.to_string())],
            physics,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Entity, Gameplay, Physics, Vec3, spawn};
    use hl2_simulation::entities::entity_maker;
    use modkit_core::{World, movement::Player};

    fn entity(properties: &[(&str, &str)]) -> Entity {
        Entity {
            properties: properties
                .iter()
                .map(|&(k, v)| (k.into(), v.into()))
                .collect(),
        }
    }

    #[test]
    fn a_used_up_template_is_copied_for_who_brings_it() {
        let mut game = Gameplay::synthetic(World {
            entities: vec![
                entity(&[
                    ("classname", "npc_template_maker"),
                    ("TemplateName", "soldier"),
                    ("StartDisabled", "1"),
                ]),
                entity(&[
                    ("classname", "npc_combine_s"),
                    ("targetname", "soldier"),
                    ("spawnflags", "2048"),
                ]),
            ],
            ..Default::default()
        });
        let mut physics = Physics::new(&game.world);
        let turned = hl2_simulation::physics::angles(Vec3::Y * 90.);
        let bring =
            |game: &mut Gameplay, x| game.scene.bring_template("soldier", (Vec3::X * x, turned));
        use hl2_simulation::npc_makers::brought::Brought;
        assert_eq!(bring(&mut game, 1.), Brought::Here(1));
        assert_eq!(bring(&mut game, 2.), Brought::Copied);
        let player = Player::new(Vec3::splat(9000.));
        game.tick_npc_makers(&mut physics, &player, player.feet, Vec3::X);
        assert_eq!(game.runtime_entities, [2]);
        let copy = &game.scene.states[2];
        assert_eq!(copy.origin, Vec3::X * 2.);
        assert!(copy.rotation.abs_diff_eq(turned, 1e-4), "{}", copy.rotation);
        game.tick_npc_makers(&mut physics, &player, player.feet, Vec3::X);
        assert_eq!(game.runtime_entities, [2], "made once");
    }

    #[test]
    fn maker_capacity_is_atomic_per_instance_and_copies_keep_the_full_rotation() {
        let mut game = Gameplay::synthetic(World {
            entities: vec![
                entity(&[
                    ("classname", "env_entity_maker"),
                    ("EntityTemplate", "pair"),
                    ("OnEntitySpawned", "counter,Add,1,0,-1"),
                    ("OnEntityFailedSpawn", "counter,Add,10,0,-1"),
                ]),
                entity(&[
                    ("classname", "point_template"),
                    ("targetname", "pair"),
                    ("Template01", "child"),
                    ("Template02", "parent"),
                ]),
                entity(&[
                    ("classname", "prop_dynamic"),
                    ("targetname", "child"),
                    ("parentname", "parent"),
                    ("angles", "17 32 -41"),
                ]),
                entity(&[("classname", "prop_dynamic"), ("targetname", "parent")]),
                entity(&[("classname", "math_counter"), ("targetname", "counter")]),
            ],
            ..Default::default()
        });
        let mut physics = Physics::new(&game.world);
        for _ in 0..2 {
            game.scene.send(0, "ForceSpawn", "");
        }
        game.scene.tick(&game.world, Vec3::ZERO, 0.015);
        entity_maker::tick(&game.world, &mut game.scene, &physics, None, 0.015);
        assert_eq!(game.scene.entity_makers.requests.len(), 4);
        game.fulfill_with_limit(&mut physics, 3);
        game.scene.tick(&game.world, Vec3::ZERO, 0.015);
        assert_eq!(game.runtime_entities, [5, 6]);
        assert_eq!(game.render_spawns, [(2, 5), (3, 6)]);
        assert_eq!(game.scene.states[5].parent.as_ref().unwrap().entity, 6);
        assert_eq!(game.scene.entity_makers.diagnostics.spawned, 1);
        assert_eq!(game.scene.entity_makers.diagnostics.failed, 1);
        // 1 from OnEntitySpawned; the capacity rejection fires no
        // OnEntityFailedSpawn (retail: a failed CreateInstance is silent).
        assert_eq!(game.scene.states[4].value, 1.);
        assert!(
            game.scene.states[5]
                .rotation
                .abs_diff_eq(game.scene.states[2].rotation, 1e-5)
        );
    }

    /// A brush entity created after load collides at its origin, queues its draws and grows
    /// the world in place; removed, it stops colliding and is killed like any entity.
    #[test]
    fn a_runtime_brush_entity_collides_and_goes_when_removed() {
        let mut game = Gameplay::synthetic(World {
            entities: vec![entity(&[("classname", "info_player_start")])],
            ..Default::default()
        });
        let mut physics = Physics::new(&game.world);
        let half = Vec3::splat(16.);
        let model = modkit_core::BrushModel {
            id: 0,
            surfaces: Vec::new(),
            brushes: vec![modkit_core::Brush::cuboid(-half, half, 1)],
            mins: -half,
            maxs: half,
        };
        let placed = entity(&[("classname", "func_brush"), ("origin", "100 0 0")]);
        let id = game
            .insert_brush_entity(model, placed, &mut physics)
            .unwrap();
        physics.refresh_entity_queries();
        assert_eq!(game.world.entities[id].get("model"), Some("*1"));
        assert_eq!(game.brush_reshapes, [id]);
        assert_eq!(game.world_copies, 0, "the world grew in place");
        let ray = (Vec3::ZERO, Vec3::new(200., 0., 0.));
        let hit = physics.projectile_ray(ray.0, ray.1, &[]).unwrap();
        assert_eq!(hit.entity, id);
        assert!((hit.position.x - 84.).abs() < 0.5, "{hit:?}");
        // The player's hull stops at it too (movement sweeps entity colliders).
        use modkit_core::movement::CollisionWorld;
        let hull = (Vec3::new(-16., -16., 0.), Vec3::new(16., 16., 72.));
        let walk = |p: &Physics| {
            p.trace_hull(
                Vec3::new(0., 0., -20.),
                Vec3::new(200., 0., -20.),
                hull.0,
                hull.1,
            )
        };
        assert!((walk(&physics).fraction * 200. - 68.).abs() < 0.5);
        game.remove_brush_entity(id, &mut physics).unwrap();
        physics.refresh_queries();
        assert!(physics.projectile_ray(ray.0, ray.1, &[]).is_none());
        assert_eq!(walk(&physics).fraction, 1.);
        game.scene.tick(&game.world, Vec3::ZERO, 0.015);
        assert!(game.scene.states[id].killed);
        assert!(game.remove_brush_entity(id, &mut physics).is_err());
        assert!(
            game.remove_brush_entity(0, &mut physics).is_err(),
            "not a brush entity"
        );
    }

    /// A placed brush moved and turned is met where it now stands and nowhere else, at once,
    /// and the tick keeps it there.
    #[test]
    fn a_brush_entity_moves_and_turns_at_once_and_stays() {
        let half = Vec3::new(16., 64., 16.);
        let mut game = Gameplay::synthetic(World {
            entities: vec![entity(&[("classname", "info_player_start")])],
            ..Default::default()
        });
        let mut physics = Physics::new(&game.world);
        let model = modkit_core::BrushModel {
            id: 0,
            surfaces: Vec::new(),
            brushes: vec![modkit_core::Brush::cuboid(-half, half, 1)],
            mins: -half,
            maxs: half,
        };
        let placed = entity(&[("classname", "func_brush"), ("origin", "100 0 0")]);
        let id = game
            .insert_brush_entity(model, placed, &mut physics)
            .unwrap();
        let hit = |p: &Physics, y: f32| {
            let hit = p.projectile_ray(Vec3::new(0., y, 0.), Vec3::new(400., y, 0.), &[]);
            hit.map(|h| h.position.x.round())
        };
        let to = Some(Vec3::new(300., 0., 0.));
        game.place_brush_entity(id, to, None, &mut physics).unwrap();
        assert_eq!(
            (hit(&physics, 0.), hit(&physics, 60.)),
            (Some(284.), Some(284.))
        );
        let turn = Some(Vec3::new(0., 90., 0.));
        game.place_brush_entity(id, None, turn, &mut physics)
            .unwrap();
        for _ in 0..2 {
            assert_eq!((hit(&physics, 0.), hit(&physics, 60.)), (Some(236.), None));
            game.scene.tick(&game.world, Vec3::ZERO, 0.015);
            let s = &game.scene.states[id];
            physics.set_entity(id, s.origin, s.rotation, s.collides());
            physics.refresh_entity_queries();
        }
        assert!(game.place_brush_entity(0, to, None, &mut physics).is_err());
        game.remove_brush_entity(id, &mut physics).unwrap();
        game.scene.tick(&game.world, Vec3::ZERO, 0.015);
        let killed = game.place_brush_entity(id, to, None, &mut physics);
        assert!(killed.is_err(), "a killed brush stays gone");
    }

    /// A map's simulated physbox is moved by its body: the scene tick, which reads the body,
    /// keeps the new pose, and a turn alone keeps where physics has it now.
    #[test]
    fn a_simulated_physbox_moves_with_its_body() {
        let half = Vec3::splat(8.);
        let mut world = World {
            entities: vec![entity(&[
                ("classname", "func_physbox"),
                ("model", "*1"),
                ("origin", "0 0 50"),
            ])],
            brush_models: vec![modkit_core::BrushModel {
                id: 1,
                surfaces: Vec::new(),
                brushes: vec![modkit_core::Brush::cuboid(-half, half, 1)],
                mins: -half,
                maxs: half,
            }],
            ..Default::default()
        };
        let solid = modkit_core::PhysicsSolid {
            mass: 35.,
            surfaceprop: "metal".into(),
            ..Default::default()
        };
        world.brush_model_physics.insert(1, solid);
        let mut game = Gameplay::synthetic(world);
        let mut physics = Physics::new(&game.world);
        assert!(physics.dynamic.contains_key(&0));
        let to = Vec3::new(200., 0., 90.);
        game.place_brush_entity(0, Some(to), None, &mut physics)
            .unwrap();
        // The scene state is a tick behind a body that moved since.
        game.scene.states[0].origin = Vec3::ZERO;
        let turn = Some(Vec3::new(0., 90., 0.));
        game.place_brush_entity(0, None, turn, &mut physics)
            .unwrap();
        let (origin, rotation) = physics.entity_pose(0).unwrap();
        assert!((origin - to).length() < 0.01, "{origin}");
        assert!((rotation * Vec3::X - Vec3::Y).length() < 0.01, "{rotation}");
        assert!((game.scene.states[0].origin - to).length() < 0.01);
    }

    /// A placed brush takes its new shape at its current pose at once; a refused shape, the
    /// map's own brush entities and a model two entities share are left as they were.
    #[test]
    fn a_placed_brush_is_reshaped_where_it_stands() {
        let cube = |half: Vec3| modkit_core::BrushModel {
            id: 1,
            surfaces: Vec::new(),
            brushes: vec![modkit_core::Brush::cuboid(-half, half, 1)],
            mins: -half,
            maxs: half,
        };
        let retail = &[("classname", "func_brush"), ("model", "*1")];
        let mut game = Gameplay::synthetic(World {
            entities: vec![entity(retail)],
            brush_models: vec![cube(Vec3::ONE)],
            ..Default::default()
        });
        let mut physics = Physics::new(&game.world);
        let placed = entity(&[("classname", "func_brush"), ("origin", "100 0 0")]);
        let id = game
            .insert_brush_entity(cube(Vec3::splat(16.)), placed.clone(), &mut physics)
            .unwrap();
        assert_eq!(std::mem::take(&mut game.brush_reshapes), [id], "to draw");
        let (to, turn) = (Vec3::X * 300., Vec3::new(0., 90., 0.));
        game.place_brush_entity(id, Some(to), Some(turn), &mut physics)
            .unwrap();
        let hit = |p: &Physics, y: f32| {
            let hit = p.projectile_ray(Vec3::new(50., y, 0.), Vec3::new(400., y, 0.), &[]);
            hit.map(|h| h.position.x.round())
        };
        assert_eq!((hit(&physics, 0.), hit(&physics, 60.)), (Some(284.), None));
        let refused = game.reshape_brush_entity(id, &mut physics, |_| Err("no".into()));
        assert_eq!(refused, Err("no".into()));
        assert!(game.brush_reshapes.is_empty());
        assert_eq!(hit(&physics, 0.), Some(284.));
        // Long along its own x, which the turn points along world y.
        let long = |_: &modkit_core::BrushModel| Ok(cube(Vec3::new(64., 8., 8.)));
        for _ in 0..2 {
            game.reshape_brush_entity(id, &mut physics, long).unwrap();
            assert_eq!(
                (hit(&physics, 0.), hit(&physics, 60.)),
                (Some(292.), Some(292.))
            );
        }
        assert_eq!(game.brush_reshapes, [id], "drawn once");
        assert_eq!(game.world.entities[id].get("model"), Some("*2"));
        assert_eq!(game.world_copies, 0, "in place");
        // Placed with that pose and shape from the start, as a saved one is: met the same.
        let turned = [
            ("classname", "func_brush"),
            ("origin", "300 0 100"),
            ("angles", "0 90 0"),
        ];
        let shape = cube(Vec3::new(64., 8., 8.));
        game.insert_brush_entity(shape, entity(&turned), &mut physics)
            .unwrap();
        physics.refresh_entity_queries();
        let (from, to) = (Vec3::new(50., 60., 100.), Vec3::new(400., 60., 100.));
        let hit = physics.projectile_ray(from, to, &[]).unwrap();
        assert_eq!(hit.position.x.round(), 292.);
        let map = game.reshape_brush_entity(0, &mut physics, long);
        assert!(map.unwrap_err().contains("not a brush placed"));
        game.insert_entity(game.world.entities[id].clone(), None, &mut physics)
            .unwrap();
        assert!(game.reshape_brush_entity(id, &mut physics, long).is_err());
    }

    /// A body asleep on a placed brush wakes and falls when the brush shrinks from under it.
    #[test]
    fn a_body_at_rest_falls_when_the_brush_under_it_shrinks() {
        let cube = |id, half: Vec3| modkit_core::BrushModel {
            id,
            surfaces: Vec::new(),
            brushes: vec![modkit_core::Brush::cuboid(-half, half, 1)],
            mins: -half,
            maxs: half,
        };
        let mut world = World {
            entities: vec![entity(&[
                ("classname", "func_physbox"),
                ("model", "*1"),
                ("origin", "40 0 17"),
            ])],
            brush_models: vec![cube(1, Vec3::splat(8.))],
            ..Default::default()
        };
        let solid = modkit_core::PhysicsSolid {
            mass: 35.,
            surfaceprop: "metal".into(),
            ..Default::default()
        };
        world.brush_model_physics.insert(1, solid);
        let mut game = Gameplay::synthetic(world);
        let mut physics = Physics::new(&game.world);
        let floor = entity(&[("classname", "func_brush"), ("origin", "0 0 0")]);
        let id = game
            .insert_brush_entity(cube(0, Vec3::new(64., 64., 8.)), floor, &mut physics)
            .unwrap();
        let settle = |physics: &mut Physics| {
            (0..400).for_each(|_| physics.tick(0.015));
            physics.entity_pose(0).unwrap().0.z
        };
        assert!((settle(&mut physics) - 16.).abs() < 1.);
        assert!(physics.bodies[physics.dynamic[&0]].is_sleeping());
        game.reshape_brush_entity(id, &mut physics, |_| Ok(cube(0, Vec3::splat(8.))))
            .unwrap();
        assert!(settle(&mut physics) < -100.);
    }

    /// A placed brush model takes an id past every compiled one, physics solids included,
    /// so a retail model's solid (which func_physbox reads) never applies to it.
    #[test]
    fn a_placed_brush_model_never_takes_a_compiled_solid() {
        let mut world = World {
            entities: vec![entity(&[("classname", "info_player_start")])],
            ..Default::default()
        };
        let half = Vec3::splat(8.);
        let model = |id| modkit_core::BrushModel {
            id,
            surfaces: Vec::new(),
            brushes: vec![modkit_core::Brush::cuboid(-half, half, 1)],
            mins: -half,
            maxs: half,
        };
        world.brush_models.push(model(1));
        // A compiled solid for a model the loader did not keep.
        world.brush_model_physics.insert(4, Default::default());
        let mut game = Gameplay::synthetic(world);
        let mut physics = Physics::new(&game.world);
        let physbox = entity(&[("classname", "func_physbox"), ("origin", "0 0 0")]);
        let id = game
            .insert_brush_entity(model(0), physbox, &mut physics)
            .unwrap();
        assert_eq!(game.world.entities[id].get("model"), Some("*5"));
        assert!(!game.world.brush_model_physics.contains_key(&5));
        assert!(
            !physics.dynamic.contains_key(&id),
            "no compiled solid: static"
        );
    }

    #[test]
    fn poison_canister_uses_black_pool_when_poison_is_absent() {
        let mut game = Gameplay::synthetic(World {
            entities: vec![entity(&[
                ("classname", "npc_headcrab_black"),
                (spawn::POOL_KEY, "npc_headcrab_black"),
            ])],
            ..Default::default()
        });
        let mut physics = Physics::new(&game.world);
        game.spawn_canister_crab(
            &hl2_simulation::headcrab_canisters::CrabRequest {
                canister: 0,
                class: "npc_headcrab_poison",
                origin: Vec3::Z,
                yaw: 15.,
            },
            &mut physics,
        );
        assert_eq!(game.runtime_entities, [1]);
        assert_eq!(game.world.entities[1].class(), "npc_headcrab_black");
    }
}
