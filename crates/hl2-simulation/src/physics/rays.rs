//! Ray queries against the physics world: shots, impacts, the ground and picking.
use super::{
    groups_filter, vector, Collider, ColliderHandle, Physics, RayHit, HULL_GROUP, MASK_SHOT,
    NPC_GROUP, PICK_GROUPS, PROJECTILE_GROUP, QUERY_GROUPS, RAGDOLL_GROUP, SCALE, SHADOW_GROUP,
};
use glam::Vec3;
use modkit_core::World;
use rapier3d::prelude::{Group, InteractionGroups, InteractionTestMode, QueryFilter, Ray};

/// Sight lines pass through NPC hulls, model meshes, and studio hitboxes (`NPC_GROUP`), so
/// skipping them in the interaction bitmask avoids running the predicate on ~1,400 hitbox
/// colliders per ray.
pub(super) const SIGHT_GROUPS: InteractionGroups = InteractionGroups::new(
    Group::ALL,
    Group::ALL
        .difference(PROJECTILE_GROUP)
        .difference(SHADOW_GROUP)
        .difference(HULL_GROUP)
        .difference(RAGDOLL_GROUP)
        .difference(NPC_GROUP),
    InteractionTestMode::Or,
);

struct MaskedSegment<P> {
    direction: Vec3,
    length: f32,
    ray: Ray,
    predicate: P,
}

/// The number the world's colliders show: also the player's, who has none.
const WORLD: usize = usize::MAX;

/// Whether a ray that leaves `excluded` out meets what belongs to `entity`. The world stops every
/// ray, also one that leaves the player out.
pub(super) fn meets(entity: usize, excluded: &[usize]) -> bool {
    entity == WORLD || !excluded.contains(&entity)
}
/// StandardFilterRules for a mask without CONTENTS_MONSTER (MASK_SOLID_BRUSHONLY): the world,
/// static props included, and brush entities stop it; the studio models of NPCs, doors and
/// props do not.
pub fn is_brush(world: &World, entity: usize) -> bool {
    (world.entities.get(entity)).map_or(entity == WORLD, |e| {
        e.get("model").is_some_and(|m| m.starts_with('*'))
    })
}

impl Physics {
    pub(super) fn hitgroup(&self, handle: ColliderHandle) -> i32 {
        self.collider_hitgroups.get(&handle).copied().unwrap_or(0)
    }
    pub(super) fn hitbox_bone(&self, handle: ColliderHandle) -> Option<usize> {
        self.collider_hitbox_bones.get(&handle).copied()
    }
    pub fn ray(&self, origin: Vec3, direction: Vec3, distance: f32) -> Option<(usize, Vec3)> {
        self.impact_ray(origin, direction, distance)
            .map(|h| (h.entity, h.position))
    }
    /// Shot/use trace (MASK_SHOT, MASK_SOLID): player/NPC-only clip brushes do not stop
    /// it.
    pub fn impact_ray(&self, origin: Vec3, direction: Vec3, distance: f32) -> Option<RayHit> {
        self.ray_with(origin, direction, distance, QUERY_GROUPS, false)
    }
    /// `impact_ray` that skips the shooter's own colliders (an NPC's FireBullets
    /// ignores its owner: CTraceFilterSkipTwoEntities).
    pub fn shot_ray(
        &self,
        origin: Vec3,
        direction: Vec3,
        distance: f32,
        excluded: &[usize],
    ) -> Option<RayHit> {
        self.cast_shot(origin, direction, distance, &|handle, collider| {
            self.stops_shots(handle, collider, excluded)
        })
    }
    /// Whether `collider` stops a shot that leaves `excluded` out: clip brushes never do.
    fn stops_shots(&self, handle: ColliderHandle, collider: &Collider, excluded: &[usize]) -> bool {
        collider.is_enabled()
            && !self.world_sides.clip_brushes.contains(&handle)
            && meets((collider.user_data as usize).wrapping_sub(1), excluded)
    }
    /// One ray cast (QUERY_GROUPS) under `predicate`, as a RayHit with its hitgroup and bone.
    pub(super) fn cast_shot(
        &self,
        origin: Vec3,
        direction: Vec3,
        distance: f32,
        predicate: &dyn Fn(ColliderHandle, &Collider) -> bool,
    ) -> Option<RayHit> {
        self.cast_in(QUERY_GROUPS, origin, direction, distance, predicate)
    }
    /// One ray cast in `groups` under `predicate`, as a RayHit with its hitgroup and bone.
    fn cast_in(
        &self,
        groups: InteractionGroups,
        origin: Vec3,
        direction: Vec3,
        distance: f32,
        predicate: &dyn Fn(ColliderHandle, &Collider) -> bool,
    ) -> Option<RayHit> {
        let ray = Ray::new(
            vector(origin),
            Vec3::new(direction.x, direction.y, direction.z),
        );
        let (h, hit) = self
            .queries(groups_filter(groups).predicate(&predicate))
            .cast_ray_and_get_normal(&ray, distance * SCALE, true)?;
        let id = self.colliders[h].user_data as usize;
        Some(RayHit {
            entity: id.wrapping_sub(1),
            position: origin + direction * (hit.time_of_impact / SCALE),
            normal: Vec3::new(hit.normal.x, hit.normal.y, hit.normal.z),
            hitgroup: self.hitgroup(h),
            bone: self.hitbox_bone(h),
        })
    }
    /// A bullet trace (FireBullets, MASK_SHOT): `shot_ray` that also passes brushes
    /// without MASK_SHOT contents (CONTENTS_GRATE fences).
    pub fn bullet_ray(
        &self,
        origin: Vec3,
        direction: Vec3,
        distance: f32,
        excluded: &[usize],
    ) -> Option<RayHit> {
        let predicate = |handle: ColliderHandle, collider: &Collider| {
            self.stops_shots(handle, collider, excluded)
                && self
                    .npc_collider_contents
                    .get(&handle)
                    .is_none_or(|contents| contents & MASK_SHOT != 0)
        };
        self.cast_shot(origin, direction, distance, &predicate)
    }
    /// Ground trace under the player (MASK_PLAYERSOLID: player clips count, NPC-only clips
    /// do not: the station's DETAIL|MONSTERCLIP slab under the arriving train is not the
    /// player's ground).
    pub fn ground_ray(&self, origin: Vec3, direction: Vec3, distance: f32) -> Option<RayHit> {
        self.ray_with(origin, direction, distance, QUERY_GROUPS, true)
    }
    /// `impact_ray` with COLLISION_GROUP_NONE: also hits thrown frags.
    pub fn pick_ray(&self, origin: Vec3, direction: Vec3, distance: f32) -> Option<RayHit> {
        self.ray_with(origin, direction, distance, PICK_GROUPS, false)
    }
    /// The player's Use trace: `pick_ray` with player clips, which a button may be made of.
    pub fn use_ray(&self, origin: Vec3, direction: Vec3, distance: f32) -> Option<RayHit> {
        self.ray_with(origin, direction, distance, PICK_GROUPS, true)
    }
    /// `use_ray` with a box.
    pub fn use_hull(
        &self,
        origin: Vec3,
        direction: Vec3,
        distance: f32,
        half: Vec3,
    ) -> Option<RayHit> {
        self.hull_with(origin, direction, distance, half, PICK_GROUPS, true)
    }
    /// `impact_hull` with COLLISION_GROUP_NONE: also hits thrown frags.
    pub fn pick_hull(
        &self,
        origin: Vec3,
        direction: Vec3,
        distance: f32,
        half: Vec3,
    ) -> Option<RayHit> {
        self.hull_with(origin, direction, distance, half, PICK_GROUPS, false)
    }
    /// Whether a trace meets this collider: a clip brush only with `player_clips`, and only
    /// when it stops players (an NPC-only clip never counts).
    pub(super) fn traced(&self, handle: ColliderHandle, player_clips: bool) -> bool {
        // SDK bspflags.h MASK_PLAYERSOLID.
        const MASK_PLAYERSOLID: u32 = 0x1 | 0x4000 | 0x10000 | 0x2 | 0x2000000 | 0x8;
        let contents = || self.world_brush_contents.get(&handle);
        !self.world_sides.clip_brushes.contains(&handle)
            || player_clips && contents().is_some_and(|c| c & MASK_PLAYERSOLID != 0)
    }
    pub(super) fn ray_with(
        &self,
        origin: Vec3,
        direction: Vec3,
        distance: f32,
        groups: InteractionGroups,
        player_clips: bool,
    ) -> Option<RayHit> {
        let predicate = |handle: ColliderHandle, collider: &Collider| {
            collider.is_enabled() && self.traced(handle, player_clips)
        };
        self.cast_in(groups, origin, direction, distance, &predicate)
    }
}

impl super::Physics {
    /// The model key of an NPC whose traces use its studio hitboxes.
    pub fn studio_model(&self, id: usize) -> Option<&str> {
        let set = self.studio_hitboxes.get(&id)?;
        Some(set.asset_key.as_str())
    }
}
impl Physics {
    /// `filtered_ray` with a contents mask (MASK_BLOCKLOS is 0x4041: windows and grates do not
    /// block it).
    pub fn masked_ray(
        &self,
        start: Vec3,
        end: Vec3,
        mask: u32,
        keep: &dyn Fn(usize) -> bool,
    ) -> Option<RayHit> {
        self.masked_ray_in(QUERY_GROUPS, start, end, mask, keep)
    }
    /// `masked_ray` through NPCs (`SIGHT_GROUPS`): a mask without CONTENTS_MONSTER.
    pub fn masked_sight_ray(
        &self,
        start: Vec3,
        end: Vec3,
        mask: u32,
        keep: &dyn Fn(usize) -> bool,
    ) -> Option<RayHit> {
        self.masked_ray_in(SIGHT_GROUPS, start, end, mask, keep)
    }
    /// Point missiles need the entry face of thin brushes. Use the indexed
    /// BSP planes directly, then check the shorter segment against non-brush
    /// colliders. A zero contents mask skips only the static world brushes.
    pub(crate) fn launcher_trace(&self, start: Vec3, end: Vec3) -> modkit_core::Trace {
        let mut trace =
            self.player_world_brushes
                .trace(start, end, Vec3::ZERO, Vec3::ZERO, super::MASK_SOLID);
        if trace.start_solid {
            trace.fraction = 0.;
            // An embedded spawn still detonates at the start point; give the
            // scorch/splash orientation the direction back along the travel.
            let back = (start - end).normalize_or_zero();
            if back.length_squared() > 0. {
                trace.normal = back;
            }
        } else if let Some(hit) =
            self.masked_ray(start, start.lerp(end, trace.fraction), 0, &|_| true)
        {
            trace.fraction =
                (start.distance(hit.position) / start.distance(end)).min(trace.fraction);
            trace.normal = hit.normal;
        }
        trace
    }

    fn masked_segment<'a>(
        &'a self,
        start: Vec3,
        end: Vec3,
        mask: u32,
        keep: &'a dyn Fn(usize) -> bool,
    ) -> Option<MaskedSegment<impl Fn(ColliderHandle, &Collider) -> bool + 'a>> {
        let delta = end - start;
        let length = delta.length();
        if !length.is_finite() || length <= 1e-5 {
            return None;
        }
        let direction = delta / length;
        let ray = Ray::new(
            vector(start),
            Vec3::new(direction.x, direction.y, direction.z),
        );
        let contents = if mask == 0 {
            &self.world_brush_contents
        } else {
            &self.npc_collider_contents
        };
        let predicate = move |handle: ColliderHandle, collider: &Collider| {
            let entity = (collider.user_data as usize).wrapping_sub(1);
            collider.is_enabled()
                && keep(entity)
                && contents
                    .get(&handle)
                    .is_none_or(|contents| contents & mask != 0)
        };
        Some(MaskedSegment {
            direction,
            length,
            ray,
            predicate,
        })
    }
    fn masked_ray_in(
        &self,
        groups: InteractionGroups,
        start: Vec3,
        end: Vec3,
        mask: u32,
        keep: &dyn Fn(usize) -> bool,
    ) -> Option<RayHit> {
        let seg = self.masked_segment(start, end, mask, keep)?;
        let (handle, hit) = self
            .queries(
                QueryFilter::default()
                    .groups(groups)
                    .exclude_sensors()
                    .predicate(&seg.predicate),
            )
            .cast_ray_and_get_normal(&seg.ray, seg.length * SCALE, true)?;
        Some(RayHit {
            entity: (self.colliders[handle].user_data as usize).wrapping_sub(1),
            position: start + seg.direction * (hit.time_of_impact / SCALE),
            normal: Vec3::new(hit.normal.x, hit.normal.y, hit.normal.z),
            hitgroup: self.hitgroup(handle),
            bone: self.hitbox_bone(handle),
        })
    }
    /// Early-exit boolean blocker test matching `masked_ray_in`, stopping on the first hit.
    pub(super) fn masked_ray_blocked(
        &self,
        groups: InteractionGroups,
        start: Vec3,
        end: Vec3,
        mask: u32,
        keep: &dyn Fn(usize) -> bool,
    ) -> bool {
        let Some(seg) = self.masked_segment(start, end, mask, keep) else {
            return false;
        };
        let blocked = self
            .queries(
                QueryFilter::default()
                    .groups(groups)
                    .exclude_sensors()
                    .predicate(&seg.predicate),
            )
            .intersect_ray(seg.ray, seg.length * SCALE, true)
            .next()
            .is_some();
        blocked
    }
    /// True if `projectile_ray(start, end, excluded)` would hit any collider.
    pub fn ray_blocked(&self, start: Vec3, end: Vec3, excluded: &[usize]) -> bool {
        let keep = |entity| meets(entity, excluded);
        self.masked_ray_blocked(QUERY_GROUPS, start, end, 0x0200_400b, &keep)
    }
    /// MASK_SOLID_BRUSHONLY: where a trace from `start` to `end` meets the world's solid
    /// brushes, which alone stop it (a point_spotlight's beam).
    pub fn brush_ray(&self, start: Vec3, end: Vec3) -> Option<Vec3> {
        const MASK_SOLID_BRUSHONLY: u32 = 0x400b;
        self.brush_hit(start, end, MASK_SOLID_BRUSHONLY)
            .map(|(_, p)| p)
    }

    /// Identity of the first convex brush that stops sight (MASK_OPAQUE: not glass, nor a
    /// grate), for testing whether a single occluder covers the entire hull of a set of rays
    /// from one eye.
    pub fn brush_occluder(&self, start: Vec3, end: Vec3) -> Option<impl Eq + use<>> {
        self.brush_occluder_hit(start, end).map(|(id, _)| id)
    }

    /// Also return the entry point so a depth query can reject a clipped face.
    pub fn brush_occluder_hit(&self, start: Vec3, end: Vec3) -> Option<(impl Eq + use<>, Vec3)> {
        const MASK_OPAQUE: u32 = 0x4081;
        self.brush_hit(start, end, MASK_OPAQUE)
    }

    fn brush_hit(&self, start: Vec3, end: Vec3, mask: u32) -> Option<(ColliderHandle, Vec3)> {
        let delta = end - start;
        let length = delta.length();
        if !length.is_finite() || length <= 1e-5 {
            return None;
        }
        let direction = delta / length;
        let predicate = |handle: ColliderHandle, _: &Collider| {
            self.world_brush_contents
                .get(&handle)
                .is_some_and(|contents| contents & mask != 0)
        };
        let (id, toi) = self
            .queries(
                QueryFilter::default()
                    .groups(QUERY_GROUPS)
                    .exclude_sensors()
                    .predicate(&predicate),
            )
            .cast_ray(&Ray::new(vector(start), direction), length * SCALE, true)?;
        Some((id, start + direction * (toi / SCALE)))
    }
    fn project_static_collider(
        &self,
        hit: &RayHit,
        has_key: impl Fn(ColliderHandle) -> bool,
    ) -> Option<ColliderHandle> {
        if hit.entity != usize::MAX {
            return None;
        }
        let point = vector(hit.position - hit.normal * 0.25);
        let predicate = |handle: ColliderHandle, collider: &Collider| {
            collider.user_data == 0 && has_key(handle)
        };
        let (handle, projection) = self
            .queries(
                QueryFilter::default()
                    .exclude_sensors()
                    .predicate(&predicate),
            )
            .project_point(point, f32::MAX, true)?;
        let gap = (projection.point - point).length() / SCALE;
        (projection.is_inside || gap < 0.5).then_some(handle)
    }
    /// The `.phy` surfaceprop of the static prop a trace hit (`World::model_surfaceprops`):
    /// its hull can sit off its drawn mesh (a bench's curved back, a tree's trunk), so the
    /// drawn surface under the hit cannot name it. None for a hit on anything else.
    pub fn static_surfaceprop(&self, hit: &RayHit) -> Option<&str> {
        let handle =
            self.project_static_collider(hit, |h| self.collider_materials.contains_key(&h))?;
        self.collider_materials.get(&handle).map(String::as_str)
    }
    /// The `World::model_instances` index of the solid static prop a trace hit, if any.
    pub fn static_prop_index(&self, hit: &RayHit) -> Option<usize> {
        let handle =
            self.project_static_collider(hit, |h| self.static_prop_colliders.contains_key(&h))?;
        self.static_prop_colliders.get(&handle).copied()
    }
}
