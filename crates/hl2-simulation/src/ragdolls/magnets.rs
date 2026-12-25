//! phys_ragdollmagnet (Source SDK server/CRagdollMagnet.cpp): when an NPC dies near one, its force
//! is added to the force of the death, so that the body falls where the map wants it.

use crate::entities::Scene;
use glam::Vec3;
use modkit_core::{parse_vec3, Entity, World};

/// SF_RAGDOLLMAGNET_BAR: it pulls along its whole axis, not only at its origin.
const BAR: u32 = 0x2;

struct Magnet {
    origin: Vec3,
    /// The other end of a bar.
    end: Option<Vec3>,
    radius: f32,
    force: f32,
}

impl Magnet {
    fn of(e: &Entity) -> Self {
        let number = |key: &str| {
            let value = e.get(key).and_then(|v| v.trim().parse::<f32>().ok());
            value.filter(|v| v.is_finite()).unwrap_or(0.)
        };
        let bar = crate::npc_makers::flags(e) & BAR != 0;
        let axis = || e.get("axis").and_then(parse_vec3).unwrap_or(Vec3::ZERO);
        Self {
            origin: e.origin(),
            end: bar.then(axis),
            radius: number("radius"),
            force: number("force"),
        }
    }

    /// DistToPoint: a bar reaches what is beside it, not beyond its ends, as a square.
    fn distance(&self, point: Vec3) -> Option<f32> {
        let from = point - self.origin;
        let Some(end) = self.end else {
            return Some(from.length());
        };
        let axis = (end - self.origin).normalize_or_zero();
        if axis.dot(from) < 0. || axis.dot(point - end) > 0. {
            return None;
        }
        // VectorVectors.
        let right = if axis.truncate() == glam::Vec2::ZERO {
            Vec3::NEG_Y
        } else {
            axis.cross(Vec3::Z).normalize_or_zero()
        };
        let up = right.cross(axis);
        Some(right.dot(from).abs().max(up.dot(from).abs()))
    }

    /// GetForceVector (kg in/s).
    fn pull(&self, center: Vec3) -> Vec3 {
        let to = self.end.map_or(self.origin, |end| {
            let bar = end - self.origin;
            let along = (center - self.origin).dot(bar) / bar.length_squared().max(1e-6);
            self.origin + bar * along.clamp(0., 1.)
        });
        (to - center).normalize_or_zero() * self.force
    }
}

/// The force of the magnet that takes an NPC which dies at `center` (FindBestMagnet): the first
/// that has it as its target, else the nearest without a target that reaches it.
fn force(world: &World, scene: &Scene, name: &str, center: Vec3) -> Option<Vec3> {
    let mut best: Option<(f32, Magnet)> = None;
    for (id, e) in world.entities.iter().enumerate() {
        let on = |id: usize| scene.states.get(id).is_some_and(|s| s.enabled && !s.killed);
        if e.class() != "phys_ragdollmagnet" || !on(id) {
            continue;
        }
        let magnet = Magnet::of(e);
        if let Some(target) = e.get("target").map(str::trim).filter(|t| !t.is_empty()) {
            if target.eq_ignore_ascii_case(name) {
                return Some(magnet.pull(center));
            }
            continue;
        }
        let Some(distance) = magnet.distance(center) else {
            continue;
        };
        let nearer = best.as_ref().is_none_or(|(least, _)| distance < *least);
        if nearer && distance <= magnet.radius {
            best = Some((distance, magnet));
        }
    }
    best.map(|(_, magnet)| magnet.pull(center))
}

/// CBaseCombatCharacter::Event_Killed: the force that killed an NPC (taken from the scene) and the
/// magnet's on top of it.
pub(super) fn death_force(
    world: &World,
    scene: &mut Scene,
    npc: usize,
) -> Option<(Vec3, Option<Vec3>)> {
    let death = scene.npc_death_forces.remove(&npc);
    let e = world.entities.get(npc);
    let Some(e) = e.filter(|e| e.class().starts_with("npc_")) else {
        return death;
    };
    let hull = crate::physics::npc_hull(e.class());
    let middle = hull.map_or(Vec3::Z * 36., |(mins, maxs)| (mins + maxs) / 2.);
    let center = scene.states.get(npc)?.origin + middle;
    let name = e.get("targetname").map_or("", str::trim);
    let Some(pull) = force(world, scene, name, center) else {
        return death;
    };
    let (force, at) = death.unwrap_or((Vec3::ZERO, None));
    Some((force + pull, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(keys: &[(&str, &str)]) -> Entity {
        let own = |(k, v): &(&str, &str)| (k.to_string(), v.to_string());
        Entity {
            properties: keys.iter().map(own).collect(),
        }
    }

    /// A cop whose middle is at `at`, and the magnets.
    fn pull(at: Vec3, magnets: &[&[(&str, &str)]]) -> Option<Vec3> {
        let feet = at - Vec3::Z * 36.;
        let feet = format!("{} {} {}", feet.x, feet.y, feet.z);
        let cop = entity(&[
            ("classname", "npc_metropolice"),
            ("targetname", "cop"),
            ("origin", &feet),
        ]);
        let magnet = |keys: &&[(&str, &str)]| {
            let mut all = vec![("classname", "phys_ragdollmagnet"), ("force", "3000")];
            all.extend_from_slice(keys);
            entity(&all)
        };
        let mut world = World {
            entities: vec![cop],
            ..Default::default()
        };
        world.entities.extend(magnets.iter().map(magnet));
        let mut scene = Scene::new(&world);
        scene.npc_death_forces.insert(0, (Vec3::Y * 10., None));
        let force = death_force(&world, &mut scene, 0).unwrap().0 - Vec3::Y * 10.;
        (force != Vec3::ZERO).then_some(force)
    }

    #[test]
    fn a_point_magnet_pulls_whoever_dies_in_its_radius() {
        let magnet: &[(&str, &str)] = &[("origin", "0 0 100"), ("radius", "96")];
        let near = pull(Vec3::new(90., 0., 100.), &[magnet]).unwrap();
        assert!(near.distance(Vec3::X * -3000.) < 1., "{near}");
        assert_eq!(pull(Vec3::new(100., 0., 100.), &[magnet]), None);
        // The nearer one wins; one that is switched off does not count.
        let other: &[(&str, &str)] = &[("origin", "80 0 100"), ("radius", "96")];
        let nearer = pull(Vec3::new(60., 0., 100.), &[magnet, other]).unwrap();
        assert!(nearer.x > 0., "{nearer}");
        let off: &[(&str, &str)] = &[
            ("origin", "80 0 100"),
            ("radius", "96"),
            ("StartDisabled", "1"),
        ];
        let left = pull(Vec3::new(60., 0., 100.), &[magnet, off]).unwrap();
        assert!(left.x < 0., "{left}");
    }

    /// d1_canals_01's walkway rails: a bar pulls straight to its axis, between its ends only.
    #[test]
    fn a_bar_magnet_pulls_to_its_axis() {
        let bar: &[(&str, &str)] = &[
            ("origin", "0 0 100"),
            ("axis", "200 0 100"),
            ("spawnflags", "2"),
            ("radius", "128"),
        ];
        let beside = pull(Vec3::new(150., 100., 100.), &[bar]).unwrap();
        assert!(beside.distance(Vec3::Y * -3000.) < 1., "{beside}");
        assert_eq!(pull(Vec3::new(210., 10., 100.), &[bar]), None);
        assert_eq!(pull(Vec3::new(-10., 10., 100.), &[bar]), None);
        // Its reach is a square: 120 to the side and 120 up is within 128.
        assert!(pull(Vec3::new(100., 120., 220.), &[bar]).is_some());
    }

    /// d1_canals_01a's gallery cops: a magnet with a target takes only that one, however far.
    #[test]
    fn a_magnet_with_a_target_takes_only_that_one() {
        let near: &[(&str, &str)] = &[("origin", "10 0 100"), ("radius", "96")];
        let own: &[(&str, &str)] = &[("origin", "0 900 100"), ("target", "cop")];
        let others: &[(&str, &str)] = &[
            ("origin", "0 0 90"),
            ("radius", "96"),
            ("target", "someone"),
        ];
        let force = pull(Vec3::new(0., 0., 100.), &[near, others, own]).unwrap();
        assert!(force.distance(Vec3::Y * 3000.) < 1., "{force}");
        let force = pull(Vec3::new(0., 0., 100.), &[others, near]).unwrap();
        assert!(force.distance(Vec3::X * 3000.) < 1., "{force}");
    }
}
