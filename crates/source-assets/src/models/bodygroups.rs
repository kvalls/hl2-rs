//! Which entities change their body at runtime, and the body values that gives.
use super::{body_parts, read_model_body, runtime_skins::sent_input, BodyPart, ModelReport};
use crate::vpk::Vfs;
use modkit_core::{Entity, ModelInstance, World};
use std::collections::{BTreeMap, BTreeSet};

/// Classes whose AI calls SetBodygroup after spawning, and the groups it changes:
/// CNPC_PoisonZombie's head crab (ReleaseHeadcrab's fRemoveHead, group 1), nest crabs
/// (ZOMBIE_BODYGROUP_NEST_BASE 2..4) and the crab in its hand (ZOMBIE_BODYGROUP_THROW 5).
pub const RUNTIME_BODYGROUPS: &[(&str, &[usize])] = &[
    ("npc_poisonzombie", &[1, 2, 3, 4, 5]),
    // CNPC_Manhack::SpinBlades: the solid blade (MANHACK_BODYGROUP_BLADE 1, also what
    // StartEngine brings out) and the blur (MANHACK_BODYGROUP_BLUR 2) that replaces it at
    // speed. Without group 2 the blur bodies were never built and the blade stayed drawn.
    ("npc_manhack", &[1, 2]),
    // CPropAirboat: the gun (EnableGun), the propeller and its blur (UpdatePropeller).
    ("prop_vehicle_airboat", &[1, 2, 3]),
    // CItem_AmmoCrate: its ammunition is gone while it is open after a use (PR #5).
    ("item_ammo_crate", &[1]),
];
/// Every body value reachable from `body` by setting `groups` (each to any submodel).
pub fn body_variants(parts: &[(usize, i32)], body: i32, groups: &[usize]) -> Vec<i32> {
    let mut bodies = vec![body];
    for &group in groups {
        let Some(&part) = parts.get(group) else {
            continue;
        };
        bodies = bodies
            .iter()
            .flat_map(|&b| (0..part.0 as i32).map(move |v| set_body_value(part, b, v)))
            .collect();
    }
    bodies.sort_unstable();
    bodies.dedup();
    bodies
}
/// The bodies a map's outputs give its entities, by the name they are sent to: CBaseAnimating's
/// SetBodyGroup input writes its value into m_nBody itself (broken window bars, the light of an
/// airlock's scanner, the blur of a propeller trap).
#[derive(Clone, Debug, Default)]
pub struct GivenBodies(BTreeMap<String, BTreeSet<i32>>);
impl GivenBodies {
    pub fn of(world: &World) -> Self {
        let mut given = Self::default();
        for (_, value) in world.entities.iter().flat_map(|e| &e.properties) {
            let Some((target, input, body)) = sent_input(value) else {
                continue;
            };
            let sets = input.eq_ignore_ascii_case("SetBodyGroup");
            if let (true, Ok(body)) = (sets, body.parse()) {
                let bodies = given.0.entry(target.to_lowercase()).or_default();
                bodies.insert(body);
            }
        }
        given
    }
    fn to(&self, e: &Entity) -> BTreeSet<i32> {
        let Some(name) = e.get("targetname").filter(|_| !self.0.is_empty()) else {
            return BTreeSet::new();
        };
        let name = name.trim().to_lowercase();
        let called = |target: &str| match target.strip_suffix('*') {
            Some(start) => name.starts_with(start),
            None => name == target,
        };
        (self.0.iter().filter(|(target, _)| called(target)))
            .flat_map(|(_, bodies)| bodies.iter().copied())
            .collect()
    }
    /// Every body `instance` may be drawn with: its own, those its class switches to, and those
    /// the map gives it.
    pub fn drawable(&self, world: &World, instance: &ModelInstance) -> Vec<i32> {
        let Some(e) = instance.entity.and_then(|id| world.entities.get(id)) else {
            return vec![instance.body];
        };
        let parts = world.model_body_parts.get(&instance.model.to_lowercase());
        let mut bodies: BTreeSet<i32> = match (class_groups(e.class()), parts) {
            (Some(groups), Some(parts)) => body_variants(parts, instance.body, groups)
                .into_iter()
                .collect(),
            _ => [instance.body].into(),
        };
        bodies.append(&mut self.to(e));
        bodies.into_iter().collect()
    }
}
fn class_groups(class: &str) -> Option<&'static [usize]> {
    let mut rows = RUNTIME_BODYGROUPS.iter();
    rows.find(|(c, _)| *c == class).map(|(_, groups)| *groups)
}
/// Loads the bodies that instances switch to at runtime into `model_assets`, and the body part
/// table of the classes that set single groups, at map load so the frame systems never read
/// models.
pub(super) fn append_variants(world: &mut World, vfs: &Vfs, report: &mut ModelReport) {
    let given = GivenBodies::of(world);
    for i in 0..world.model_instances.len() {
        let instance = &world.model_instances[i];
        let Some(e) = instance.entity.and_then(|id| world.entities.get(id)) else {
            continue;
        };
        let sets_groups = class_groups(e.class()).is_some();
        if !sets_groups && given.to(e).is_empty() {
            continue;
        }
        let (instance, path) = (instance.clone(), instance.model.to_lowercase());
        if sets_groups && !world.model_body_parts.contains_key(&path) {
            let parts = match vfs.read(&path).ok().flatten().map(|d| body_parts(&d)) {
                Some(Ok(parts)) => parts,
                _ => {
                    (report.errors).push(format!("{path}: no body parts for runtime bodygroups"));
                    continue;
                }
            };
            let parts = parts.iter().map(|p| (p.models, p.base)).collect();
            world.model_body_parts.insert(path.clone(), parts);
        }
        for body in given.drawable(world, &instance) {
            let variant = ModelInstance {
                body,
                ..instance.clone()
            };
            let key = variant.asset_key();
            if world.model_assets.contains_key(&key) {
                continue;
            }
            match read_model_body(vfs, &path, instance.skin, body) {
                Ok(mut surfaces) => {
                    modkit_core::look::dress(&instance.look, &mut surfaces);
                    world.model_assets.insert(key, surfaces);
                }
                Err(e) => report.errors.push(format!("{key}: {e:#}")),
            }
        }
    }
}

/// Apply the class's initial bodygroups before choosing the model asset.
pub fn entity_body(vfs: &Vfs, entity: &modkit_core::Entity, entity_id: usize, model: &str) -> i32 {
    let mut body = entity
        .get("body")
        .and_then(|b| b.trim().parse().ok())
        .unwrap_or(0);
    let class = entity.class();
    if !matches!(
        class,
        "prop_door_rotating"
            | "npc_zombie"
            | "npc_zombie_torso"
            | "npc_fastzombie"
            | "npc_fastzombie_torso"
            | "npc_poisonzombie"
            | "item_ammo_crate"
    ) {
        return body;
    }
    let group_one = if class == "prop_door_rotating" {
        let hardware = entity
            .get("hardware")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        if body == 0 && hardware == 0 {
            return body;
        }
        hardware
    } else {
        1
    };
    let Some(parts) = vfs
        .read(&model.replace('\\', "/"))
        .ok()
        .flatten()
        .and_then(|data| body_parts(&data).ok())
    else {
        return body;
    };
    body = set_bodygroup(&parts, body, 1, group_one);
    if class == "item_ammo_crate" {
        return body;
    }
    if class == "npc_poisonzombie" {
        let crabs = entity
            .get("crabcount")
            .and_then(|c| c.trim().parse::<i32>().ok())
            .filter(|c| *c > 0)
            .unwrap_or(3)
            .min(3);
        let mask = match crabs {
            1 => [0x01, 0x02, 0x04][entity_id % 3],
            2 => [0x03, 0x05, 0x06][entity_id % 3],
            _ => 7,
        };
        for i in 0..3 {
            body = set_bodygroup(&parts, body, 2 + i, i32::from(mask & (1 << i) != 0));
        }
    }
    body
}

/// CBaseAnimating::SetBodygroup -> ::SetBodygroup: the body value with `group` set to
/// `value` (unknown groups or values leave `body` unchanged).
pub fn set_bodygroup(parts: &[BodyPart], body: i32, group: usize, value: i32) -> i32 {
    let Some(part) = parts.get(group) else {
        return body;
    };
    set_body_value((part.models, part.base), body, value)
}

/// ::SetBodygroup for one body part given as (submodel count, base).
pub fn set_body_value((models, base): (usize, i32), body: i32, value: i32) -> i32 {
    let models = models as i32;
    if value < 0 || value >= models || base <= 0 {
        return body;
    }
    let current = (body / base) % models;
    body - current * base + value * base
}

/// ::GetBodygroup for one body part given as (submodel count, base).
pub fn body_value((models, base): (usize, i32), body: i32) -> i32 {
    if models <= 1 || base <= 0 {
        0
    } else {
        (body / base).rem_euclid(models as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed Half-Life 2"]
    fn door_hardware_selects_the_authored_group() {
        let root = crate::install::discover().unwrap();
        let vfs = Vfs::mount_game(&root, "hl2").unwrap();
        for (body, hardware, expected) in [("0", "1", 1), ("1", "0", 0), ("1", "99", 1)] {
            let door = modkit_core::Entity {
                properties: vec![
                    ("classname".into(), "prop_door_rotating".into()),
                    ("body".into(), body.into()),
                    ("hardware".into(), hardware.into()),
                ],
            };
            assert_eq!(
                entity_body(&vfs, &door, 0, "models/props_c17/door01_left.mdl"),
                expected
            );
        }
    }

    /// manhack.mdl's body parts as (models, base): Body, Blade (none or the blade) and
    /// BladeBlur (none or the blur). SpinBlades shows the blade alone, both, or the blur
    /// alone, so every one of those bodies must be preloaded.
    #[test]
    fn manhack_runtime_bodies_include_the_blur() {
        let parts = [(1, 1), (2, 1), (2, 2)];
        let (_, groups) = RUNTIME_BODYGROUPS
            .iter()
            .find(|(class, _)| *class == "npc_manhack")
            .expect("manhack row");
        let bodies = body_variants(&parts, 0, groups);
        // 1: blade, 3: blade and blur (speed 20-40), 2: blur alone (40 and over).
        assert_eq!(bodies, vec![0, 1, 2, 3]);
    }

    fn entity(pairs: &[(&str, &str)]) -> Entity {
        Entity {
            properties: (pairs.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        }
    }
    const BARS: &str = "models/props_wasteland/woodwall030b_window01a_bars.mdl";
    fn window(target: &str, name: &str) -> World {
        let sent = format!("{target}\x1bSetBodyGroup\x1b1\x1b0\x1b-1");
        World {
            entities: vec![
                entity(&[("classname", "func_breakable"), ("OnBreak", &sent)]),
                entity(&[
                    ("classname", "prop_dynamic"),
                    ("targetname", name),
                    ("model", BARS),
                    ("origin", "0 0 0"),
                ]),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn a_prop_may_be_drawn_with_the_bodies_the_map_sends_it() {
        let drawable = |target: &str, name: &str| {
            let world = window(target, name);
            let bars = ModelInstance {
                background: false,
                model: BARS.into(),
                origin: glam::Vec3::ZERO,
                angles: glam::Vec3::ZERO,
                skin: 0,
                body: 0,
                scale: 1.,
                kind: "prop_dynamic".into(),
                solid: true,
                solid_mode: None,
                entity: Some(1),
                look: Default::default(),
            };
            GivenBodies::of(&world).drawable(&world, &bars)
        };
        assert_eq!(drawable("Bars_1", "bars_1"), [0, 1]);
        assert_eq!(drawable("bars_*", "Bars_1"), [0, 1]);
        assert_eq!(drawable("bars_2", "bars_1"), [0]);
    }

    /// The bars of the canals' windows break with the glass.
    #[test]
    #[ignore = "reads the installed game (HL2_ROOT)"]
    fn owned_window_bars_load_with_their_broken_body() {
        let vfs = Vfs::mount(&crate::install::discover().unwrap()).unwrap();
        let mut world = window("bars", "bars");
        super::super::append_models(&mut world, &vfs);
        let bars = world.model_instances[0].clone();
        let triangles = |body| {
            let drawn = ModelInstance {
                body,
                ..bars.clone()
            };
            let surfaces = &world.model_assets[&drawn.asset_key()];
            surfaces.iter().map(|s| s.indices.len() / 3).sum::<usize>()
        };
        println!("whole {}, broken {}", triangles(0), triangles(1));
        assert!(triangles(0) != triangles(1));
    }
}
