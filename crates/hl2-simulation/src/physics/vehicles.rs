//! Vehicles among the bodies: the mass their script gives them, what their pontoons feel, the
//! pushes that move them, and the brushes only they run into.

use glam::{Quat, Vec3};
use modkit_core::World;
use rapier3d::prelude::{
    ActiveHooks, Collider, ColliderBuilder, ColliderHandle, Group, InteractionGroups,
    MassProperties, PairFilterContext, QueryFilter, Ray, RigidBody,
};

use super::{
    and_groups, angles, brush_shape, pose, vector, Physics, MASK_SOLID, QUERY_GROUPS, SCALE,
    WEAPON_GROUP,
};
use crate::vehicles::airboat::{Contact, Motion, Push, Surface, Surroundings};
use source_assets::vehicle_script::VehicleBody;

mod wheel_casts;
pub use wheel_casts::WheelHit;

/// COLLISION_GROUP_VEHICLE: everything but a dropped weapon is in its way.
const VEHICLE_GROUP: Group = Group::GROUP_10;
const VEHICLE_GROUPS: InteractionGroups =
    and_groups(VEHICLE_GROUP, Group::ALL.difference(WEAPON_GROUP));
/// COLLISION_GROUP_VEHICLE_CLIP: only vehicles run into it (CGameRules::ShouldCollide).
const VEHICLE_CLIP_GROUP: Group = Group::GROUP_11;
const VEHICLE_CLIP_GROUPS: InteractionGroups = and_groups(VEHICLE_CLIP_GROUP, Group::ALL);

pub(super) fn is_vehicle(collider: &Collider) -> bool {
    collider.collision_groups().memberships == VEHICLE_GROUP
}

/// A vehicle meets a brush that only vehicles run into.
pub(super) fn meets_clip(context: &PairFilterContext) -> bool {
    let group = |c| (context.colliders.get(c)).map(|c: &Collider| c.collision_groups().memberships);
    let pair = (group(context.collider1), group(context.collider2));
    pair == (Some(VEHICLE_GROUP), Some(VEHICLE_CLIP_GROUP))
        || pair == (Some(VEHICLE_CLIP_GROUP), Some(VEHICLE_GROUP))
}

impl Physics {
    /// Adds the weight of a car's wheels where they hang: (place in the body's space, kg). A real
    /// wheel is a body of its own, and its weight low down keeps the car upright in a bend.
    pub fn add_wheels(&mut self, id: usize, wheels: impl Iterator<Item = (Vec3, f32)>) {
        let handle = self.dynamic.get(&id).copied();
        let Some(body) = handle.and_then(|handle| self.bodies.get_mut(handle)) else {
            return;
        };
        let own = body.mass_properties().local_mprops;
        let sum = wheels.fold(own, |sum, (at, mass)| {
            sum + MassProperties::new(vector(at), mass, Vec3::ZERO)
        });
        // They stay on the ground when the body rolls on its springs: no part of how it turns.
        let turning = own.principal_inertia() * (sum.mass() / own.mass());
        let frame = own.principal_inertia_local_frame;
        let loaded =
            MassProperties::with_principal_inertia_frame(sum.local_com, sum.mass(), turning, frame);
        body.set_additional_mass_properties(loaded, true);
        body.recompute_mass_properties_from_colliders(&self.colliders);
    }

    /// Gives a vehicle's body the script's mass and center of mass (`ParseVehicleScript`) and
    /// its controller's own gravity, m/s². False while the body does not exist.
    pub fn set_up_vehicle(&mut self, id: usize, script: &VehicleBody, gravity: f32) -> bool {
        let handle = self.dynamic.get(&id).copied();
        let Some((handle, body)) = handle.and_then(|h| Some((h, self.bodies.get_mut(h)?))) else {
            return false;
        };
        let props = body.mass_properties().local_mprops;
        let mass = match script.mass {
            mass if mass > 0. => mass,
            _ => props.mass(),
        };
        let center = match script.mass_center {
            Vec3::ZERO => props.local_com,
            center => vector(center),
        };
        let scale = mass / props.mass().max(f32::EPSILON);
        let props = MassProperties::with_principal_inertia_frame(
            center,
            mass,
            props.principal_inertia() * scale,
            props.principal_inertia_local_frame,
        );
        for collider in body.colliders() {
            if let Some(collider) = self.colliders.get_mut(*collider) {
                collider.set_collision_groups(VEHICLE_GROUPS);
                // All of its mass is the body's.
                collider.set_density(0.);
            }
        }
        body.set_additional_mass_properties(props, true);
        body.recompute_mass_properties_from_colliders(&self.colliders);
        body.set_gravity_scale(gravity / (600. * SCALE), true);
        // It moves far in a step: always continuous, never by its thinnest piece.
        self.ccd_gated.remove(&handle);
        // Its pontoons carry it (Source SDK `vehicle_airboat.cpp`, `SetBuoyancyRatio( 0 )`).
        self.fluids.uncarried.insert(handle);
        true
    }

    fn vehicle_body(&self, id: usize) -> Option<&RigidBody> {
        self.bodies.get(*self.dynamic.get(&id)?)
    }

    /// How a vehicle moves, and whether its body sleeps.
    pub fn vehicle_motion(&self, id: usize) -> Option<(Motion, bool)> {
        let body = self.vehicle_body(id)?;
        let (place, turned) = (body.position(), body.position().rotation);
        let motion = Motion {
            origin: place.translation / SCALE,
            rotation: Quat::from_xyzw(turned.x, turned.y, turned.z, turned.w),
            velocity: body.linvel() / SCALE,
            spin: body.angvel(),
            center: body.center_of_mass() / SCALE,
        };
        Some((motion, body.is_sleeping()))
    }

    /// Puts a vehicle somewhere with the motion it has there.
    pub fn place_vehicle(&mut self, id: usize, motion: &Motion) {
        let handle = self.dynamic.get(&id).copied();
        if let Some(body) = handle.and_then(|h| self.bodies.get_mut(h)) {
            body.set_position(pose(motion.origin, motion.rotation), true);
            body.set_linvel(vector(motion.velocity), true);
            body.set_angvel(motion.spin, true);
        }
    }

    pub fn push_vehicle(&mut self, id: usize, push: &Push, wake: bool) {
        let handle = self.dynamic.get(&id).copied();
        let Some(body) = handle.and_then(|h| self.bodies.get_mut(h)) else {
            return;
        };
        let mass = body.mass();
        for &(at, impulse) in &push.at {
            body.apply_impulse_at_point(impulse * mass, vector(at), wake);
        }
        body.apply_impulse(push.center * mass, wake);
        body.apply_torque_impulse(push.turn * mass, wake);
    }

    /// Part of a dead body's ragdoll.
    pub(crate) fn is_ragdoll(&self, collider: ColliderHandle) -> bool {
        let body = self.colliders.get(collider).and_then(Collider::parent);
        body.is_some_and(|body| self.world_sides.ragdoll_bodies.contains_key(&body))
    }

    /// Asks a question as if an entity were not there.
    pub(crate) fn without_entity<T>(&mut self, id: usize, ask: impl FnOnce(&Self) -> T) -> T {
        let own = self.entity_colliders.get(&id).cloned().unwrap_or_default();
        let solid = |physics: &Self, c: &ColliderHandle| {
            physics.colliders.get(*c).is_some_and(Collider::is_enabled)
        };
        let own: Vec<_> = own.into_iter().filter(|c| solid(self, c)).collect();
        let switch = |physics: &mut Self, on: bool| {
            for c in &own {
                if let Some(collider) = physics.colliders.get_mut(*c) {
                    collider.set_enabled(on);
                }
            }
        };
        switch(self, false);
        let answer = ask(self);
        switch(self, true);
        answer
    }

    pub(super) fn add_vehicle_clips(&mut self, world: &World) {
        for id in 0..world.entities.len() {
            self.add_vehicle_clip(world, id);
        }
    }

    /// A func_vehicleclip's colliders, one for each brush, which no trace and no other body
    /// meets. Nothing for an entity of another class.
    pub fn add_vehicle_clip(&mut self, world: &World, id: usize) {
        let clip = |e: &&modkit_core::Entity| e.class() == "func_vehicleclip";
        let Some(entity) = world.entities.get(id).filter(clip) else {
            return;
        };
        let model = (entity.get("model"))
            .and_then(|m| m.strip_prefix('*')?.parse::<usize>().ok())
            .and_then(|model| world.brush_models.iter().find(|m| m.id == model));
        let turned = entity.get("angles").and_then(modkit_core::parse_vec3);
        let position = pose(entity.origin(), angles(turned.unwrap_or_default()));
        for shape in (model.iter().flat_map(|m| &m.brushes)).filter_map(brush_shape) {
            let collider = ColliderBuilder::new(shape)
                .position(position)
                .user_data(id as u128 + 1)
                .friction(0.8)
                .collision_groups(VEHICLE_CLIP_GROUPS)
                .active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS);
            let collider = self.colliders.insert(collider);
            self.world_sides.clip_brushes.insert(collider);
            self.world_brush_contents.insert(collider, 0);
            self.npc_collider_contents.insert(collider, 0);
            self.entity_colliders.entry(id).or_default().push(collider);
        }
    }
}

/// What is around one vehicle (`VehicleTraceRay`, `VehiclePointInWater`).
pub struct Around<'a> {
    pub physics: &'a Physics,
    pub world: &'a World,
    pub id: usize,
}

impl Around<'_> {
    /// The first solid thing but the vehicle itself: how far along, its normal and friction.
    fn solid(&self, start: Vec3, end: Vec3) -> Option<(f32, Vec3, f32)> {
        let physics = self.physics;
        let length = start.distance(end);
        let direction = (end - start) / length;
        let own = self.id as u128 + 1;
        let solid = |handle: ColliderHandle, collider: &Collider| {
            let contents = physics.world_brush_contents.get(&handle);
            collider.is_enabled()
                && collider.user_data != own
                && contents.is_none_or(|contents| contents & MASK_SOLID != 0)
        };
        let filter = QueryFilter::default()
            .groups(QUERY_GROUPS)
            .exclude_sensors()
            .predicate(&solid);
        let ray = Ray::new(vector(start), direction);
        let (handle, hit) =
            (physics.queries(filter)).cast_ray_and_get_normal(&ray, length * SCALE, true)?;
        let normal = Vec3::new(hit.normal.x, hit.normal.y, hit.normal.z);
        let side = physics.world_sides.side(handle, normal);
        let named = || {
            let name = physics.collider_materials.get(&handle)?;
            Some(self.world.surface_materials.get(name)?.friction)
        };
        let friction = side.map(|side| side.friction).or_else(named);
        let part = hit.time_of_impact / SCALE / length;
        Some((part, normal, friction.unwrap_or(0.8)))
    }
}

impl Surroundings for Around<'_> {
    fn ray(&self, start: Vec3, end: Vec3) -> Option<Contact> {
        let solid = self.solid(start, end);
        let water = self.physics.waters.enter(start, end);
        if let Some(part) = water.filter(|part| solid.is_none_or(|(at, ..)| *part < at)) {
            return Some(Contact {
                point: start.lerp(end, part),
                normal: Vec3::Z,
                surface: Surface::Water,
            });
        }
        let (part, normal, friction) = solid?;
        Some(Contact {
            point: start.lerp(end, part),
            normal,
            surface: Surface::Ground { friction },
        })
    }

    fn depth(&self, point: Vec3) -> f32 {
        self.physics.waters.depth(point)
    }
}
