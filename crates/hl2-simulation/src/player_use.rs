//! What the player's Use key reaches, after `CBasePlayer::FindUseEntity` (Source SDK
//! `game/shared/baseplayer_shared.cpp`): the thing under the crosshair, else what boxes swept
//! below and above it meet, else a usable thing near the line of view. Props, buttons, doors,
//! chargers and characters all go through this one search.
use crate::{
    entities::{buttons, number, Scene},
    grab,
    physics::{is_projectile_entity, Physics},
    player_pickup::can_pickup,
};
use glam::Vec3;
use modkit_core::{movement::Player, Entity, World};

/// CHL2_Player::PlayerUse: something to use is there (a character answers for himself), or nothing.
pub const SOUNDS: [&str; 2] = ["HL2Player.Use", "HL2Player.UseDeny"];
/// PLAYER_USE_RADIUS (baseplayer_shared.h).
pub const USE_RADIUS: f32 = 80.;
/// VEC_VIEW.
const EYE_HEIGHT: f32 = 64.;
/// FindUseEntity's down tangents after the forward line (45, 30, 20, 15, 10, -10, -15).
const TANGENTS: [f32; 7] = [
    1.,
    0.577_350_26,
    0.363_970_23,
    0.267_949_2,
    0.176_326_98,
    -0.176_326_98,
    -0.267_949_2,
];
/// MASK_OPAQUE_AND_NPCS: what hides a character from the player; rails and fences do not.
const MASK_OPAQUE_AND_NPCS: u32 = 0x1 | 0x80 | 0x4000 | 0x200_0000;
/// SF_PHYSPROP_ENABLE_PICKUP_OUTPUT and SF_PHYSBOX_ENABLE_PICKUP_OUTPUT.
const PROP_TELLS_USE: u32 = 0x100;
const PHYSBOX_TELLS_USE: u32 = 0x80000;
const DOOR_USABLE: u32 = 256;
const DOOR_IGNORES_USE: u32 = 32768;
const BRUSH_IGNORES_USE: u32 = 2;

/// The player's allies, who answer Use: CNPC_PlayerCompanion and CAI_PlayerAlly.
pub(crate) const ALLIES: &[&str] = &[
    "npc_citizen",
    "npc_alyx",
    "npc_barney",
    "npc_vortigaunt",
    "npc_fisherman",
    "npc_monk",
    "npc_gman",
    "npc_mossman",
];
/// Usable too, but no allies: not through rails, nor picked out of a group.
const OTHER_USABLE_NPCS: &[&str] = &["npc_metropolice", "npc_turret_floor"];
/// The ones with an OnPlayerUse output.
const NPCS_THAT_TELL_USE: &[&str] = &["npc_citizen", "npc_alyx", "npc_barney", "npc_vortigaunt"];

/// Where the player looks from.
#[derive(Clone, Copy, Debug)]
pub struct UseView {
    pub eye: Vec3,
    pub forward: Vec3,
    pub feet: Vec3,
    height: f32,
}

impl UseView {
    /// The view of a player who stands or, in `fly`, hangs in the air with the feet that
    /// go with the eye.
    pub fn of(player: &Player, eye: Vec3, forward: Vec3, fly: bool) -> Self {
        match fly {
            true => Self::new(eye, forward, eye - Vec3::Z * EYE_HEIGHT, false),
            false => Self::new(eye, forward, player.feet, player.crouched),
        }
    }

    pub fn new(eye: Vec3, forward: Vec3, feet: Vec3, crouched: bool) -> Self {
        let height = if crouched { 36. } else { 72. };
        Self {
            eye,
            forward,
            feet,
            height,
        }
    }

    /// Distance from `point` to the line of view (CalcDistanceToLine).
    fn off_center(&self, point: Vec3) -> f32 {
        let along = (point - self.eye).dot(self.forward);
        point.distance(self.eye + self.forward * along)
    }

    /// How far a hit is from the player: heights within the body count as level.
    fn reach(&self, hit: Vec3) -> f32 {
        let mut delta = hit - self.eye;
        let below = self.feet.z - hit.z;
        let above = hit.z - (self.feet.z + self.height);
        delta.z = below.max(above).max(0.);
        delta.length()
    }
}

/// ObjectCaps: how an entity can be used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Caps {
    /// On the press of the key (FCAP_IMPULSE_USE and the ones that only claim the press).
    press: bool,
    /// While it is held (FCAP_CONTINUOUS_USE).
    held: bool,
    /// Also from beside the crosshair (FCAP_USE_IN_RADIUS).
    near: bool,
}

impl Caps {
    const PRESS: Self = Self {
        press: true,
        held: false,
        near: false,
    };
    const NEAR: Self = Self {
        near: true,
        ..Self::PRESS
    };

    fn usable(self) -> bool {
        self.press || self.held
    }
}

/// What a Use goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UseTarget {
    pub entity: usize,
    /// It works for as long as the key is held.
    pub held: bool,
    /// A character, who answers for himself instead of the use sound.
    pub character: bool,
}

/// The classes that can have FCAP_USE_IN_RADIUS.
fn used_beside(class: &str) -> bool {
    buttons::is_button(class)
        || crate::func_tank::CLASSES.contains(&class)
        || matches!(
            class,
            "func_door"
                | "func_door_rotating"
                | "prop_door_rotating"
                | "item_ammo_crate"
                | crate::vehicles::AIRBOAT
        )
}

fn flags(e: &Entity) -> u32 {
    number(e, "spawnflags", 0.) as u32
}

impl Scene {
    fn own_caps(&self, world: &World, physics: &Physics, id: usize) -> Caps {
        let pickup = |id| can_pickup(world, physics, id);
        if is_projectile_entity(id) {
            return if pickup(id) {
                Caps::NEAR
            } else {
                Caps::default()
            };
        }
        let Some(e) = world.entities.get(id) else {
            return Caps::default();
        };
        if let Some(held) = buttons::takes_use(e) {
            return Caps { held, ..Caps::NEAR };
        }
        if self.is_charger(id) {
            return Caps {
                held: true,
                ..Caps::PRESS
            };
        }
        let flags = flags(e);
        let when = |usable: bool, caps: Caps| if usable { caps } else { Caps::default() };
        match e.class() {
            "func_door" | "func_door_rotating" => when(flags & DOOR_USABLE != 0, Caps::NEAR),
            "prop_door_rotating" => when(flags & DOOR_IGNORES_USE == 0, Caps::NEAR),
            "item_ammo_crate" | crate::vehicles::AIRBOAT => Caps::NEAR,
            crate::entities::vehicles::CLASS => Caps::PRESS,
            class if crate::func_tank::CLASSES.contains(&class) => Caps::NEAR,
            "func_brush" | "func_monitor" => when(flags & BRUSH_IGNORES_USE == 0, Caps::PRESS),
            // FCAP_DIRECTIONAL_USE: it takes the press, though no one drives it here.
            "func_tracktrain" | crate::apc::CLASS => Caps::PRESS,
            "func_physbox" => when(flags & PHYSBOX_TELLS_USE != 0 || pickup(id), Caps::PRESS),
            class if crate::brush_solidity::is_breakable_prop(class) => {
                when(flags & PROP_TELLS_USE != 0 || pickup(id), Caps::PRESS)
            }
            class if ALLIES.contains(&class) || OTHER_USABLE_NPCS.contains(&class) => Caps::PRESS,
            _ => when(pickup(id), Caps::PRESS),
        }
    }

    /// The entity that answers when `id` is used, and how it can be: one without a use of its
    /// own passes it to what it is attached to, as the model of a lever does.
    fn answers_use(&self, world: &World, physics: &Physics, id: usize) -> Option<(usize, Caps)> {
        self.answers_use_above(world, physics, id, 8)
    }

    /// `depth` ends a loop of parents.
    fn answers_use_above(
        &self,
        world: &World,
        physics: &Physics,
        id: usize,
        depth: u8,
    ) -> Option<(usize, Caps)> {
        let state = self.states.get(id);
        if depth == 0 || state.is_some_and(|s| s.dead()) {
            return None;
        }
        let own = self.own_caps(world, physics, id);
        let class = world.entities.get(id).map_or("", |e| e.class());
        // A brush claims the press but does nothing with it.
        let passes = !own.usable() || matches!(class, "func_brush" | "func_monitor");
        let parent = state.and_then(|s| s.parent.as_ref()).filter(|_| passes);
        parent
            .and_then(|p| self.answers_use_above(world, physics, p.entity, depth - 1))
            .or(own.usable().then_some((id, own)))
    }

    /// CalcNearestPoint: on the entity's own box for brushes, solid or not, else on its shape.
    fn use_point(&self, world: &World, physics: &Physics, id: usize, eye: Vec3) -> Option<Vec3> {
        let state = world.entities.get(id).and(self.states.get(id));
        let brush = state.and_then(|state| Some((state, self.brush_model(world, id)?)));
        if let Some((state, model)) = brush {
            let local = state.rotation.inverse() * (eye - state.origin);
            let near = local.clamp(model.mins, model.maxs);
            return Some(state.origin + state.rotation * near);
        }
        physics
            .entity_closest_point(id, eye)
            .or(grab::center(physics, id))
    }

    /// FindUseEntity.
    pub fn find_use(&self, world: &World, physics: &Physics, view: &UseView) -> Option<UseTarget> {
        let found = self
            .use_by_trace(world, physics, view)
            .unwrap_or_else(|traced| self.use_nearby(world, physics, view, traced))
            .or_else(|| self.ally_behind_rails(world, physics, view))?;
        let found = self.seen_character(world, physics, view, found);
        let (entity, caps) = self.answers_use(world, physics, found)?;
        let class = world.entities.get(entity).map_or("", |e| e.class());
        Some(UseTarget {
            entity,
            held: caps.held,
            character: class.starts_with("npc_"),
        })
    }

    /// `find_use` for a key that is still held: only what works while it is (chargers, wheels).
    pub fn find_held_use(&self, world: &World, physics: &Physics, view: &UseView) -> Option<usize> {
        if !self.chargers.any() && !self.buttons.any_held() {
            return None;
        }
        let found = self.find_use(world, physics, view)?;
        found.held.then_some(found.entity)
    }

    /// The traces: `Ok` for what is under the crosshair, else the last thing a box met.
    fn use_by_trace(
        &self,
        world: &World,
        physics: &Physics,
        view: &UseView,
    ) -> Result<Option<usize>, Option<usize>> {
        let right = view.forward.cross(Vec3::Z).normalize_or(Vec3::Y);
        let up = right.cross(view.forward).normalize_or(Vec3::Z);
        let usable = |hit: crate::physics::RayHit| {
            let near = view.reach(hit.position) < USE_RADIUS;
            let usable = near && self.answers_use(world, physics, hit.entity).is_some();
            usable.then_some(hit.entity)
        };
        let straight = physics.use_ray(view.eye, view.forward, 1024.);
        if let Some(id) = straight.and_then(usable) {
            return Ok(Some(id));
        }
        let boxes = TANGENTS.iter().filter_map(|tangent| {
            let down = (view.forward - up * *tangent).normalize_or_zero();
            physics.use_hull(view.eye, down, 72., Vec3::splat(16.))
        });
        Err(boxes.filter_map(usable).last())
    }

    /// The sphere around the eye: things that are usable from beside the crosshair, within the
    /// 0.8 cone, nearer to the line of view than what the boxes met and not behind anything.
    fn use_nearby(
        &self,
        world: &World,
        physics: &Physics,
        view: &UseView,
        traced: Option<usize>,
    ) -> Option<usize> {
        let ground = physics
            .impact_ray(view.feet + Vec3::Z * 2., -Vec3::Z, 4.)
            .map(|hit| hit.entity)
            .filter(|id| {
                let ground = world.entities.get(*id);
                ground.is_some_and(|e| e.class() == "func_tracktrain")
            });
        let mut nearest = ground.or(traced);
        let mut distance = nearest
            .and_then(|id| self.use_point(world, physics, id, view.eye))
            .map_or(f32::MAX, |point| view.off_center(point));
        let thrown = physics
            .dynamic
            .keys()
            .copied()
            .filter(|id| is_projectile_entity(*id));
        for id in (0..self.states.len()).chain(thrown) {
            // The place is cheap to test, so it comes before the entity's keys.
            let class = world.entities.get(id).map_or("", |e| e.class());
            if !(is_projectile_entity(id) || used_beside(class))
                || self.states.get(id).is_some_and(|s| s.dead())
            {
                continue;
            }
            let Some(point) = self.use_point(world, physics, id, view.eye) else {
                continue;
            };
            let to = point - view.eye;
            let length = to.length();
            let ahead = to.normalize_or_zero().dot(view.forward) >= 0.8;
            let off = view.off_center(point);
            if length > USE_RADIUS || !ahead || off >= distance {
                continue;
            }
            if !self.own_caps(world, physics, id).near {
                continue;
            }
            let clear = physics
                .pick_ray(view.eye, to / length, length)
                .is_none_or(|hit| hit.entity == id || hit.position.distance(point) < 0.1);
            if clear {
                (nearest, distance) = (Some(id), off);
            }
        }
        nearest
    }

    /// Someone seen through a rail or fence that stopped the other traces.
    fn ally_behind_rails(&self, world: &World, physics: &Physics, view: &UseView) -> Option<usize> {
        let end = view.eye + view.forward * USE_RADIUS;
        let hit = physics.masked_ray(view.eye, end, MASK_OPAQUE_AND_NPCS, &|_| true)?;
        self.ally(world, hit.entity).then_some(hit.entity)
    }

    fn ally(&self, world: &World, id: usize) -> bool {
        let entity = world.entities.get(id);
        entity.is_some_and(|e| ALLIES.contains(&e.class()))
            && self.states.get(id).is_some_and(|s| !s.dead())
    }

    /// DoubleCheckUseNPC: in a group, the one the crosshair is on.
    fn seen_character(&self, world: &World, physics: &Physics, view: &UseView, id: usize) -> usize {
        if !self.ally(world, id) {
            return id;
        }
        let hit = physics.impact_ray(view.eye, view.forward, 1024.);
        hit.map(|hit| hit.entity)
            .filter(|other| self.ally(world, *other))
            .unwrap_or(id)
    }

    /// OnPlayerUse of the props, physics boxes and characters that have it.
    pub fn tell_use(&mut self, world: &World, id: usize) {
        let tells = world.entities.get(id).is_some_and(|e| match e.class() {
            "func_physbox" => flags(e) & PHYSBOX_TELLS_USE != 0,
            class if class.starts_with("prop_physics") => flags(e) & PROP_TELLS_USE != 0,
            class => NPCS_THAT_TELL_USE.contains(&class),
        });
        if tells {
            self.fire(id, "OnPlayerUse", usize::MAX);
        }
    }
}

#[cfg(test)]
mod owned_tests;
#[cfg(test)]
mod tests;
