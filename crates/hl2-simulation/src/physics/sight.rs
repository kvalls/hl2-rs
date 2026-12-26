//! What stops a look: CBaseEntity::FVisible traces MASK_BLOCKLOS_AND_NPCS through CTraceFilterLOS.
use super::{rays::meets, Physics, CONTENTS_MONSTER};
use glam::Vec3;
use modkit_core::{is_actor_class, Entity, ModelInstance, World};

/// CONTENTS_SOLID | CONTENTS_MOVEABLE | CONTENTS_BLOCKLOS: world windows and grates let looks by.
const MASK_BLOCKLOS: u32 = 0x4041;
const CONTENTS_SOLID: u32 = 0x1;
const CONTENTS_GRATE: u32 = 0x8;

/// The contents of a model's colliders, for the masks of traces.
pub(super) fn contents(world: &World, instance: &ModelInstance) -> u32 {
    let sight = world.model_sight.get(&instance.asset_key());
    if is_actor_class(&instance.kind) {
        CONTENTS_MONSTER
    } else if sight.is_some_and(|s| s.grate) {
        CONTENTS_GRATE
    } else {
        CONTENTS_SOLID
    }
}

/// Characters, items and weapons never stop looks.
fn never_covers(class: &str) -> bool {
    is_actor_class(class) || class.starts_with("item_") || class.starts_with("weapon_")
}

impl Physics {
    /// Notes an instance whose entity does not stop looks (CBaseEntity::BlocksLOS): also props
    /// of a model that is no cover.
    pub(super) fn note_sight(&mut self, world: &World, instance: &ModelInstance) {
        let kind = instance.kind.as_str();
        let prop = ["prop_physics", "prop_dynamic", "dynamic_prop", "prop_door"];
        let small = world.model_sight.get(&instance.asset_key());
        let past = never_covers(kind)
            || prop.iter().any(|class| kind.starts_with(class))
                && small.is_some_and(|sight| sight.looked_past);
        if let Some(id) = instance.entity.filter(|_| past) {
            self.world_sides.looked_past.insert(id);
        }
    }

    /// Notes an entity of the map that does not stop looks: also brushes drawn in another way
    /// than normal, which are transparent (StandardFilterRules).
    pub(super) fn note_entity_sight(&mut self, id: usize, entity: &Entity) {
        let mode = entity.get("rendermode").map(|m| m.trim().parse::<i32>());
        let clear = entity.get("model").is_some_and(|m| m.starts_with('*'))
            && mode.is_some_and(|mode| mode.is_ok_and(|mode| mode != 0));
        if clear || never_covers(entity.class()) {
            self.world_sides.looked_past.insert(id);
        }
    }

    /// Where a look first ends on something that stops it.
    pub fn sight_ray(&self, from: Vec3, to: Vec3, ignore: &[usize]) -> Option<Vec3> {
        let past = &self.world_sides.looked_past;
        let keep = |id: usize| !past.contains(&id) && meets(id, ignore);
        self.masked_sight_ray(from, to, MASK_BLOCKLOS, &keep)
            .map(|hit| hit.position)
    }

    /// Whether something stops a look, whatever is met first: cheaper than [`Self::sight_ray`].
    pub fn sight_blocked(&self, from: Vec3, to: Vec3, ignore: &[usize]) -> bool {
        let past = &self.world_sides.looked_past;
        let keep = |id: usize| !past.contains(&id) && meets(id, ignore);
        self.masked_ray_blocked(super::rays::SIGHT_GROUPS, from, to, MASK_BLOCKLOS, &keep)
    }

    /// Whether what the player sees by, of the entities `keep` allows, covers the way `from` `to`.
    pub fn view_blocked(&self, from: Vec3, to: Vec3, keep: &dyn Fn(usize) -> bool) -> bool {
        self.masked_ray_blocked(super::rays::SIGHT_GROUPS, from, to, 0x0200_400b, keep)
    }
}
