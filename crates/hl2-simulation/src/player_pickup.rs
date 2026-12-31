//! +USE carry of small physics props: CPlayerPickupController (SDK
//! weapon_physcannon.cpp), CHL2_Player::PickupObject / CBasePlayer::CanPickupObject
//! (35 kg, 128 units). What Use reaches is found in `player_use`. SDK behavior, not
//! compared with retail; the hold shares the gravity gun's CGrabController port.
use crate::{
    entities::{number, Scene},
    gameplay::{Inventory, Weapon},
    grab::{self, GrabController, DOT_30DEGREE, HOLD_MAX_ERROR, SCALE},
    physics::{drives::spin_by, is_projectile_entity, Physics},
    player_use::UseView,
};
use glam::Vec3;
use modkit_core::World;
use std::collections::BTreeMap;

pub const USE_DENY: &str = "HL2Player.UseDeny";

/// CHL2_Player::PickupObject -> CanPickupObject(pObject, 35, 128).
pub const MAX_MASS: f32 = 35.;
pub const MAX_SIZE: f32 = 128.;
/// SF_PHYSBOX_IGNOREUSE.
const PHYSBOX_IGNORES_USE: u32 = 0x2000;
/// player_throwforce (weapon_physcannon.cpp ConVar default).
pub const THROW_FORCE: f32 = 1000.;
/// CBasePlayer::CanPickupObject for our Rapier props: a dynamic (VPhysics, motion
/// enabled) prop or supply body of at most 35 kg whose collision box is at most 128 on
/// every axis (world AABB here; the SDK uses the OBB size), or one that a pickup sets moving.
pub fn can_pickup(world: &World, physics: &Physics, id: usize) -> bool {
    // Thrown frags, physics props and loose CItem supplies expose PickupObject.
    if physics.no_pickup.contains(&id) {
        return false;
    }
    let grenade = is_projectile_entity(id) && physics.dynamic.contains_key(&id);
    if !grenade
        && !world.entities.get(id).is_some_and(|e| {
            e.class().starts_with("prop_physics")
                || e.class() == "item_item_crate"
                || e.class() == "func_physbox"
                    && number(e, "spawnflags", 0.) as u32 & PHYSBOX_IGNORES_USE == 0
                || source_assets::models::supply_model(e.class()).is_some()
        })
    {
        return false;
    }
    let size = grab::half_extents(physics, id) * 2.;
    grab::body_mass(physics, id).is_some_and(|m| m <= MAX_MASS) && size.max_element() <= MAX_SIZE
}

impl Inventory {
    /// True while a prop is carried with +USE (the weapon is holstered).
    pub fn carrying(&self) -> bool {
        self.carry.is_some()
    }
    /// A Use press while carrying: ClearUseEntity -> Use(USE_OFF) -> Shutdown. True when
    /// something was let go of, which is all that press does.
    pub fn drop_carried(
        &mut self,
        weapons: &BTreeMap<String, Weapon>,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
    ) -> bool {
        let carried = self.carry.is_some();
        self.carry_shutdown(weapons, physics, scene, world, false);
        carried
    }
    /// ForceDropOfCarriedPhysObjects: out of the hands or the gravity gun.
    pub fn force_drop(
        &mut self,
        weapons: &BTreeMap<String, Weapon>,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
    ) {
        self.drop_carried(weapons, world, scene, physics);
        self.physcannon_release(physics, scene, world, false);
    }
    /// PickupObject on the prop `id` the player used. `false` for what is not carried.
    pub fn pick_up(
        &mut self,
        weapons: &BTreeMap<String, Weapon>,
        (world, scene): (&World, &mut Scene),
        physics: &mut Physics,
        id: usize,
        view: &UseView,
    ) -> bool {
        if !can_pickup(world, physics, id) {
            return false;
        }
        let (forward, feet) = (view.forward, view.feet);
        // Can't pick up what you're standing on.
        if physics
            .impact_ray(feet + Vec3::Z * 2., -Vec3::Z, 4.)
            .is_some_and(|hit| hit.entity == id)
        {
            return true;
        }
        // Init: the active weapon must holster (CanHolster; a gravity gun that holds
        // something refuses).
        if !self.can_holster() || self.physcannon.held.is_some() {
            return true;
        }
        let Some(mut grab) = GrabController::attach(physics, id, forward, true, Some(DOT_30DEGREE))
        else {
            return true;
        };
        grab.carry_angles = crate::grab::CarryAngles::for_entity(world, id);
        self.holster_hooks(weapons, scene.time);
        // AttachEntity: the object's impact sound against the player as feedback
        // (PhysicsImpactSound volume 1, speed 64; the player material is "player").
        if let Some(name) = physics
            .prop_materials
            .get(&id)
            .and_then(|prop| world.surface_materials.get(prop))
            .and_then(|surface| {
                source_assets::surfaceprops::impact_sound(
                    surface,
                    world.surface_materials.get("player"),
                    64.,
                )
            })
        {
            scene.sounds.push(crate::sounds::SoundRequest {
                origin: grab::center(physics, id),
                volume: Some(1.),
                ..name.into()
            });
        }
        self.carry = Some(grab);
        scene.prop_physgun_pickup(world, id, crate::entities::PhysGunPickup::Player);
        true
    }
    /// CBasePlayer::PostThink -> CPlayerPickupController::Use(USE_SET) every tick:
    /// attack held throws (player_throwforce x mass factor), attack2 held or a hold
    /// error above 12 drops, otherwise UpdateObject.
    #[allow(clippy::too_many_arguments)]
    pub fn carry_tick(
        &mut self,
        weapons: &BTreeMap<String, Weapon>,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        eye: Vec3,
        forward: Vec3,
        feet: Vec3,
        crouched: bool,
        primary: bool,
        secondary: bool,
    ) {
        let Some(grab) = self.carry.as_ref() else {
            return;
        };
        let id = grab.entity;
        if secondary
            || grab.error > HOLD_MAX_ERROR
            || !physics.dynamic.contains_key(&id)
            || scene.states.get(id).is_some_and(|state| state.killed)
        {
            self.carry_shutdown(weapons, physics, scene, world, false);
            return;
        }
        if primary {
            self.carry_shutdown(weapons, physics, scene, world, true);
            // OnPhysGunDrop(THROWN_BY_PLAYER): m_bThrownByPlayer.
            physics.thrown_by_player.insert(id);
            let Some(mass) = grab::body_mass(physics, id) else {
                return;
            };
            // massFactor = RemapVal(clamp(mass, 0.5, 15), 0.5, 15, 0.5, 4).
            let factor = 0.5 + (mass.clamp(0.5, 15.) - 0.5) / 14.5 * 3.5;
            let impulse = forward.normalize_or_zero() * THROW_FORCE * factor;
            // ApplyTorqueCenter takes a world impulse in degrees. Detach restored the
            // body's inertia. Only the linear impulse needs the inch-to-metre scale.
            let torque = Vec3::new(self.random(), self.random(), self.random()) * 10. * factor;
            if let Some(body) = physics
                .dynamic
                .get(&id)
                .and_then(|h| physics.bodies.get_mut(*h))
            {
                body.apply_impulse(impulse * SCALE, true);
                let delta = spin_by(body, torque * (std::f32::consts::PI / 180.));
                body.set_angvel(body.angvel() + delta, true);
            }
            return;
        }
        let keep = self
            .carry
            .as_mut()
            .is_some_and(|grab| grab.update(physics, eye, forward, feet, crouched, HOLD_MAX_ERROR));
        if !keep {
            self.carry_shutdown(weapons, physics, scene, world, false);
        }
    }
    /// Shutdown: DetachEntity (clear the velocity when a dropped object touches
    /// something, else clamp it), then Deploy the holstered weapon again.
    pub(crate) fn carry_shutdown(
        &mut self,
        weapons: &BTreeMap<String, Weapon>,
        physics: &mut Physics,
        scene: &mut Scene,
        world: &World,
        thrown: bool,
    ) {
        let Some(grab) = self.carry.take() else {
            return;
        };
        let touching = !thrown && physics.entity_in_contact(grab.entity);
        grab.detach(physics, touching);
        scene.prop_physgun_drop(world, grab.entity);
        self.redeploy(weapons, scene.time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};

    fn world() -> World {
        World {
            entities: vec![modkit_core::Entity {
                properties: vec![("classname".into(), "prop_physics".into())],
            }],
            ..Default::default()
        }
    }
    /// A floating 16-unit cube prop (entity 0) of `mass` kg at `at` (synthetic).
    fn prop(at: Vec3, mass: f32) -> Physics {
        box_prop(at, mass, Vec3::splat(8. * SCALE))
    }

    fn box_prop(at: Vec3, mass: f32, half_metres: Vec3) -> Physics {
        let mut physics = Physics::default();
        let body = physics.bodies.insert(
            RigidBodyBuilder::dynamic()
                .gravity_scale(0.)
                .translation(at * SCALE),
        );
        let (bodies, colliders) = (&mut physics.bodies, &mut physics.colliders);
        colliders.insert_with_parent(
            ColliderBuilder::cuboid(half_metres.x, half_metres.y, half_metres.z)
                .mass(mass)
                .user_data(1),
            body,
            bodies,
        );
        physics.dynamic.insert(0, body);
        physics.tick(0.015);
        physics
    }
    /// A press of the Use key: lets go of what is carried, or picks up what is found.
    #[allow(clippy::too_many_arguments)]
    fn press(
        inv: &mut Inventory,
        weapons: &BTreeMap<String, Weapon>,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        eye: Vec3,
        forward: Vec3,
        feet: Vec3,
        crouched: bool,
    ) -> bool {
        let view = UseView::new(eye, forward, feet, crouched);
        inv.drop_carried(weapons, world, scene, physics)
            || scene.find_use(world, physics, &view).is_some_and(|found| {
                inv.pick_up(weapons, (world, scene), physics, found.entity, &view)
            })
    }
    fn pistol() -> BTreeMap<String, Weapon> {
        BTreeMap::from([(
            "weapon_pistol".to_owned(),
            Weapon {
                class: "weapon_pistol".into(),
                magazine: 18,
                default_clip: 18,
                ..Default::default()
            },
        )])
    }

    #[test]
    fn use_picks_up_a_small_prop_holds_it_and_throws_with_the_mass_factor() {
        let world = world();
        let weapons = pistol();
        let mut scene = Scene::new(&world);
        let mut physics = prop(Vec3::new(60., 0., 50.), 5.);
        // With the HEV suit (without it the player always walks at 150).
        let mut inv = Inventory::default();
        inv.suit = true;
        inv.give("weapon_pistol", &weapons, 0.);
        let eye = Vec3::Z * 64.;
        let forward = Vec3::new(1., 0., -0.2).normalize();
        assert!(press(
            &mut inv,
            &weapons,
            &world,
            &mut scene,
            &mut physics,
            eye,
            forward,
            Vec3::ZERO,
            false
        ));
        assert!(inv.carrying());
        // EnableSprint(false): hl2_normspeed while carrying.
        assert_eq!(inv.player_max_speed(), Some(190.));
        assert!(inv.viewmodel_effects(0.).sprites.is_empty());
        // Held: carried toward 24 + 2r in front of the eye, gravity off.
        for t in 0..60 {
            scene.time = f64::from(t) * 0.015;
            inv.carry_tick(
                &weapons,
                &world,
                &mut scene,
                &mut physics,
                eye,
                forward,
                Vec3::ZERO,
                false,
                false,
                false,
            );
            physics.tick(0.015);
        }
        let held = grab::center(&physics, 0).unwrap();
        assert!(held.x > 40. && held.x < 90., "{held}");
        assert!(inv.carrying());
        // Attack throws: 1000 x RemapVal(5, 0.5, 15, 0.5, 4) / 5 kg along the aim.
        inv.carry_tick(
            &weapons,
            &world,
            &mut scene,
            &mut physics,
            eye,
            forward,
            Vec3::ZERO,
            false,
            true,
            false,
        );
        assert!(!inv.carrying());
        let factor = 0.5 + 4.5 / 14.5 * 3.5;
        let body = &physics.bodies[physics.dynamic[&0]];
        let v = Vec3::new(body.linvel().x, body.linvel().y, body.linvel().z) / SCALE;
        let throw = 1000. * factor / 5.;
        assert!(v.dot(forward) > throw - 10., "{v} vs {throw}");
        assert!(v.dot(forward) < throw + 300., "{v} vs {throw}");
        // The pistol was redeployed.
        assert_eq!(inv.active, "weapon_pistol");
        assert_eq!(inv.animation, "draw");
    }

    #[test]
    fn hand_throw_adds_world_torque_using_the_rotated_box_inertia() {
        let world = world();
        let mut scene = Scene::new(&world);
        let at = Vec3::new(50., 0., 64.);
        let mut physics = box_prop(at, 15., Vec3::new(0.2, 0.3, 0.4));
        assert!(physics.place_body(0, at, Vec3::Y * 90., Vec3::ZERO));
        let handle = physics.dynamic[&0];
        let mut inv = Inventory::default();
        let mut draws = inv.clone();
        inv.carry = GrabController::attach(&mut physics, 0, Vec3::X, true, None);
        assert!(inv.carrying());
        let prior = Vec3::new(0.1, -0.2, 0.3);
        physics.bodies[handle].set_angvel(prior, true);
        inv.carry_tick(
            &BTreeMap::new(),
            &world,
            &mut scene,
            &mut physics,
            Vec3::Z * 64.,
            Vec3::X,
            Vec3::ZERO,
            false,
            true,
            false,
        );
        // A 15 kg cuboid has Ixx = 15 * (0.3² + 0.4²) / 3 = 1.25 kg m².
        // The quarter turn swaps X and Y. The impulse factor at 15 kg is four.
        let inertia = Vec3::new(1., 1.25, 0.65);
        let random = Vec3::new(draws.random(), draws.random(), draws.random());
        let expected = prior + random * 40_f32.to_radians() / inertia;
        let actual = physics.bodies[handle].angvel();
        assert!(
            (actual - expected).length() < 1e-4,
            "{actual:?} vs {expected}"
        );
        assert_eq!(inv.random(), draws.random());
    }

    #[test]
    fn heavy_or_large_props_are_not_carried_and_use_again_drops() {
        let world = world();
        let weapons = pistol();
        let mut scene = Scene::new(&world);
        let eye = Vec3::Z * 64.;
        let mut heavy = prop(Vec3::new(50., 0., 64.), 40.);
        let mut inv = Inventory::default();
        assert!(!press(
            &mut inv,
            &weapons,
            &world,
            &mut scene,
            &mut heavy,
            eye,
            Vec3::X,
            Vec3::ZERO,
            false
        ));
        assert!(!inv.carrying());
        // Out of PLAYER_USE_RADIUS: not found.
        let mut far = prop(Vec3::new(200., 0., 64.), 5.);
        assert!(!press(
            &mut inv,
            &weapons,
            &world,
            &mut scene,
            &mut far,
            eye,
            Vec3::X,
            Vec3::ZERO,
            false
        ));
        let mut light = prop(Vec3::new(50., 0., 64.), 5.);
        assert!(press(
            &mut inv,
            &weapons,
            &world,
            &mut scene,
            &mut light,
            eye,
            Vec3::X,
            Vec3::ZERO,
            false
        ));
        assert!(inv.carrying());
        // +USE again: Use(USE_OFF) -> Shutdown, gravity restored.
        assert!(press(
            &mut inv,
            &weapons,
            &world,
            &mut scene,
            &mut light,
            eye,
            Vec3::X,
            Vec3::ZERO,
            false
        ));
        assert!(!inv.carrying());
        assert_eq!(light.bodies[light.dynamic[&0]].gravity_scale(), 0.);
    }

    #[test]
    fn changelevel_discards_grabs_even_if_a_new_body_reuses_both_ids() {
        let id = crate::physics::projectile_entity(1);
        let fresh = || {
            let mut physics = prop(Vec3::X * 32., 5.);
            let handle = physics.dynamic.remove(&0).unwrap();
            physics.bind_projectile_entity(handle, id);
            physics
        };
        let world = world();
        for by_hand in [true, false] {
            let mut old = fresh();
            let mut inv = Inventory::default();
            let grab = GrabController::attach(&mut old, id, Vec3::X, by_hand, None).unwrap();
            if by_hand {
                inv.carry = Some(grab);
            } else {
                inv.physcannon.held = Some(id);
                inv.physcannon.grab = Some(grab);
            }
            assert!(inv.held_mass(id).is_some());
            let mut next = fresh();
            let handle = next.dynamic[&id];
            assert_eq!(old.dynamic[&id], handle);
            let held = GrabController::attach(&mut next, id, Vec3::X, true, None).unwrap();
            assert!(next.drag_disabled.contains(&handle));

            inv.rebase_clock(40., 0.);
            assert!(inv.held_mass(id).is_none());
            assert!(inv.physcannon.held.is_none());
            inv.force_drop(&BTreeMap::new(), &world, &mut Scene::new(&world), &mut next);
            assert!(next.drag_disabled.contains(&handle));
            held.detach(&mut next, false);
            assert!(!next.drag_disabled.contains(&handle));
        }
    }

    #[test]
    fn use_picks_up_a_resting_thrown_frag_until_it_detonates() {
        use crate::projectiles::{frag_key, ProjectileKind, ProjectileSpawn, Projectiles};
        // Synthetic solid written for this test (not game data).
        let mut world = World::default();
        world.model_physics.insert(
            frag_key(),
            modkit_core::PhysicsSolid {
                mass: 1.,
                ..Default::default()
            },
        );
        let weapons = pistol();
        let mut scene = Scene::new(&world);
        let mut physics = Physics::new(&world);
        physics.colliders.insert(
            ColliderBuilder::cuboid(2000. * SCALE, 2000. * SCALE, 8. * SCALE)
                .translation(Vec3::new(0., 0., -8. * SCALE)),
        );
        physics.tick(0.015);
        let mut projectiles = Projectiles::default();
        projectiles.spawn(
            ProjectileSpawn {
                angles: None,
                kind: ProjectileKind::FragGrenade,
                position: Vec3::new(40., 0., 6.),
                velocity: Vec3::ZERO,
                angular_velocity: Vec3::ZERO,
                at: 0.,
                damage: 125.,
                radius: 250.,
                mass: 0.,
                lifetime: 3.,
                model: None,
                path: Vec::new(),
                speed: 0.,
                fly_sound: None,
                homing: None,
                target: None,
                gravity_scale: 1.,
            },
            &mut scene,
        );
        let step = |scene: &mut Scene, physics: &mut Physics, p: &mut Projectiles, t: u32| {
            scene.time = f64::from(t) * 0.015;
            p.tick(&world, scene, physics, Vec3::splat(9999.), false, 0.015);
            physics.tick(0.015);
        };
        for t in 0..40 {
            step(&mut scene, &mut physics, &mut projectiles, t);
        }
        let frag = crate::physics::projectile_entity(projectiles.active[0].id);
        assert!(can_pickup(&world, &physics, frag));
        // Ordinary traces (bullets, player movement) still skip the grenade.
        assert!(physics
            .impact_ray(Vec3::new(40., 0., 40.), -Vec3::Z, 60.)
            .is_none_or(|hit| hit.entity != frag));
        let mut inv = Inventory::default();
        inv.give("weapon_pistol", &weapons, 0.);
        // Looking down at the grenade from standing height (FindUseEntity's eye line).
        let eye = Vec3::Z * 64.;
        let forward = (Vec3::new(40., 0., 4.) - eye).normalize();
        assert!(press(
            &mut inv,
            &weapons,
            &world,
            &mut scene,
            &mut physics,
            eye,
            forward,
            Vec3::ZERO,
            false
        ));
        assert!(inv.carrying());
        assert_eq!(inv.carry.as_ref().unwrap().entity, frag);
        let held = physics.entity_body(frag).expect("held body");
        assert!(physics.drag_disabled.contains(&held));
        // Held: lifted off the floor in front of the eye; the fuse keeps running and
        // the detonation ends the carry (the entity is gone).
        for t in 40..120 {
            inv.carry_tick(
                &weapons,
                &world,
                &mut scene,
                &mut physics,
                eye,
                forward,
                Vec3::ZERO,
                false,
                false,
                false,
            );
            step(&mut scene, &mut physics, &mut projectiles, t);
        }
        assert!(
            projectiles.active[0].position.z > 20.,
            "{}",
            projectiles.active[0].position
        );
        for t in 120..230 {
            inv.carry_tick(
                &weapons,
                &world,
                &mut scene,
                &mut physics,
                eye,
                forward,
                Vec3::ZERO,
                false,
                false,
                false,
            );
            step(&mut scene, &mut physics, &mut projectiles, t);
        }
        assert!(projectiles.active.is_empty());
        inv.carry_tick(
            &weapons,
            &world,
            &mut scene,
            &mut physics,
            eye,
            forward,
            Vec3::ZERO,
            false,
            false,
            false,
        );
        assert!(!inv.carrying());
        assert!(!physics.dynamic.contains_key(&frag));
        assert!(!physics.drag_disabled.contains(&held));
    }

    #[test]
    fn prevent_pickup_spawnflag_blocks_use_and_gravity_gun_pickup() {
        // SF_PHYSPROP_PREVENT_PICKUP (0x200) on entity 0 (synthetic).
        let world = world();
        let mut physics = prop(Vec3::new(60., 0., 50.), 5.);
        assert!(can_pickup(&world, &physics, 0));
        assert!(crate::weapon_physcannon::can_pickup(&physics, 0));
        physics.no_pickup.insert(0);
        assert!(!can_pickup(&world, &physics, 0));
        assert!(!crate::weapon_physcannon::can_pickup(&physics, 0));
    }
}
