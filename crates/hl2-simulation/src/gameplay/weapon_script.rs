//! Read weapon script sound entries once while building the weapon definitions.
use source_assets::keyvalues::Entry;
use std::collections::BTreeMap;

pub(super) fn sounds(root: &Entry) -> BTreeMap<String, String> {
    root.get("SoundData")
        .map(|e| {
            e.children()
                .iter()
                .filter_map(|entry| entry.text().map(|sound| (entry.key.clone(), sound.into())))
                .collect()
        })
        .unwrap_or_default()
}

/// Measured installed MDL durations `(frames - 1) / fps`; loaded clips take precedence.
pub(super) fn fallback_duration(class: &str, animation: &str) -> f64 {
    match (class, animation) {
        ("weapon_smg1", "draw") | ("weapon_ar2", "ir_draw") => 25. / 30.,
        ("weapon_357", "draw") => 1.,
        ("weapon_pistol", "draw") => 24. / 30.,
        ("weapon_pistol", "drawempty") => 29. / 30.,
        ("weapon_crowbar", "draw") => 28. / 30.,
        ("weapon_shotgun", "draw") => 22. / 30.,
        ("weapon_smg1", "reload") => 1.5,
        ("weapon_smg1", "altfire") => 16. / 30.,
        ("weapon_ar2", "ir_fire2") => 21. / 30.,
        ("weapon_ar2", "shake") => 1.,
        ("weapon_ar2", "ir_reload") => 47. / 30.,
        ("weapon_357", "reload") => 110. / 30.,
        ("weapon_pistol", "reload") => 43. / 30.,
        ("weapon_shotgun", "reload1") => 0.5,
        ("weapon_shotgun", "reload2") => 0.4,
        ("weapon_shotgun", "reload3") => 13. / 30.,
        ("weapon_shotgun", "pump") => 16. / 30.,
        ("weapon_shotgun", "fire01" | "dryfire") => 10. / 30.,
        ("weapon_shotgun", "altfire") => 15. / 30.,
        (_, "dryfire") => 0.2,
        _ => 0.5,
    }
}

pub(crate) fn duration(world: &modkit_core::World, weapon: &super::Weapon, animation: &str) -> f64 {
    world
        .rigs
        .get(&format!("{}#0", weapon.viewmodel.to_lowercase()))
        .and_then(|r| r.clips.get(animation))
        .map(|c| c.duration() as f64)
        .filter(|v| *v > 0.)
        .unwrap_or_else(|| fallback_duration(weapon_class(weapon), animation))
}

fn weapon_class(weapon: &super::Weapon) -> &str {
    if !weapon.class.is_empty() {
        return &weapon.class;
    }
    match weapon.ammo_type.as_str() {
        "Pistol" => "weapon_pistol",
        "357" => "weapon_357",
        "SMG1" => "weapon_smg1",
        "AR2" => "weapon_ar2",
        "Buckshot" => "weapon_shotgun",
        _ => "weapon_crowbar",
    }
}

pub(super) fn is_automatic(class: &str) -> bool {
    matches!(class, "weapon_smg1" | "weapon_ar2")
}

pub(super) fn fire_rate(class: &str) -> f64 {
    match class {
        // Retail vtable methods corroborate SMG1/AR2. .357 PrimaryAttack loads 0.75.
        "weapon_smg1" => 0.075f32 as f64,
        "weapon_ar2" => 0.1f32 as f64,
        "weapon_357" => 0.75,
        "weapon_crowbar" => 0.4f32 as f64,
        _ => 0.5,
    }
}

pub(super) fn cone(degrees: f32) -> f32 {
    // Source uses these rounded float32 vector constants. In particular retail
    // AR2/SMG1 GetBulletSpread return bit patterns 3cd67770 / 3d32aae3.
    match degrees {
        1. => 0.00873,
        3. => 0.02618,
        5. => 0.04362,
        6. => 0.05234,
        10. => 0.08716,
        _ => (degrees.to_radians() * 0.5).sin(),
    }
}

/// Source SDK `m_bFiresUnderwater`: crowbar, pistol, crossbow, gravity gun, and bugbait.
pub(crate) fn fires_underwater(class: &str) -> bool {
    matches!(
        class,
        "weapon_crowbar"
            | "weapon_pistol"
            | "weapon_crossbow"
            | "weapon_physcannon"
            | "weapon_bugbait"
    )
}

/// Source SDK `m_bAltFiresUnderwater`: crossbow zoom, gravity gun pickup/pull, and bugbait squeeze.
pub(crate) fn alt_fires_underwater(class: &str) -> bool {
    matches!(
        class,
        "weapon_crossbow" | "weapon_physcannon" | "weapon_bugbait"
    )
}

impl super::Inventory {
    pub(crate) fn blocked_underwater_primary(
        &mut self,
        weapon: &super::Weapon,
        world: &modkit_core::World,
        scene: &mut crate::entities::Scene,
    ) -> bool {
        if self.water_level != 3 || fires_underwater(&self.active) {
            return false;
        }
        super::play_sound(scene, weapon, "empty", world, "");
        self.next_attack = scene.time + 0.2;
        true
    }

    pub(crate) fn blocked_underwater_secondary(
        &mut self,
        weapon: &super::Weapon,
        world: &modkit_core::World,
        scene: &mut crate::entities::Scene,
        use_primary_timer: bool,
    ) -> bool {
        if self.water_level != 3 || alt_fires_underwater(&self.active) {
            return false;
        }
        super::play_sound(scene, weapon, "empty", world, "");
        let cooldown = scene.time + 0.2;
        if use_primary_timer {
            self.next_attack = cooldown;
        } else {
            self.next_secondary.insert(self.active.clone(), cooldown);
        }
        true
    }

    pub(super) fn handle_empty_clip(
        &mut self,
        weapons: &BTreeMap<String, super::Weapon>,
        w: &super::Weapon,
        world: &modkit_core::World,
        scene: &mut crate::entities::Scene,
    ) {
        if is_automatic(&self.active) {
            // Retail SMG1/AR2 share HandleFireOnEmpty: the first call clicks and latches;
            // the next tries reload. Neither changes next_attack nor selects dryfire.
            let empty = self.empty_fire.entry(self.active.clone()).or_default();
            if empty.latched {
                self.try_automatic_empty_reload(weapons, scene, world);
            } else {
                if scene.time > empty.next_sound {
                    super::play_sound(scene, w, "empty", world, "");
                    empty.next_sound = scene.time + 0.5;
                }
                empty.latched = true;
            }
        } else if self.ammo(&w.ammo_type) > 0 {
            self.reload(weapons, scene, world);
        } else if self.active == "weapon_crossbow" {
            // HandleFireOnEmpty: the empty click (0.5 s apart); no dry-fire sequence.
            let empty = self.empty_fire.entry(self.active.clone()).or_default();
            if scene.time > empty.next_sound {
                super::play_sound(scene, w, "empty", world, "");
                empty.next_sound = scene.time + 0.5;
            }
        } else {
            self.empty_attack(world, w, scene);
        }
    }

    pub(super) fn frag_start_throw(
        &mut self,
        weapon: &super::Weapon,
        world: &modkit_core::World,
        scene: &mut crate::entities::Scene,
        primary: bool,
        secondary: bool,
        ammo: i32,
    ) {
        let time = scene.time;
        let next_secondary = self
            .next_secondary
            .get("weapon_frag")
            .copied()
            .unwrap_or(0.);
        if ammo <= 0 || self.frag.redraw {
            return;
        }
        // Base ItemPostFrame: attack2 before attack; underwater blocks new drawbacks.
        if secondary && next_secondary <= time {
            if self.blocked_underwater_secondary(weapon, world, scene, false) {
                return;
            }
            self.frag.paused = 2;
            self.animate("drawbacklow", time);
            self.next_secondary
                .insert("weapon_frag".into(), f64::INFINITY);
        } else if primary && self.next_attack <= time {
            if self.blocked_underwater_primary(weapon, world, scene) {
                return;
            }
            self.frag.paused = 1;
            self.animate("drawbackhigh", time);
            self.next_attack = f64::INFINITY;
        }
    }
}

impl super::Inventory {
    pub(super) fn primary_spread(&mut self) -> f32 {
        let spread_cone = match self.active.as_str() {
            "weapon_pistol" => {
                let ramp = (self.penalty / 1.5).clamp(0., 1.);
                // Source VectorLerp interpolates cone components, not angles.
                cone(1.) + (cone(6.) - cone(1.)) * ramp
            }
            "weapon_smg1" => cone(5.),
            "weapon_ar2" => cone(3.),
            "weapon_shotgun" => cone(10.),
            _ => 0.,
        };
        if self.active == "weapon_pistol" {
            self.penalty += 0.2;
        }
        spread_cone
    }
}
