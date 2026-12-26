//! weapon_physcannon (gravity gun) from the singleplayer SDK (weapon_physcannon.cpp:
//! CWeaponPhysCannon, CGrabController; player_pickup.cpp launch velocity) acting on the
//! existing Rapier prop bodies, and on manhacks through their AI (`npc`). The mega cannon,
//! ragdolls and other NPC grabs are out of scope. SDK behavior; VPhysics' shadow controller
//! lives in vphysics.dll (not in the SDK), so the hold uses a velocity-to-target
//! approximation ("native fit needed").
mod balls;
mod glow;
mod npc;
pub use npc::{NpcPhysgun, PhysgunNpc, DROP_SPEED};

use crate::{
    entities::Scene,
    gameplay::{activity_sequence, duration, play_sound, Inventory, Weapon},
    grab::{body_mass, center, GrabController, HOLD_MAX_ERROR, SCALE},
    physics::Physics,
};
use glam::Vec3;
use modkit_core::World;
use serde::Serialize;
use std::collections::BTreeMap;

/// physcannon_* and player cvar defaults (SDK ConVars; skill.cfg does not set them).
pub const MIN_FORCE: f32 = 700.;
pub const MAX_FORCE: f32 = 1500.;
pub const MAX_MASS: f32 = 250.;
pub const TRACE_LENGTH: f32 = 250.;
pub const PULL_FORCE: f32 = 4000.;
pub const CONE: f32 = 0.97;
/// hl2_normspeed / hl2_walkspeed (hl2_player.cpp ConVar defaults).
const NORM_SPEED: f32 = 190.;
const WALK_SPEED: f32 = 150.;

/// GetMotorSound: the CSoundPatch looping on the weapon (CHAN_STATIC, ATTN_NORM).
pub const MOTOR_SOUND: &str = "Weapon_PhysCannon.HoldSound";
fn motor(op: crate::sounds::PatchOp) -> crate::sounds::SoundRequest {
    crate::sounds::SoundRequest::patch(
        MOTOR_SOUND,
        crate::sounds::weapon_emitter("weapon_physcannon"),
        op,
    )
}
/// "Stop our looping sound": volume to 0 and pitch to 50 over 1 s (DetachObject,
/// PrimaryAttack's launch, CloseElements).
fn motor_wind_down(scene: &mut Scene) {
    use crate::sounds::PatchOp;
    scene.sounds.push(motor(PatchOp::Volume {
        volume: 0.,
        seconds: 1.,
    }));
    scene.sounds.push(motor(PatchOp::Pitch {
        pitch: 50.,
        seconds: 1.,
    }));
}

/// What the viewmodel/elements are doing (EFFECT_* and OpenElements/CloseElements).
#[derive(Clone, Debug, Default, Serialize)]
pub struct PhyscannonState {
    /// m_bActive with the held entity id.
    pub held: Option<usize>,
    /// m_bOpen and the "active" pose parameter (UTIL_Approach 0.1 per frame).
    pub open: bool,
    pub element_position: f32,
    element_destination: f32,
    next_primary: f64,
    next_secondary: f64,
    idle_at: f64,
    check_suppress: f64,
    element_debounce: f64,
    change_state: ElementChange,
    attack2_debounce: bool,
    deny_played: bool,
    /// m_EffectState == EFFECT_HOLDING without a held object: SecondaryAttack's
    /// DoEffect(EFFECT_HOLDING) while attack2 is held, until ItemPostFrame's
    /// DoEffect(EFFECT_READY) on release.
    pub holding_effect: bool,
    /// IN_ATTACK2 last frame (m_afButtonPressed).
    secondary_held: bool,
    /// The tick's buttons from Inventory::tick.
    buttons: (bool, bool),
    pub(crate) grab: Option<GrabController>,
    /// The center and blast sprites' ramps.
    pub glow: glow::Glow,
    /// The held thing is an NPC its AI flies, and what it is still to be told.
    pub holds_npc: bool,
    /// The held thing is a combine ball, and one that a holster dropped.
    pub holds_ball: bool,
    #[serde(skip)]
    dropped_ball: Option<(usize, Vec3)>,
    /// Where the player looks, from the latest frame.
    #[serde(skip)]
    aim: Vec3,
    #[serde(skip)]
    npc_events: Vec<(usize, NpcPhysgun)>,
    /// Launch/punt effect positions this frame (EFFECT_LAUNCH), host-drawn.
    pub launches: Vec<Vec3>,
    /// The newest EFFECT_LAUNCH (time, end position) for the beam, sparks and flash.
    pub last_launch: Option<(f64, Vec3)>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
enum ElementChange {
    #[default]
    None,
    Open,
    Closed,
}
/// Pickup_DefaultPhysGunLaunchVelocity: max force up to 100 kg, then a spline down to
/// the min force at 600 kg (masses capped at 1000).
pub fn launch_speed(mass: f32) -> f32 {
    if mass <= 100. {
        return MAX_FORCE;
    }
    let mass = mass.min(1000.);
    let t = ((mass - 100.) / 500.).clamp(0., 1.);
    MAX_FORCE + (MIN_FORCE - MAX_FORCE) * modkit_core::animation::simple_spline(t)
}
/// PuntVPhysics for one body: ApplyForceCenter(forward x 15000) and
/// ApplyForceOffset(forward x min(mass, 250) x 600) at the hit point (both impulses in
/// kg in/s). Downward punts reflect with z x -0.65. Returns (linear dv, offset impulse).
pub fn punt_impulse(forward: Vec3, mass: f32) -> (Vec3, Vec3) {
    let mut forward = forward;
    if forward.z < 0. {
        forward.z *= -0.65;
    }
    (
        forward * 15000. / mass.max(1e-3),
        forward * mass.min(MAX_MASS) * 600.,
    )
}

/// CBasePlayer::CanPickupObject with physcannon_maxmass for our Rapier props: a dynamic
/// body (VPhysics object) of at most 250 kg, or one that says it always can be (the gate over
/// the pit of ep1_citadel_00).
pub fn can_pickup(physics: &Physics, id: usize) -> bool {
    if physics.always_pickup.contains(&id) {
        return body_mass(physics, id).is_some();
    }
    if physics.no_pickup.contains(&id) {
        return false;
    }
    body_mass(physics, id).is_some_and(|m| m > 0. && m <= MAX_MASS)
}

/// Whether the gun takes hold of it: a body, an NPC its AI flies or a combine ball.
fn takes(physics: &Physics, scene: &Scene, id: usize) -> bool {
    can_pickup(physics, id) || npc::holdable(scene, id) || balls::listed(scene, id).is_some()
}

impl Inventory {
    pub(crate) fn physcannon_deploy(&mut self) {
        let held = self.physcannon.held;
        self.physcannon = PhyscannonState {
            held,
            ..Default::default()
        };
    }
    /// CWeaponPhysCannon::AttachObject's SetMaxSpeed while holding: hl2_walkspeed (150)
    /// plus (hl2_normspeed (190) - 150) x (1 - clamp(load / physcannon_maxmass)); sprint
    /// is disabled. DetachObject restores hl2_normspeed. The +USE carry only disables
    /// sprint (hl2_normspeed). None otherwise.
    /// The player's speed limit this step. Without the HEV suit CHL2_Player always walks
    /// (StartWalking at spawn, bWantWalking without the suit: hl2_walkspeed 150); native
    /// d1_trainstation_01 walks at ~150 u/s before the suit.
    pub fn player_max_speed(&self) -> Option<f32> {
        let speed = self.carry_max_speed();
        if self.suit {
            return speed;
        }
        Some(speed.map_or(WALK_SPEED, |s| s.min(WALK_SPEED)))
    }
    fn carry_max_speed(&self) -> Option<f32> {
        // CPlayerPickupController::Init: EnableSprint(false) while carrying with +USE.
        if self.carrying() {
            return Some(NORM_SPEED);
        }
        let grab = self.physcannon.grab.as_ref()?;
        let load = (grab.saved_mass / MAX_MASS).clamp(0., 1.);
        Some(WALK_SPEED + (NORM_SPEED - WALK_SPEED) * (1. - load))
    }
    /// CWeaponPhysCannon::CanHolster: not while holding.
    pub fn physcannon_can_holster(&self) -> bool {
        !(self.active == "weapon_physcannon" && self.physcannon.held.is_some())
    }
    pub(crate) fn physcannon_buttons(&mut self, primary: bool, secondary: bool) {
        self.physcannon.buttons = (primary, secondary);
    }
    fn cannon_send(&mut self, world: &World, weapon: &Weapon, activity: &str, time: f64) {
        let sequence = activity_sequence(world, weapon, activity);
        self.physcannon.idle_at = time + duration(world, weapon, &sequence);
        self.animate(&sequence, time);
    }
    /// The gravity gun's frame (ItemPreFrame then ItemPostFrame/ItemBusyFrame); call in
    /// the weapons stage with the eye, aim, player feet and crouch. Physics changes
    /// (punt/pull impulses, the hold velocity) take effect in the rigid-body step.
    #[allow(clippy::too_many_arguments)]
    pub fn physcannon_frame(
        &mut self,
        weapons: &BTreeMap<String, Weapon>,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        eye: Vec3,
        forward: Vec3,
        feet: Vec3,
        crouched: bool,
    ) {
        self.physcannon.launches.clear();
        scene.npc_physgun.append(&mut self.physcannon.npc_events);
        self.physcannon.aim = forward;
        if let Some((id, way)) = self.physcannon.dropped_ball.take() {
            let order = crate::combine_balls::Order::Drop(way);
            scene.combine_balls.orders.push((id, order));
        }
        if self.active != "weapon_physcannon" || self.health <= 0. {
            return;
        }
        let Some(weapon) = weapons.get("weapon_physcannon").cloned() else {
            return;
        };
        let time = scene.time;
        let forward = forward.normalize_or_zero();
        let s = &mut self.physcannon;
        s.show_effect(time);
        // ItemPreFrame: elements approach their destination; update a held object.
        s.element_position += (s.element_destination - s.element_position).clamp(-0.1, 0.1);
        let view = crate::grab::HoldView {
            eye,
            forward,
            feet,
            crouched,
        };
        if s.held.is_some() && !self.update_held(physics, scene, view) {
            self.detach(physics, scene, &weapon, world, true, false);
        }
        if time < self.owner_attack_until {
            return;
        }
        let (primary, secondary) = self.physcannon.buttons;
        let pressed2 = secondary && !self.physcannon.secondary_held;
        self.physcannon.secondary_held = secondary;
        // ItemPostFrame.
        if self.physcannon.held.is_none() {
            self.check_for_target(physics, scene, eye, forward, time);
            let s = &mut self.physcannon;
            if s.element_debounce < time && s.change_state != ElementChange::None {
                match s.change_state {
                    ElementChange::Open => self.open_elements(scene, &weapon, world, time),
                    _ => self.close_elements(scene, &weapon, world, time),
                }
                self.physcannon.change_state = ElementChange::None;
            }
        }
        if secondary && !self.physcannon.attack2_debounce {
            self.cannon_secondary(weapons, world, scene, physics, eye, forward, pressed2);
        } else {
            self.physcannon.deny_played = false;
            if self.physcannon.held.is_none() {
                self.physcannon.holding_effect = false;
            }
        }
        if !secondary {
            self.physcannon.attack2_debounce = false;
        }
        if primary {
            self.cannon_primary(&weapon, world, scene, physics, eye, forward, feet);
        } else if time > self.physcannon.idle_at {
            // WeaponIdle: shake (ACT_VM_RELOAD) while holding, else idle.
            let activity = if self.physcannon.held.is_some() {
                "ACT_VM_RELOAD"
            } else {
                "ACT_VM_IDLE"
            };
            self.cannon_send(world, &weapon, activity, time);
        }
    }
    fn open_elements(&mut self, scene: &mut Scene, weapon: &Weapon, world: &World, time: f64) {
        if self.physcannon.open {
            return;
        }
        play_sound(scene, weapon, "special2", world, "");
        self.physcannon.element_position = self.physcannon.element_position.max(0.);
        self.physcannon.element_destination = 1.;
        self.cannon_send(world, weapon, "ACT_VM_IDLE", time);
        self.physcannon.open = true;
    }
    fn close_elements(&mut self, scene: &mut Scene, weapon: &Weapon, world: &World, time: f64) {
        if !self.physcannon.open {
            return;
        }
        play_sound(scene, weapon, "melee_hit", world, "");
        self.physcannon.element_position = self.physcannon.element_position.min(1.);
        self.physcannon.element_destination = 0.;
        self.cannon_send(world, weapon, "ACT_VM_IDLE", time);
        self.physcannon.open = false;
        motor_wind_down(scene);
    }
    /// FindObjectTrace: a line to TraceLength x 4, then a 4-unit hull when it hit no
    /// entity. Returns (entity or world, fraction of the 1000 units, end).
    fn find_trace(
        physics: &Physics,
        scene: &Scene,
        eye: Vec3,
        forward: Vec3,
    ) -> Option<(usize, f32, Vec3)> {
        let length = TRACE_LENGTH * 4.;
        let line = physics.pick_ray(eye, forward, length);
        let line = balls::before(scene, (eye, forward), (length, 0.), line);
        let hit = match line {
            Some(hit) if hit.entity != usize::MAX => Some(hit),
            _ => {
                let hull = physics.pick_hull(eye, forward, length, Vec3::splat(4.));
                balls::before(scene, (eye, forward), (length, 4.), hull).or(line)
            }
        }?;
        Some((
            hit.entity,
            eye.distance(hit.position) / length,
            hit.position,
        ))
    }
    /// CheckForTarget: open the elements while aiming at a pickable object in range.
    fn check_for_target(
        &mut self,
        physics: &Physics,
        scene: &Scene,
        eye: Vec3,
        forward: Vec3,
        time: f64,
    ) {
        let s = &mut self.physcannon;
        if s.check_suppress > time || s.held.is_some() {
            return;
        }
        if let Some((entity, fraction, _)) = Self::find_trace(physics, scene, eye, forward) {
            let pickable = takes(physics, scene, entity);
            if fraction * TRACE_LENGTH * 4. <= TRACE_LENGTH && pickable {
                s.change_state = ElementChange::None;
                s.change_state = ElementChange::Open;
                s.element_debounce = time.min(s.element_debounce);
                return;
            }
        }
        if s.element_debounce < time && s.change_state == ElementChange::None {
            s.change_state = ElementChange::Closed;
            s.element_debounce = time + 0.5;
        }
    }
    /// FindObjectInCone: the nearest dynamic body or holdable NPC within 251 units whose
    /// center is inside the 0.97 cone and visible.
    fn find_in_cone(physics: &Physics, scene: &Scene, eye: Vec3, forward: Vec3) -> Option<usize> {
        let mut nearest = TRACE_LENGTH + 1.;
        let mut best = None;
        let bodies = physics
            .dynamic
            .keys()
            .copied()
            .chain(physics.waiting())
            .filter(|&id| can_pickup(physics, id))
            .filter_map(|id| center(physics, id).map(|c| (id, c)));
        let others = npc::cone_candidates(scene).chain(balls::cone_candidates(scene));
        for (id, c) in bodies.chain(others) {
            let los = c - eye;
            let distance = los.length();
            if distance >= nearest || los.normalize_or_zero().dot(forward) <= CONE {
                continue;
            }
            let way = los / distance.max(1e-6);
            let hit = physics.pick_ray(eye, way, distance + 1.);
            let hit = balls::before(scene, (eye, way), (distance + 1., 0.), hit);
            if hit.is_some_and(|hit| hit.entity == id) {
                nearest = distance;
                best = Some(id);
            }
        }
        best
    }
    /// SecondaryAttack: drop on the press while holding; otherwise FindObject (attach
    /// within 250 units, pull farther objects, deny sound for unpickable ones).
    #[allow(clippy::too_many_arguments)]
    fn cannon_secondary(
        &mut self,
        weapons: &BTreeMap<String, Weapon>,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        eye: Vec3,
        forward: Vec3,
        pressed: bool,
    ) {
        let time = scene.time;
        let weapon = weapons["weapon_physcannon"].clone();
        if self.physcannon.next_secondary > time {
            return;
        }
        if self.physcannon.held.is_some() && pressed {
            self.physcannon.next_primary = time + 0.5;
            self.physcannon.next_secondary = time + 0.5;
            self.detach(physics, scene, &weapon, world, true, false);
            self.cannon_send(world, &weapon, "ACT_VM_PRIMARYATTACK", time);
            return;
        }
        if self.physcannon.held.is_some() {
            return;
        }
        // Every pickup attempt ends in DoEffect(EFFECT_HOLDING), found or not.
        self.physcannon.holding_effect = true;
        let pickable = |id: &usize| takes(physics, scene, *id);
        // FindObject takes the root of what it hits (GetRootMoveParent): a gate's parts are brushes
        // that hang on it.
        let trace = Self::find_trace(physics, scene, eye, forward)
            .map(|(id, fraction, at)| (scene.root_of(id), fraction, at));
        let (mut entity, mut attach, mut pull) = (None, false, false);
        if let Some((id, fraction, _)) =
            trace.filter(|(id, _, _)| *id != usize::MAX && pickable(id))
        {
            entity = Some(id);
            attach = fraction <= 0.25;
            pull = !attach;
        }
        if !attach && !pull {
            if let Some(id) = Self::find_in_cone(physics, scene, eye, forward) {
                entity = Some(id);
                // Within TraceLength x 4 of the eye (always true inside the cone search).
                attach = true;
            }
        }
        let Some(id) = entity else {
            // CanPickupObject fails for no entity too (NULL): OBJECT_NOT_FOUND with the
            // deny sound once per press wherever the player aims.
            if !self.physcannon.deny_played {
                self.physcannon.deny_played = true;
                play_sound(scene, &weapon, "special3", world, "");
            }
            self.physcannon.next_secondary = time + 0.1;
            self.close_elements(scene, &weapon, world, time);
            return;
        };
        if attach {
            self.attach(physics, scene, &weapon, world, id, forward);
            play_sound(scene, &weapon, "special1", world, "");
            self.cannon_send(world, &weapon, "ACT_VM_PRIMARYATTACK", time);
            self.physcannon.next_secondary = time + 0.5;
            self.physcannon.attack2_debounce = true;
        } else {
            // Pull: ApplyForceCenter(pullDir x 4000, scaled by (mass + 0.5) / 50 under
            // 50 kg), an impulse in kg in/s.
            if let Some(ball) = balls::listed(scene, id) {
                let speed = npc::pull_speed(eye - ball.position, crate::projectiles::balls::MASS);
                let order = crate::combine_balls::Order::Push(speed);
                scene.combine_balls.orders.push((id, order));
            } else if let Some(npc) = npc::listed(scene, id) {
                let toward = eye - scene.states[id].origin;
                let speed = npc::pull_speed(toward, npc.mass);
                scene.npc_physgun.push((id, NpcPhysgun::Push(speed)));
            } else {
                if let (Some(c), Some(mass)) = (center(physics, id), body_mass(physics, id)) {
                    let pull = npc::pull_speed(eye - c, mass) * mass;
                    // The force does nothing to what only a pickup sets moving.
                    let body = physics.dynamic.get(&id).copied();
                    if let Some(body) = body.and_then(|body| physics.bodies.get_mut(body)) {
                        let j = pull * SCALE;
                        body.apply_impulse(Vec3::new(j.x, j.y, j.z), true);
                    }
                }
            }
            self.physcannon.next_secondary = time + 0.1;
            self.close_elements(scene, &weapon, world, time);
        }
    }
    /// AttachObject + CGrabController::AttachEntity: mass 1 while held (saved), no
    /// gravity (shadow control), the eye-space rotation kept.
    #[allow(clippy::too_many_arguments)]
    fn attach(
        &mut self,
        physics: &mut Physics,
        scene: &mut Scene,
        weapon: &Weapon,
        world: &World,
        id: usize,
        forward: Vec3,
    ) {
        let time = scene.time;
        if balls::listed(scene, id).is_some() {
            self.attach_ball(scene, id, forward);
        } else if npc::holdable(scene, id) {
            self.attach_npc(scene, id, forward);
        } else {
            let Some(mut grab) = GrabController::attach(physics, id, forward, false, None) else {
                return;
            };
            grab.carry_angles = crate::grab::CarryAngles::for_entity(world, id);
            self.physcannon.held = Some(id);
            self.physcannon.grab = Some(grab);
            scene.prop_physgun_pickup(world, id, crate::entities::PhysGunPickup::Cannon);
        }
        // AttachObject: Play(motor, 0, 50), pitch to 100 and volume to 0.8 over 0.5 s.
        {
            use crate::sounds::PatchOp;
            scene.sounds.push(motor(PatchOp::Play {
                volume: 0.,
                pitch: 50.,
            }));
            scene.sounds.push(motor(PatchOp::Pitch {
                pitch: 100.,
                seconds: 0.5,
            }));
            scene.sounds.push(motor(PatchOp::Volume {
                volume: 0.8,
                seconds: 0.5,
            }));
        }
        self.physcannon.next_secondary = time + 0.4;
        self.open_elements(scene, weapon, world, time);
    }
    /// DetachObject + DetachEntity: restore gravity, clear (launch) or clamp (drop) the
    /// velocity; MELEE_MISS on a plain drop.
    pub(crate) fn physcannon_release(
        &mut self,
        physics: &mut Physics,
        scene: &mut Scene,
        world: &World,
        launched: bool,
    ) -> bool {
        let Some(id) = self.physcannon.held.take() else {
            return false;
        };
        let grab = self.physcannon.grab.take();
        if self.physcannon.holds_ball {
            self.physcannon.holds_ball = false;
            if !launched {
                self.drop_ball(Some(&mut *scene), id);
            }
        } else if self.physcannon.holds_npc {
            // A launch tells the NPC its speed itself.
            if !launched {
                self.release_npc(Some(&mut *scene), id, None);
            }
        } else {
            if let Some(grab) = grab {
                grab.detach(physics, launched);
            }
            scene.prop_physgun_drop(world, id);
        }
        motor_wind_down(scene);
        true
    }
    fn detach(
        &mut self,
        physics: &mut Physics,
        scene: &mut Scene,
        weapon: &Weapon,
        world: &World,
        sound: bool,
        launched: bool,
    ) {
        if !self.physcannon_release(physics, scene, world, launched) {
            return;
        }
        if sound {
            play_sound(scene, weapon, "melee_miss", world, "");
        }
    }
    /// CGrabController::UpdateObject + Simulate: the target in front of the eye (pitch
    /// clamped to +/-75, radius from the player and object extents, pulled in by a
    /// brush trace, pushed off the player's axis), velocity toward it (max 1000 u/s,
    /// 3600 deg/s), and the error accumulator that drops it past 12 units.
    fn update_held(
        &mut self,
        physics: &mut Physics,
        scene: &mut Scene,
        view: crate::grab::HoldView,
    ) -> bool {
        if self.physcannon.holds_ball {
            let grab = self.physcannon.grab.as_mut();
            return grab.is_some_and(|grab| balls::hold(grab, physics, scene, view));
        }
        if self.physcannon.holds_npc {
            return self.hold_npc(physics, scene, view);
        }
        let Some(grab) = self.physcannon.grab.as_mut() else {
            return false;
        };
        if scene
            .states
            .get(grab.entity)
            .is_some_and(|state| state.killed)
        {
            return false;
        }
        let crate::grab::HoldView {
            eye,
            forward,
            feet,
            crouched,
        } = view;
        grab.update(physics, eye, forward, feet, crouched, HOLD_MAX_ERROR)
    }
    /// PrimaryAttack: launch a held object (within 250 units of the player center) at
    /// Pickup_DefaultPhysGunLaunchVelocity, or punt what the 8-unit hull/line trace hits.
    #[allow(clippy::too_many_arguments)]
    fn cannon_primary(
        &mut self,
        weapon: &Weapon,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        eye: Vec3,
        forward: Vec3,
        feet: Vec3,
    ) {
        let time = scene.time;
        if self.physcannon.next_primary > time {
            return;
        }
        if let Some(id) = self.physcannon.held {
            self.launch_held(id, weapon, world, scene, physics, (eye, forward, feet));
            return;
        }
        self.physcannon.next_primary = time + 0.5;
        let hit = physics
            .pick_hull(eye, forward, TRACE_LENGTH, Vec3::splat(8.))
            .filter(|h| h.entity != usize::MAX && physics.object_body(h.entity).is_some())
            .or_else(|| physics.pick_ray(eye, forward, TRACE_LENGTH));
        let hit = balls::before(scene, (eye, forward), (TRACE_LENGTH, 8.), hit)
            .filter(|h| h.entity != usize::MAX);
        let Some(hit) = hit else {
            self.dry_fire(scene, weapon, world, time);
            return;
        };
        let id = hit.entity;
        let ball = balls::listed(scene, id).is_some();
        // The punt is a blow of no damage, then Physgun_OnPhysGunPickup(PUNTED_BY_CANNON).
        if !ball {
            crate::gameplay::hits::wake_on_damage(world, scene, physics, id);
            physics.physgun_pickup(id);
        }
        if ball {
            balls::punt(scene, id, forward);
            self.punt_recoil();
        } else if let Some(handle) = physics.dynamic.get(&id).copied() {
            // PuntVPhysics (single-object props: ratio 1).
            let mass = body_mass(physics, id).unwrap_or(1.);
            let (dv, offset) = punt_impulse(forward, mass);
            scene.prop_physgun_pickup(world, id, crate::entities::PhysGunPickup::Punt);
            if let Some(body) = physics.bodies.get_mut(handle) {
                let j = dv * mass * SCALE;
                body.apply_impulse(Vec3::new(j.x, j.y, j.z), true);
                let k = offset * SCALE;
                let p = hit.position * SCALE;
                body.apply_impulse_at_point(
                    Vec3::new(k.x, k.y, k.z),
                    Vec3::new(p.x, p.y, p.z),
                    true,
                );
            }
            self.punt_recoil();
        } else if let Some(npc) = npc::listed(scene, id) {
            self.punt_npc(scene, npc, forward, hit.position);
        } else {
            let entity = world.entities.get(id);
            let class = entity.map_or("", |e| e.class());
            if !entity.is_some_and(crate::brush_solidity::takes_damage)
                && !class.starts_with("prop_")
                && class != "item_item_crate"
            {
                // Non-VPhysics without damage, or NPCs (headcrab/antlion ragdoll punts
                // are out of scope): dry fire.
                self.dry_fire(scene, weapon, world, time);
                return;
            }
            // PuntNonVPhysics: 1 damage (glass 15 is not distinguished), DMG_CRUSH.
            scene.entity_damage.push(crate::projectiles::Damage {
                target: crate::projectiles::DamageTarget::Entity(id),
                amount: 1.,
                kind: crate::player_damage::DMG_CRUSH,
                dissolve: false,
                direction: forward,
                origin: hit.position,
                attacker: crate::projectiles::Attacker::Player,
            });
        }
        self.physcannon.launches.push(hit.position);
        self.physcannon.last_launch = Some((time, hit.position));
        self.primary_fire_effect(scene, weapon, world);
        self.cannon_send(world, weapon, "ACT_VM_SECONDARYATTACK", time);
        self.physcannon.change_state = ElementChange::Closed;
        self.physcannon.element_debounce = time + 0.5;
        self.physcannon.check_suppress = time + 0.25;
        self.physcannon.next_secondary = time + 0.5;
    }
    /// PuntVPhysics' recoil: ViewPunch(RandomFloat(1, 2), RandomFloat(-1, 1), 0).
    fn punt_recoil(&mut self) {
        let recoil = Vec3::new(1.5 + 0.5 * self.random(), self.random(), 0.);
        self.punch.punch(recoil);
    }
    /// PuntVPhysics on an NPC its AI flies, whose VPhysics body is its .phy's first solid:
    /// DMG_PHYSGUN, which a manhack turns into 1 damage and a scanner into none, then
    /// OnPhysGunPickup(PUNTED_BY_CANNON) and the push, which the AI applies.
    fn punt_npc(&mut self, scene: &mut Scene, npc: PhysgunNpc, forward: Vec3, at: Vec3) {
        let (dv, offset) = punt_impulse(forward, npc.mass);
        if npc.punt_damage > 0. {
            scene.entity_damage.push(crate::projectiles::Damage {
                target: crate::projectiles::DamageTarget::Entity(npc.id),
                amount: npc.punt_damage,
                kind: crate::player_damage::DMG_PHYSGUN,
                dissolve: false,
                direction: forward,
                origin: at,
                attacker: crate::projectiles::Attacker::Player,
            });
        }
        let push = NpcPhysgun::Punt(dv + offset / npc.mass);
        scene.npc_physgun.push((npc.id, push));
        self.punt_recoil();
    }
    /// Primary fire with an object held: it leaves at the launch speed, spinning.
    fn launch_held(
        &mut self,
        id: usize,
        weapon: &Weapon,
        world: &World,
        scene: &mut Scene,
        physics: &mut Physics,
        (eye, forward, feet): (Vec3, Vec3, Vec3),
    ) {
        let time = scene.time;
        let held_center = if self.physcannon.holds_ball {
            balls::listed(scene, id).map_or(eye, |ball| ball.position)
        } else if self.physcannon.holds_npc {
            scene.states.get(id).map_or(eye, |s| s.origin)
        } else {
            center(physics, id).unwrap_or(eye)
        };
        if held_center.distance(feet + Vec3::Z * 36.) > TRACE_LENGTH {
            self.dry_fire(scene, weapon, world, time);
            return;
        }
        let mass = self.physcannon.grab.as_ref().map_or(1., |g| g.saved_mass);
        if self.physcannon.holds_ball {
            self.detach(physics, scene, weapon, world, false, true);
            balls::launch(scene, id, forward);
        } else if self.physcannon.holds_npc {
            self.detach(physics, scene, weapon, world, false, true);
            let launch = npc::launch_velocity(forward, mass);
            self.release_npc(Some(&mut *scene), id, Some(launch));
        } else {
            self.launch_body(id, (weapon, world), scene, physics, (forward, mass));
        }
        self.physcannon.next_primary = time + 0.5;
        self.physcannon.next_secondary = time + 0.5;
        self.physcannon.launches.push(held_center);
        self.physcannon.last_launch = Some((time, held_center));
        self.physcannon.change_state = ElementChange::Closed;
        self.physcannon.element_debounce = time + 0.1;
        self.physcannon.check_suppress = time + 0.25;
        self.primary_fire_effect(scene, weapon, world);
        self.cannon_send(world, weapon, "ACT_VM_SECONDARYATTACK", time);
    }
    /// A held body's launch: let go, then its speed along the aim and its spin.
    fn launch_body(
        &mut self,
        id: usize,
        (weapon, world): (&Weapon, &World),
        scene: &mut Scene,
        physics: &mut Physics,
        (forward, mass): (Vec3, f32),
    ) {
        // PhysGunLaunchAngularImpulse: none for spin_zaxis props, whose
        // OnPhysGunDrop(LAUNCHED_BY_CANNON) adds a 5000 deg/s spin about their
        // local z and zeroes their angular drag.
        let spin_z = world
            .model_instances
            .iter()
            .find(|i| i.entity == Some(id))
            .and_then(|i| world.model_prop_data.get(&i.asset_key()))
            .is_some_and(|d| d.spin_z)
            && (world.entities[id].class().starts_with("prop_physics")
                || world.entities[id].class() == "item_item_crate");
        let spin = if spin_z {
            Vec3::new(0., 0., 5000.)
        } else {
            Vec3::new(self.random(), self.random(), self.random()) * 600.
        };
        self.detach(physics, scene, weapon, world, false, true);
        if let Some(body) = physics
            .dynamic
            .get(&id)
            .and_then(|h| physics.bodies.get_mut(*h))
        {
            // OnPhysGunDrop(LAUNCHED_BY_CANNON): m_bFirstCollisionAfterLaunch.
            // ApplyVelocityBasedForce(LAUNCHED): AddVelocity(forward x force,
            // Pickup_PhysGunLaunchAngularImpulse = RandomAngularImpulse(-600, 600)
            // in the object's local axes, deg/s).
            let v = forward * launch_speed(mass) * SCALE;
            body.set_linvel(body.linvel() + Vec3::new(v.x, v.y, v.z), true);
            let q = body.rotation();
            let rotation = glam::Quat::from_xyzw(q.x, q.y, q.z, q.w);
            let w = rotation * (spin * (std::f32::consts::PI / 180.));
            body.set_angvel(body.angvel() + Vec3::new(w.x, w.y, w.z), true);
        }
        physics.launched.insert(id);
        if spin_z {
            if let Some(&handle) = physics.dynamic.get(&id) {
                physics.angular_drag_disabled.insert(handle);
            }
        }
    }
    fn dry_fire(&mut self, scene: &mut Scene, weapon: &Weapon, world: &World, time: f64) {
        self.cannon_send(world, weapon, "ACT_VM_PRIMARYATTACK", time);
        play_sound(scene, weapon, "empty", world, "");
    }
    /// PrimaryFireEffect: WeaponSound(SINGLE) and the white 32-alpha 0.1 s FFADE_IN
    /// (the view punch is not modeled).
    fn primary_fire_effect(&mut self, scene: &mut Scene, weapon: &Weapon, world: &World) {
        // ViewPunch(-6, RandomInt(-2, 2), 0).
        let yaw = ((self.random() + 1.) * 2.5).floor().min(4.) - 2.;
        self.punch.punch(Vec3::new(-6., yaw, 0.));
        scene
            .screen_fades
            .push(crate::player_damage::ScreenFade::new(
                [245, 245, 255, 32],
                0.1,
                0.,
                0x0001,
            ));
        play_sound(scene, weapon, "single_shot", world, "");
    }
    /// Holster -> ForceDrop -> StopEffects: the motor fades out over 0.1 s.
    pub(crate) fn physcannon_holster(&mut self) {
        let held = self.physcannon.held.take();
        if let Some(id) = held.filter(|_| self.physcannon.holds_npc) {
            self.release_npc(None, id, None);
        }
        if let Some(id) = held.filter(|_| self.physcannon.holds_ball) {
            self.drop_ball(None, id);
        }
        self.physcannon.grab = None;
        self.deferred_sounds
            .push(motor(crate::sounds::PatchOp::FadeOut { seconds: 0.1 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::object_orders::Order;
    use crate::physics::motion::Hold;
    use rapier3d::prelude::{ColliderBuilder, RigidBodyBuilder};

    use crate::sounds::PatchOp;
    fn cannon() -> BTreeMap<String, Weapon> {
        // Synthetic definition (not the installed script).
        let sounds = [
            ("single_shot", "Weapon_PhysCannon.Launch"),
            ("special1", "Weapon_PhysCannon.Pickup"),
            ("special2", "Weapon_PhysCannon.OpenClaws"),
            ("special3", "Weapon_PhysCannon.TooHeavy"),
            ("melee_hit", "Weapon_PhysCannon.CloseClaws"),
            ("melee_miss", "Weapon_PhysCannon.Drop"),
            ("empty", "Weapon_PhysCannon.DryFire"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        BTreeMap::from([(
            "weapon_physcannon".to_owned(),
            Weapon {
                class: "weapon_physcannon".into(),
                viewmodel: "models/weapons/v_physcannon.mdl".into(),
                magazine: -1,
                default_clip: -1,
                ammo_type: "None".into(),
                sounds,
                ..Default::default()
            },
        )])
    }
    /// A 10 kg cube prop (entity 0) at `at` and a floor far below.
    fn prop(at: Vec3, mass: f32) -> Physics {
        let mut physics = Physics::default();
        let body = physics.bodies.insert(
            RigidBodyBuilder::dynamic()
                .gravity_scale(0.)
                .translation(Vec3::new(at.x * SCALE, at.y * SCALE, at.z * SCALE)),
        );
        let (bodies, colliders) = (&mut physics.bodies, &mut physics.colliders);
        colliders.insert_with_parent(
            ColliderBuilder::cuboid(8. * SCALE, 8. * SCALE, 8. * SCALE)
                .mass(mass)
                .user_data(1),
            body,
            bodies,
        );
        physics.dynamic.insert(0, body);
        physics.tick(0.015);
        physics
    }
    fn frame(
        inv: &mut Inventory,
        scene: &mut Scene,
        physics: &mut Physics,
        primary: bool,
        secondary: bool,
    ) {
        let world = World::default();
        let weapons = cannon();
        inv.set_attack_input(primary, secondary);
        inv.tick(
            &world,
            scene,
            &weapons,
            Vec3::ZERO,
            primary || secondary,
            0.015,
        );
        inv.physcannon_frame(
            &weapons,
            &world,
            scene,
            physics,
            Vec3::Z * 64.,
            Vec3::X,
            Vec3::ZERO,
            false,
        );
    }

    #[test]
    fn launch_speed_follows_the_physgun_spline() {
        assert_eq!(launch_speed(10.), 1500.);
        assert_eq!(launch_speed(100.), 1500.);
        assert!((launch_speed(350.) - 1100.).abs() < 1e-3);
        assert_eq!(launch_speed(600.), 700.);
        assert_eq!(launch_speed(5000.), 700.);
        let (dv, offset) = punt_impulse(Vec3::new(0.6, 0., -0.8), 10.);
        assert!((dv - Vec3::new(900., 0., 780.)).length() < 1e-2);
        assert!((offset - Vec3::new(3600., 0., 3120.)).length() < 1e-1);
    }

    #[test]
    fn punt_pushes_a_prop_forward_with_the_sdk_impulse() {
        let world = World::default();
        let mut scene = Scene::new(&world);
        scene.screen_fades.clear(); // the map's spawn hold (startup.rs)
        let mut physics = prop(Vec3::new(100., 0., 64.), 10.);
        let mut inv = Inventory::default();
        inv.give("weapon_physcannon", &cannon(), 0.);
        for t in 0..40 {
            scene.time = f64::from(t) * 0.015;
            frame(&mut inv, &mut scene, &mut physics, false, false);
        }
        scene.time += 0.015;
        frame(&mut inv, &mut scene, &mut physics, true, false);
        let body = &physics.bodies[physics.dynamic[&0]];
        // 15000/10 + 600 = 2100 in/s along X (the offset impulse at the face adds spin).
        let v = body.linvel().x / SCALE;
        assert!((v - 2100.).abs() < 5., "{v}");
        assert!(scene
            .sounds
            .iter()
            .any(|s| s.name == "Weapon_PhysCannon.Launch"));
        assert_eq!(scene.screen_fades.len(), 1);
    }

    #[test]
    fn pickup_holds_in_front_then_launches_at_1500_and_heavy_props_are_denied() {
        let world = World::default();
        let mut scene = Scene::new(&world);
        let mut physics = prop(Vec3::new(150., 0., 64.), 10.);
        // The carry speed rules apply with the HEV suit (without it the player always walks).
        let mut inv = Inventory::default();
        inv.suit = true;
        inv.give("weapon_physcannon", &cannon(), 0.);
        let mut t = 0;
        let mut run = |inv: &mut Inventory,
                       scene: &mut Scene,
                       physics: &mut Physics,
                       n,
                       primary,
                       secondary| {
            for _ in 0..n {
                t += 1;
                scene.time = f64::from(t) * 0.015;
                frame(inv, scene, physics, primary, secondary);
                physics.tick(0.015);
            }
        };
        run(&mut inv, &mut scene, &mut physics, 40, false, false);
        run(&mut inv, &mut scene, &mut physics, 2, false, true);
        assert_eq!(inv.physcannon.held, Some(0));
        assert!(scene
            .sounds
            .iter()
            .any(|s| s.name == "Weapon_PhysCannon.Pickup"));
        assert!(!inv.physcannon_can_holster());
        // SetMaxSpeed: 150 + 40 x (1 - 10 / 250) while holding the 10 kg prop.
        assert!((inv.player_max_speed().unwrap() - 188.4).abs() < 1e-3);
        // The motor patch starts silent at pitch 50 and ramps to 0.8 / 100 over 0.5 s.
        let patches: Vec<_> = scene
            .sounds
            .iter()
            .filter(|s| s.name == MOTOR_SOUND)
            .filter_map(|s| s.patch)
            .collect();
        assert_eq!(
            patches,
            vec![
                PatchOp::Play {
                    volume: 0.,
                    pitch: 50.
                },
                PatchOp::Pitch {
                    pitch: 100.,
                    seconds: 0.5
                },
                PatchOp::Volume {
                    volume: 0.8,
                    seconds: 0.5
                },
            ]
        );
        scene.sounds.clear();
        run(&mut inv, &mut scene, &mut physics, 60, false, false);
        let c = center(&physics, 0).unwrap();
        // Held at 24 + 2r - r from the eye, r = player radius + 8 (cube half extent).
        let expected = 24. + crate::grab::PLAYER_RADIUS + 8.;
        assert!((c - Vec3::new(expected, 0., 64.)).length() < 2., "{c}");
        run(&mut inv, &mut scene, &mut physics, 1, true, false);
        assert_eq!(inv.physcannon.held, None);
        assert_eq!(inv.player_max_speed(), None);
        let body = &physics.bodies[physics.dynamic[&0]];
        let v = body.linvel().x / SCALE;
        assert!((v - 1500.).abs() < 20., "{v}");
        // The random launch spin: up to 600 deg/s per local axis.
        let w = body.angvel().length().to_degrees();
        assert!(w > 1. && w <= 600. * 3f32.sqrt() + 1., "{w}");
        // The launch winds the motor down (volume 0, pitch 50 over 1 s).
        assert!(scene.sounds.iter().any(|s| s.name == MOTOR_SOUND
            && s.patch
                == Some(PatchOp::Volume {
                    volume: 0.,
                    seconds: 1.
                })));
        // A 300 kg prop: deny sound, no pickup.
        let mut heavy = prop(Vec3::new(150., 0., 64.), 300.);
        let mut inv = Inventory::default();
        let mut scene = Scene::new(&world);
        inv.give("weapon_physcannon", &cannon(), 0.);
        for i in 0..44 {
            scene.time = f64::from(i) * 0.015;
            frame(&mut inv, &mut scene, &mut heavy, false, i >= 40);
        }
        assert_eq!(inv.physcannon.held, None);
        assert_eq!(
            scene
                .sounds
                .iter()
                .filter(|s| s.name == "Weapon_PhysCannon.TooHeavy")
                .count(),
            1
        );
    }

    #[test]
    fn far_objects_are_pulled_toward_the_eye() {
        let world = World::default();
        let mut scene = Scene::new(&world);
        let mut physics = prop(Vec3::new(600., 0., 64.), 10.);
        let mut inv = Inventory::default();
        inv.give("weapon_physcannon", &cannon(), 0.);
        for t in 0..40 {
            scene.time = f64::from(t) * 0.015;
            frame(&mut inv, &mut scene, &mut physics, false, t == 39);
        }
        // 4000 x (10.5 / 50) kg in/s on 10 kg = 84 in/s toward the player.
        let v = physics.bodies[physics.dynamic[&0]].linvel().x / SCALE;
        assert!((v + 84.).abs() < 1., "{v}");
        assert_eq!(inv.physcannon.held, None);
    }

    #[test]
    fn enable_and_disable_motion_inputs_queue_and_toggle_bodies() {
        let entity = |pairs: &[(&str, &str)]| modkit_core::Entity {
            properties: pairs
                .iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        };
        let world = World {
            entities: vec![
                entity(&[("classname", "prop_physics"), ("targetname", "box")]),
                entity(&[("classname", "func_physbox"), ("targetname", "phys")]),
            ],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        scene.send_named("box", "EnableMotion", "", 0.);
        scene.send_named("phys", "DisableMotion", "", 0.);
        scene.tick(&world, Vec3::ZERO, 0.015);
        let hold = Hold::after_stop(&world.entities[1]);
        let orders = vec![(0, Order::Start), (1, Order::Stop(hold))];
        assert_eq!(scene.trains.object_orders, orders);
    }

    #[test]
    fn motion_disabled_enable_on_physcannon_allows_pickup_and_damage_held_allows_punt() {
        let mut world = World::default();
        world.entities.push(modkit_core::Entity {
            properties: vec![
                ("classname".into(), "prop_physics".into()),
                ("OnMotionEnabled".into(), "self,FireUser1,,0,-1".into()),
            ],
        });
        let mut scene = Scene::new(&world);
        let mut physics = prop(Vec3::new(150., 0., 64.), 10.);
        let held = |pairs: &[(&str, &str)]| {
            let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
            Hold::of(&modkit_core::Entity {
                properties: pairs.iter().map(own).collect(),
            })
            .unwrap()
        };
        // SF_PHYSPROP_MOTIONDISABLED | SF_PHYSPROP_ENABLE_ON_PHYSCANNON.
        physics.disable_motion(0, held(&[("spawnflags", "72")]));
        // CBasePlayer::CanPickupObject accepts it from the hands too.
        assert_eq!(crate::grab::body_mass(&physics, 0), Some(10.));
        assert!(can_pickup(&physics, 0));

        let mut inv = Inventory::default();
        inv.suit = true;
        inv.give("weapon_physcannon", &cannon(), 0.);
        for t in 0..42 {
            scene.time = f64::from(t) * 0.015;
            frame(&mut inv, &mut scene, &mut physics, false, t >= 40);
            physics.tick(0.015);
        }
        assert_eq!(inv.physcannon.held, Some(0));
        assert!(!physics.is_motion_disabled(0));
        assert_eq!(physics.take_started(), [0]);

        // Drop, lock with damagetoenablemotion = 1, and verify punt wakes and launches it.
        inv.detach(
            &mut physics,
            &mut scene,
            &cannon()["weapon_physcannon"],
            &world,
            true,
            false,
        );
        physics.disable_motion(0, held(&[("damagetoenablemotion", "1")]));
        assert!(!can_pickup(&physics, 0));
        for _ in 0..35 {
            scene.time += 0.015;
            frame(&mut inv, &mut scene, &mut physics, false, false);
            physics.tick(0.015);
        }
        scene.time += 0.015;
        frame(&mut inv, &mut scene, &mut physics, true, false);
        assert!(!physics.is_motion_disabled(0));
        let v = physics.bodies[physics.dynamic[&0]].linvel().x / SCALE;
        assert!((v - 2100.).abs() < 10., "{v}");
    }

    #[test]
    fn secondary_attack_falls_through_unpickable_trace_hit_to_cone_prop() {
        let world = World::default();
        let mut scene = Scene::new(&world);
        // Pickable prop 0 offset inside the 0.97 cone at (160, 10, 64);
        // unpickable fixed entity 1 directly along center ray at (120, -2, 64).
        let mut physics = prop(Vec3::new(160., 10., 64.), 10.);
        let blocker = physics
            .bodies
            .insert(RigidBodyBuilder::fixed().translation(Vec3::new(
                120. * SCALE,
                -2. * SCALE,
                64. * SCALE,
            )));
        physics.colliders.insert_with_parent(
            ColliderBuilder::cuboid(2. * SCALE, 4. * SCALE, 8. * SCALE).user_data(2),
            blocker,
            &mut physics.bodies,
        );
        physics.dynamic.insert(1, blocker);
        physics.disable_motion(1, Hold::default());
        physics.refresh_entity_queries();

        let mut inv = Inventory::default();
        inv.suit = true;
        inv.give("weapon_physcannon", &cannon(), 0.);
        for t in 0..42 {
            scene.time = f64::from(t) * 0.015;
            frame(&mut inv, &mut scene, &mut physics, false, t >= 40);
            physics.tick(0.015);
        }
        assert_eq!(inv.physcannon.held, Some(0));
    }

    #[test]
    fn a_heavy_gate_that_can_always_be_taken_is_taken_by_its_parts() {
        // ep1_citadel_00's gate over the pit: a func_physbox behind the func_brush parts on it.
        let entity = |keys: &[(&str, &str)]| {
            let own = |(k, v): &(&str, &str)| ((*k).to_owned(), (*v).to_owned());
            modkit_core::Entity {
                properties: keys.iter().map(own).collect(),
            }
        };
        let gate = entity(&[("classname", "func_physbox"), ("targetname", "gate")]);
        let part = entity(&[("classname", "func_brush"), ("parentname", "gate")]);
        let world = World {
            entities: vec![gate, part],
            ..Default::default()
        };
        let mut scene = Scene::new(&world);
        assert_eq!(scene.root_of(1), 0);
        let mut physics = prop(Vec3::new(100., 0., 64.), 1000.);
        let part = RigidBodyBuilder::fixed().translation(Vec3::new(80., 0., 64.) * SCALE);
        let part = physics.bodies.insert(part);
        let shape = ColliderBuilder::cuboid(2. * SCALE, 20. * SCALE, 20. * SCALE).user_data(2);
        let bodies = &mut physics.bodies;
        physics.colliders.insert_with_parent(shape, part, bodies);
        physics.refresh_entity_queries();
        assert!(!can_pickup(&physics, 0));
        physics.always_pickup.insert(0);

        let mut inv = Inventory::default();
        inv.suit = true;
        inv.give("weapon_physcannon", &cannon(), 0.);
        for t in 0..42 {
            scene.time = f64::from(t) * 0.015;
            frame(&mut inv, &mut scene, &mut physics, false, t >= 40);
            physics.tick(0.015);
        }
        assert_eq!(inv.physcannon.held, Some(0));
    }

    #[test]
    #[ignore = "requires an owned HL2 installation in HL2_ROOT"]
    fn owned_physcannon_script_and_viewmodel_match_the_sdk_expectations() {
        let vfs =
            source_assets::vpk::Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        let weapons = crate::gameplay::definitions(&vfs).unwrap();
        let w = &weapons["weapon_physcannon"];
        println!(
            "physcannon: slot {} pos {} sounds {:?}",
            w.slot, w.slot_position, w.sounds
        );
        for key in [
            "single_shot",
            "special1",
            "special2",
            "special3",
            "melee_hit",
            "melee_miss",
            "empty",
        ] {
            assert!(w.sounds.contains_key(key), "{key}");
        }
        let mut world = World::default();
        crate::actors::prepare_weapons(&mut world, &vfs, &weapons).unwrap();
        let rig = &world.rigs[&format!("{}#0", w.viewmodel.to_lowercase())];
        for activity in [
            "ACT_VM_DRAW",
            "ACT_VM_IDLE",
            "ACT_VM_PRIMARYATTACK",
            "ACT_VM_SECONDARYATTACK",
            "ACT_VM_RELOAD",
        ] {
            let sequence = rig
                .lookup_sequence(activity, None, |_| 0)
                .unwrap_or_else(|| panic!("{activity} missing; {:?}", rig.sequences));
            println!(
                "{activity}: {sequence} {:.3} s",
                rig.clips[sequence].duration()
            );
        }
        println!(
            "pose parameters {:?}",
            rig.pose_parameters
                .iter()
                .map(|p| &p.name)
                .collect::<Vec<_>>()
        );
        assert!(rig
            .pose_parameters
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case("active")));
    }
}
