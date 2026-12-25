//! What the makers make: runtime copies of held NPCs (npc_template_maker) and of the entities a
//! point_template holds (env_entity_maker).
use super::Gameplay;
use hl2_simulation::npc_makers::entity_makers::Copy;
use hl2_simulation::physics::Physics;

impl Gameplay {
    pub(super) fn make_copies(&mut self, physics: &mut Physics) {
        self.tick_crates(physics);
        // npc_template_maker's NPCs after the first.
        for request in std::mem::take(&mut self.scene.makers.copy_requests) {
            let child = self
                .create_from_template(
                    request.template,
                    request.origin,
                    request.yaw,
                    &request.keys,
                    physics,
                )
                .ok();
            let world = self.world.clone();
            let mut makers = std::mem::take(&mut self.scene.makers);
            makers.adopt(&world, &mut self.scene, &request, child);
            self.scene.makers = makers;
        }
        for copy in std::mem::take(&mut self.scene.makers.copies) {
            let angles = hl2_simulation::projectiles::quat_angles(copy.rotation);
            let made = if self.world.entities[copy.source].is_actor() {
                self.create_from_template(copy.source, copy.origin, angles.y, &[], physics)
            } else {
                self.copy_thing(copy, angles, physics)
            };
            if let Err(error) = made {
                bevy::log::warn!("env_entity_maker: {error}");
            }
        }
    }

    /// What broken crates and resupplies drop (after @OrbitalMan's PR #5): copies of the hidden
    /// templates that `crates::append_pool` had loaded with the map.
    fn tick_crates(&mut self, physics: &mut Physics) {
        (self.scene).tick_crates(&self.world, &mut self.inventory, &self.weapons);
        for spawn in std::mem::take(&mut self.scene.crates.spawns) {
            let label = hl2_simulation::crates::pool_label(&spawn.class);
            let templates = hl2_simulation::ai::spawn::templates(&self.world, &label);
            let copy = |&source: &usize| Copy {
                source,
                origin: spawn.origin,
                rotation: hl2_simulation::physics::angles(spawn.angles),
            };
            let made = match templates.first().map(copy) {
                Some(copy) => self.copy_thing(copy, spawn.angles, physics),
                None => Err("not loaded on this map".into()),
            };
            match made {
                Ok(id) if spawn.settles => self.scene.settle_item(id),
                Ok(_) => {}
                Err(error) => bevy::log::warn!("{}: {error}", spawn.class),
            }
        }
    }

    /// An item, a weapon or a prop. A weapon is an object that falls (CBaseCombatWeapon::FallInit)
    /// and that people pass over (COLLISION_GROUP_WEAPON).
    fn copy_thing(
        &mut self,
        copy: Copy,
        angles: glam::Vec3,
        physics: &mut Physics,
    ) -> Result<usize, String> {
        let id = self.world.entities.len();
        let mut entity = self.world.entities[copy.source].clone();
        (entity.properties).retain(|(k, _)| k != hl2_simulation::ai::spawn::POOL_KEY);
        for (key, value) in [("origin", copy.origin), ("angles", angles)] {
            let own = |k: &String| k.eq_ignore_ascii_case(key);
            entity.properties.retain(|(k, _)| !own(k));
            let value = format!("{} {} {}", value.x, value.y, value.z);
            entity.properties.push((key.to_owned(), value));
        }
        // CItem::Spawn makes the same of an item.
        let weapon = entity.class().starts_with("weapon_")
            || source_assets::models::supply_model(entity.class()).is_some();
        let mut instance = (self.world.model_instances.iter())
            .find(|instance| instance.entity == Some(copy.source))
            .cloned();
        if let Some(instance) = &mut instance {
            instance.entity = Some(id);
            (instance.origin, instance.angles) = (copy.origin, angles);
            if weapon {
                (instance.kind, instance.solid) = ("prop_physics".into(), true);
            }
        }
        let id = self.insert_entity(entity, instance, physics)?;
        self.scene.copy_vehicle(&self.world, copy.source, id);
        physics.add_vehicle_clip(&self.world, id);
        if weapon {
            physics.set_weapon_group(id);
        }
        self.model_draws.push(id);
        self.spawn_log
            .push(serde_json::json!({"entity_maker":self.world.entities[id].class(),"entity":id,"origin":copy.origin.to_array(),"angles":angles.to_array()}));
        Ok(id)
    }
}
