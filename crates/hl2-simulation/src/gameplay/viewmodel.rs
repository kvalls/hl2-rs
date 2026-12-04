//! SendWeaponAnim: viewmodel activities resolve to a weighted random sequence (Source SDK
//! `game/shared/animation.cpp` SelectWeightedSequence), so a crowbar swing plays one of
//! `hitcenter1`..`hitcenter3` or `misscenter1`/`misscenter2`. The draws come from a stream of
//! their own, so bullet spread and the other weapon effects keep their random sequence.
use super::{duration, play_sound, Inventory, Weapon};
use crate::entities::Scene;
use modkit_core::World;

/// The fixed fire sequences (fire ladders by consecutive shots, Source SDK
/// `weapon_pistol.cpp` / `basehlcombatweapon.cpp` GetPrimaryAttackActivity).
fn fire_animation(class: &str, burst: usize) -> &'static str {
    match class {
        "weapon_shotgun" => "fire01",
        "weapon_smg1" => ["fire01", "fire02", "fire03", "fire04"][burst.saturating_sub(1).min(3)],
        "weapon_ar2" => ["ir_fire", "fire2", "fire3", "fire4"][burst.saturating_sub(1).min(3)],
        "weapon_pistol" => ["fire", "fire1", "fire2", "fire3"][burst.min(3)],
        _ => "fire",
    }
}

/// The viewmodel sequence for an activity with the first weighted choice, or the lowercase
/// activity name when the rig is absent. For idles and lookups that are not a send.
pub(crate) fn activity_sequence(world: &World, weapon: &Weapon, activity: &str) -> String {
    world
        .rigs
        .get(&format!("{}#0", weapon.viewmodel.to_lowercase()))
        .and_then(|rig| {
            rig.lookup_sequence(activity, None, |_| 0)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| activity.to_lowercase())
}

impl Inventory {
    /// SelectWeightedSequence for `activity` on the viewmodel, drawing from the viewmodel stream.
    pub(crate) fn pick_sequence(
        &mut self,
        world: &World,
        weapon: &Weapon,
        activity: &str,
    ) -> String {
        let current = self.animation.clone();
        let random = &mut self.vm_rng;
        world
            .rigs
            .get(&format!("{}#0", weapon.viewmodel.to_lowercase()))
            .and_then(|rig| {
                rig.lookup_sequence(activity, Some(&current), |upper| {
                    *random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
                    (*random >> 32) as u32 % upper
                })
                .map(str::to_owned)
            })
            .unwrap_or_else(|| activity.to_lowercase())
    }

    /// SendWeaponAnim(activity) at `time`.
    pub(crate) fn send_activity(
        &mut self,
        world: &World,
        weapon: &Weapon,
        activity: &str,
        time: f64,
    ) {
        let sequence = self.pick_sequence(world, weapon, activity);
        self.animate(&sequence, time);
    }

    /// The primary attack's animation. The crowbar sends ACT_VM_MISSCENTER here; a hit
    /// replaces it with ACT_VM_HITCENTER in the same tick (`hit`), as Swing sends one or the other.
    pub(super) fn send_fire_animation(&mut self, world: &World, weapon: &Weapon, time: f64) {
        if self.active == "weapon_crowbar" {
            self.send_activity(world, weapon, "ACT_VM_MISSCENTER", time);
        } else {
            self.animate(fire_animation(&self.active, self.burst), time);
        }
    }

    /// An empty clip with no reserve. The pistol and shotgun send ACT_VM_DRYFIRE and wait
    /// for it (Source SDK `weapon_pistol.cpp` DryFire); the .357 only clicks, 0.15 s apart
    /// (`weapon_357.cpp` PrimaryAttack).
    pub(super) fn empty_attack(&mut self, world: &World, weapon: &Weapon, scene: &mut Scene) {
        if self.active == "weapon_357" {
            self.next_attack = scene.time + 0.15;
            self.soonest_attack = self.next_attack;
            play_sound(scene, weapon, "empty", world, "");
            return;
        }
        self.soonest_attack = scene.time + 0.2;
        self.send_activity(world, weapon, "ACT_VM_DRYFIRE", scene.time);
        if self.animation == "act_vm_dryfire" {
            // No rig (headless): the installed shotgun and SMG name their dry fire this.
            self.animate("dryfire", scene.time);
        }
        self.next_attack = scene.time + duration(world, weapon, &self.animation);
        let animation = self.animation.clone();
        play_sound(scene, weapon, "empty", world, &animation);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use modkit_core::animation::{Clip, Rig, Sequence};

    fn world_with(sequences: &[(&str, &str)]) -> (World, Weapon) {
        let weapon = Weapon {
            class: "weapon_crowbar".into(),
            viewmodel: "models/weapons/v_test.mdl".into(),
            ..Default::default()
        };
        let mut rig = Rig::default();
        for (i, (name, activity)) in sequences.iter().enumerate() {
            rig.sequences
                .push(Sequence::new(name, activity, 1, i as u32));
            rig.clips.insert(
                (*name).into(),
                Clip {
                    events: vec![],
                    fps: 30.,
                    looping: false,
                    frames: vec![vec![]; 16],
                    layer: Default::default(),
                },
            );
        }
        let mut world = World::default();
        world.rigs.insert("models/weapons/v_test.mdl#0".into(), rig);
        (world, weapon)
    }

    #[test]
    fn a_send_reaches_every_weighted_variant_without_touching_spread() {
        let (world, weapon) = world_with(&[
            ("hitcenter1", "ACT_VM_HITCENTER"),
            ("hitcenter2", "ACT_VM_HITCENTER"),
            ("hitcenter3", "ACT_VM_HITCENTER"),
            ("misscenter1", "ACT_VM_MISSCENTER"),
        ]);
        let mut inventory = Inventory::default();
        let spread_seed = inventory.rng;
        let mut seen = std::collections::BTreeSet::new();
        for i in 0..60 {
            inventory.send_activity(&world, &weapon, "ACT_VM_HITCENTER", f64::from(i));
            seen.insert(inventory.animation.clone());
        }
        assert_eq!(seen.len(), 3, "{seen:?}");
        assert!(seen.iter().all(|s| s.starts_with("hitcenter")));
        assert_eq!(inventory.rng, spread_seed);
        // The same seed draws the same sequence order.
        let mut again = Inventory::default();
        let mut first = Inventory::default();
        again.send_activity(&world, &weapon, "ACT_VM_HITCENTER", 0.);
        first.send_activity(&world, &weapon, "ACT_VM_HITCENTER", 0.);
        assert_eq!(again.animation, first.animation);
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_viewmodels_load_every_variant_their_sends_pick_from() {
        let vfs =
            source_assets::vpk::Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        let weapons = crate::gameplay::definitions(&vfs).unwrap();
        let mut world = World::default();
        crate::actors::prepare_weapons(&mut world, &vfs, &weapons).unwrap();
        for (class, activity, expected) in [
            (
                "weapon_crowbar",
                "ACT_VM_MISSCENTER",
                &["misscenter1", "misscenter2"][..],
            ),
            (
                "weapon_crowbar",
                "ACT_VM_HITCENTER",
                &["hitcenter1", "hitcenter2", "hitcenter3"][..],
            ),
            ("weapon_pistol", "ACT_VM_DRYFIRE", &["fireempty"][..]),
            ("weapon_shotgun", "ACT_VM_DRYFIRE", &["dryfire"][..]),
        ] {
            let weapon = &weapons[class];
            let mut inventory = Inventory {
                active: class.into(),
                ..Default::default()
            };
            let mut seen = std::collections::BTreeSet::new();
            for i in 0..60 {
                inventory.send_activity(&world, weapon, activity, f64::from(i));
                seen.insert(inventory.animation.clone());
            }
            let rig = &world.rigs[&format!("{}#0", weapon.viewmodel.to_lowercase())];
            assert!(
                seen.iter().all(|s| rig.clips.contains_key(s)),
                "{class} {seen:?}"
            );
            let expected: std::collections::BTreeSet<_> =
                expected.iter().map(|s| (*s).to_owned()).collect();
            assert_eq!(seen, expected, "{class} {activity}");
        }
    }

    #[test]
    fn dry_fire_sends_the_activity_and_the_357_only_clicks() {
        let (world, mut weapon) = world_with(&[("fireempty", "ACT_VM_DRYFIRE")]);
        let mut scene = Scene::new(&world);
        scene.time = 10.;
        let mut inventory = Inventory {
            active: "weapon_pistol".into(),
            ..Default::default()
        };
        weapon.class = "weapon_pistol".into();
        inventory.empty_attack(&world, &weapon, &mut scene);
        assert_eq!(inventory.animation, "fireempty");
        assert!((inventory.next_attack - (10. + 0.5)).abs() < 1e-6);
        let mut revolver = Inventory {
            active: "weapon_357".into(),
            ..Default::default()
        };
        revolver.empty_attack(&world, &weapon, &mut scene);
        assert_ne!(revolver.animation, "fireempty");
        assert!((revolver.next_attack - 10.15).abs() < 1e-6);
    }
}
