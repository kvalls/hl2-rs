//! What this tick's AI asked of the host: hits on the player, grenades, melee and combine balls.
use super::Gameplay;
use hl2_simulation::{func_tank, physics::Physics};
use modkit_core::movement::Player;

impl Gameplay {
    /// The mounted guns turn and fire, the player's for as long as he holds the attack key; then
    /// the NPCs think, those at the guns too.
    pub(super) fn think_npcs(
        &mut self,
        physics: &Physics,
        player: &Player,
        (eye, direction): (glam::Vec3, glam::Vec3),
        fly: bool,
        performance: Option<&crate::performance::Performance>,
    ) {
        for _ in 0..std::mem::take(&mut self.commander_presses) {
            self.ai.queue_commander_press(self.scene.time);
        }
        let operator = func_tank::Operator {
            feet: player.feet,
            eye,
            direction,
            dead: player.dead,
            attack: self.primary,
        };
        func_tank::tick(&self.world, &mut self.scene, physics, operator);
        let at_gun = &mut self.body.at_gun;
        (self.inventory).hands_on_gun(at_gun, &self.weapons, &self.scene);
        let state = self.ai_player_state(player, fly, direction);
        super::timed(performance, "sim_ai", || {
            self.ai.tick(
                &self.world,
                &mut self.scene,
                &mut self.npcs,
                physics,
                &[],
                state,
            );
        });
        self.scene.npc_knows_player = self.ai.npcs_knowing_player();
        let guns = &mut self.scene.tanks.out;
        self.ai.shots.append(&mut guns.shots);
        self.ai.muzzle_flashes.append(&mut guns.flashes);
    }
    pub(super) fn ai_player_state(
        &self,
        player: &Player,
        fly: bool,
        facing: glam::Vec3,
    ) -> hl2_simulation::ai::runtime::PlayerState {
        hl2_simulation::ai::runtime::PlayerState {
            facing,
            feet: player.feet,
            velocity: player.velocity,
            crouched: player.crouched,
            on_ground: player.grounded,
            dead: player.dead,
            suit: self.inventory.suit,
            noclip: fly,
            walks: player.wish_velocity != glam::Vec3::ZERO,
        }
    }
    /// This tick's actions. CHL2_Player::PlayerRunCommand: no +USE on a barnacle; and a ladder
    /// that takes the key keeps it from everything else. In a vehicle the key asks to get out,
    /// and the weapons are away.
    pub(super) fn take_actions(
        &mut self,
        player: &Player,
        physics: &Physics,
        facing: glam::Vec3,
        fly: bool,
    ) -> Vec<super::Action> {
        let mut actions = std::mem::take(&mut self.actions);
        let seated = self.scene.in_vehicle();
        let ladders = &mut self.scene.trains.player_ladders;
        // HIDEHUD_WEAPONSELECTION: neither here nor at a mounted gun does he choose a weapon.
        if seated || self.body.at_gun {
            actions.retain(|action| !action.of_weapons());
        }
        let elsewhere = fly || seated;
        if elsewhere {
            ladders.cancel();
        }
        let uses = |action: &super::Action| matches!(action, super::Action::Use);
        let taken = self.ai.player_held()
            || (!elsewhere && !player.dead)
                && actions.iter().any(uses)
                && ladders.press_use(player, physics, facing);
        actions.retain(|action| !(taken && uses(action)));
        actions
    }
    /// Props on a barnacle's tongue follow its tip.
    fn move_tongue_props(&mut self, physics: &mut Physics) {
        for (prop, velocity) in std::mem::take(&mut self.ai.prop_moves) {
            if let Some(body) = physics.entity_body(prop) {
                physics.set_body_velocity(body, velocity, glam::Vec3::ZERO);
            }
        }
    }
    /// The scanners' flash lights, and the manhacks' bumps: their lights, ManhackCut decals and
    /// pushes on props (kg in/s).
    fn apply_flyer_marks(&mut self, physics: &mut Physics) {
        for at in self.ai.take_scanner_lights() {
            let light = hl2_simulation::ai::scanner::flash::light(at);
            self.push_shot_effect(super::ShotEffect::Light(light));
        }
        let marks = std::mem::take(&mut self.ai.manhack_marks);
        for light in marks.lights {
            self.push_shot_effect(super::ShotEffect::Light(light));
        }
        for (prop, impulse, at) in marks.pushes {
            physics.impulse_at(prop, impulse / 39.37, at);
        }
        for (hit, material) in marks.decals {
            self.impacts
                .add_decal(hit, material, &self.world, physics, &self.scene);
        }
        for cop in marks.taken {
            self.hand_manhack(cop, physics);
        }
    }
    /// A cop takes a manhack off his belt: a new entity from its pool template, in his hand.
    fn hand_manhack(&mut self, cop: usize, physics: &mut Physics) {
        let template = hl2_simulation::ai::spawn::templates(&self.world, "npc_manhack");
        let origin = self.scene.states[cop].origin;
        let flags = hl2_simulation::ai::manhack::carried_flags(&self.world.entities[cop]);
        let made = (template.first().ok_or("no template".to_owned())).and_then(|&template| {
            let flags = [("spawnflags", flags.to_string())];
            self.create_from_template(template, origin, 0., &flags, physics)
        });
        match made {
            Ok(manhack) => {
                let world = self.world.clone();
                (self.ai).hand_manhack(&world, &mut self.scene, cop, manhack);
            }
            Err(e) => self
                .zombie_split_failures
                .push(format!("{cop} manhack: {e}")),
        }
    }
    pub(super) fn apply_ai_results(&mut self, physics: &mut Physics) {
        self.move_tongue_props(physics);
        self.apply_flyer_marks(physics);
        for hit in std::mem::take(&mut self.ai.player_hits) {
            if hit.damage > 0. {
                self.scene
                    .player_damage
                    .push(hl2_simulation::player_damage::DamageInfo::new(
                        hit.damage,
                        hl2_simulation::player_damage::DMG_CLUB,
                        self.scene.states[hit.attacker].origin,
                    ));
            }
            self.player_impulse += hit.impulse;
            if let Some(fade) = hit.fade {
                self.scene.screen_fades.push(fade);
            }
            // ViewPunch needs the punch-angle path of the arsenal branch (not here).
        }
        self.throw_ai_frags();
        // NPC melee (stunstick swings on hated NPCs): DMG_CLUB through the shared hit path.
        for melee in std::mem::take(&mut self.ai.melee_hits) {
            let mut blood = Vec::new();
            let origin = self.scene.states[melee.attacker].origin + glam::Vec3::Z * 36.;
            hl2_simulation::gameplay::apply_hit(
                &self.world,
                &mut self.scene,
                physics,
                melee.damage,
                "",
                &hl2_simulation::physics::RayHit {
                    entity: melee.victim,
                    position: melee.position,
                    normal: -melee.direction,
                    hitgroup: 0,
                    bone: None,
                },
                melee.direction,
                true,
                hl2_simulation::gameplay::HitSource {
                    player: false,
                    npc: Some(melee.attacker),
                    origin,
                },
                &mut || self.ai.uniform(),
                &mut blood,
            );
            self.ai.npc_attacked(melee.victim, melee.attacker);
            for (hit, color) in blood {
                self.impacts
                    .add_blood(hit, color, &self.world, physics, &self.scene);
            }
        }
        // Elite combine balls (CreateCombineBall: sk_weapon_ar2_alt_fire_radius/mass/
        // duration; the AR2's own ball damage).
        for (owner, position, velocity) in self.ai.take_ball_launches() {
            let Some(ar2) = self.weapons.get("weapon_ar2") else {
                continue;
            };
            let launch = hl2_simulation::projectiles::ProjectileSpawn::basic(
                hl2_simulation::projectiles::ProjectileKind::CombineBall,
                position,
                velocity,
                self.scene.time,
                hl2_simulation::projectiles::Ballistics {
                    damage: ar2.secondary_damage,
                    radius: ar2.secondary_radius,
                    mass: ar2.secondary_mass,
                    lifetime: ar2.secondary_lifetime,
                },
            );
            self.projectiles
                .spawn_npc_ball(launch, owner, &mut self.scene);
        }
    }

    /// Combine grenade tosses: Fraggrenade_Create (NPC damage, 3.5 s fuse; the soldier
    /// is the thrower and the blast's attacker).
    fn throw_ai_frags(&mut self) {
        for (thrower, position, velocity, spin) in std::mem::take(&mut self.ai.grenade_tosses) {
            let damage = self.scene.skill.get("sk_npc_dmg_fraggrenade", 75.);
            let radius = self.scene.skill.get("sk_fraggrenade_radius", 250.);
            let at = self.scene.time;
            self.projectiles.spawn_npc(
                hl2_simulation::projectiles::ProjectileSpawn {
                    angles: Some(glam::Vec3::ZERO),
                    angular_velocity: spin,
                    ..hl2_simulation::projectiles::ProjectileSpawn::basic(
                        hl2_simulation::projectiles::ProjectileKind::FragGrenade,
                        position,
                        velocity,
                        at,
                        hl2_simulation::projectiles::Ballistics {
                            damage,
                            radius,
                            mass: 0.,
                            lifetime: 3.5,
                        },
                    )
                },
                thrower,
                &mut self.scene,
            );
        }
    }
}
