//! NPC hull types (SDK ai_hull.h/ai_hull.cpp, the non-HL1 table): the bounds each class
//! sets with SetHullType, and the index that selects a node's per-hull offset and a
//! link's per-hull accepted move types in the node graph.
use crate::npc_probe::Hull;
use glam::Vec3;

/// Hull_t, in the order of the graph's per-hull arrays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum HullType {
    Human,
    SmallCentered,
    WideHuman,
    Tiny,
    WideShort,
    Medium,
    TinyCentered,
    Large,
    LargeCentered,
    MediumTall,
}
pub const HULL_TYPES: [HullType; 10] = [
    HullType::Human,
    HullType::SmallCentered,
    HullType::WideHuman,
    HullType::Tiny,
    HullType::WideShort,
    HullType::Medium,
    HullType::TinyCentered,
    HullType::Large,
    HullType::LargeCentered,
    HullType::MediumTall,
];
impl HullType {
    /// The graph's per-hull array index (NUM_HULLS order).
    pub fn index(self) -> usize {
        self as usize
    }
    /// NAI_Hull::Mins/Maxs.
    pub fn bounds(self) -> Hull {
        let (mins, maxs) = match self {
            Self::Human => ((-13., -13., 0.), (13., 13., 72.)),
            Self::SmallCentered => ((-20., -20., -20.), (20., 20., 20.)),
            Self::WideHuman => ((-15., -15., 0.), (15., 15., 72.)),
            Self::Tiny => ((-12., -12., 0.), (12., 12., 24.)),
            Self::WideShort => ((-35., -35., 0.), (35., 35., 32.)),
            Self::Medium => ((-16., -16., 0.), (16., 16., 64.)),
            Self::TinyCentered => ((-8., -8., -4.), (8., 8., 4.)),
            Self::Large => ((-40., -40., 0.), (40., 40., 100.)),
            Self::LargeCentered => ((-38., -38., -38.), (38., 38., 38.)),
            Self::MediumTall => ((-18., -18., 0.), (18., 18., 100.)),
        };
        Hull {
            mins: Vec3::from(mins),
            maxs: Vec3::from(maxs),
        }
    }
    /// The bounds scaled by the model scale (SetHullSizeNormal on a scaled model).
    pub fn scaled(self, scale: f32) -> Hull {
        let Hull { mins, maxs } = self.bounds();
        Hull {
            mins: mins * scale,
            maxs: maxs * scale,
        }
    }
    /// NAI_Hull::LookupId: the hull of that name, else the human one.
    pub fn named(name: &str) -> Self {
        const NAMES: [&str; 10] = [
            "HUMAN_HULL",
            "SMALL_CENTERED_HULL",
            "WIDE_HUMAN_HULL",
            "TINY_HULL",
            "WIDE_SHORT_HULL",
            "MEDIUM_HULL",
            "TINY_CENTERED_HULL",
            "LARGE_HULL",
            "LARGE_CENTERED_HULL",
            "MEDIUM_TALL_HULL",
        ];
        (NAMES.iter().position(|n| n.eq_ignore_ascii_case(name)))
            .map_or(Self::Human, |i| HULL_TYPES[i])
    }
    /// The table hull with these (scaled) bounds.
    pub fn from_bounds(hull: Hull, scale: f32) -> Option<Self> {
        HULL_TYPES.into_iter().find(|t| {
            let h = t.scaled(scale);
            h.mins.distance(hull.mins) <= 0.001 && h.maxs.distance(hull.maxs) <= 0.001
        })
    }
}
/// The hull each reviewed npc_* class's Spawn sets (SetHullType), for those done so far.
pub fn class_hull(class: &str) -> Option<HullType> {
    match class {
        "npc_metropolice" | "npc_combine_s" | "npc_citizen" | "npc_alyx" | "npc_barney"
        | "npc_kleiner" | "npc_eli" | "npc_breen" | "npc_mossman" | "npc_magnusson"
        | "npc_gman" | "npc_monk" | "npc_zombie" | "npc_zombine" | "npc_poisonzombie"
        | "npc_fastzombie" | "npc_stalker" | "npc_assassin" => Some(HullType::Human),
        // CZombie::SetZombieModel / CFastZombie::SetZombieModel with m_fIsTorso.
        "npc_zombie_torso" | "npc_fastzombie_torso" => Some(HullType::Tiny),
        // CBaseHeadcrab::Spawn.
        "npc_headcrab" | "npc_headcrab_fast" | "npc_headcrab_black" | "npc_headcrab_poison" => {
            Some(HullType::Tiny)
        }
        // CNPC_Crow::Spawn.
        "npc_crow" | "npc_pigeon" | "npc_seagull" => Some(HullType::Tiny),
        // CNPC_BaseScanner::Spawn and CNPC_Manhack::Spawn.
        "npc_cscanner" | "npc_manhack" => Some(HullType::TinyCentered),
        // CNPC_AttackHelicopter::Spawn and the gunship's; a dropship's own box is in `body_box`.
        "npc_helicopter" | "npc_combinegunship" | "npc_combinedropship" => {
            Some(HullType::LargeCentered)
        }
        // CNPC_Vortigaunt::Spawn (SDK hl2/npc_vortigaunt_episodic.cpp, HL2's vortigaunt too).
        "npc_vortigaunt" => Some(HullType::WideHuman),
        // CNPC_Dog::Spawn.
        "npc_dog" => Some(HullType::WideHuman),
        _ => None,
    }
}

/// An entity's hull: its class's, or the one a plain actor names (CGenericActor::Spawn,
/// hull_name; the human hull without one).
pub fn entity_hull(entity: &modkit_core::Entity) -> Option<HullType> {
    if !entity.is_plain_actor() {
        return class_hull(entity.class());
    }
    Some(
        entity
            .get("hull_name")
            .map_or(HullType::Human, HullType::named),
    )
}

/// The box an NPC's body collides with. A barnacle's hangs under its origin and has no hull type:
/// without this its collider is the whole bind mesh, tongue and all, and anyone under it stands
/// inside the body.
pub fn body_box(class: &str) -> Option<(glam::Vec3, glam::Vec3)> {
    if class == "npc_barnacle" {
        return Some((
            glam::Vec3::new(-16., -16., -40.),
            glam::Vec3::new(16., 16., 0.),
        ));
    }
    // DROPSHIP_BBOX_MIN and _MAX: its load has a body of its own.
    if class == "npc_combinedropship" {
        let low = glam::Vec3::new(-40., -40., 0.);
        return Some((low, glam::Vec3::splat(40.)));
    }
    class_hull(class).map(|t| {
        let hull = t.bounds();
        (hull.mins, hull.maxs)
    })
}

/// WorldSpaceCenter's height above the origin: the middle of the class hull (36 for the
/// human hull and classes not reviewed yet). A bullseye is a box around its origin
/// (CNPC_Bullseye::Spawn).
pub fn center_height(class: &str) -> f32 {
    if class == "npc_bullseye" {
        return 0.;
    }
    class_hull(class).map_or(36., |t| {
        let hull = t.bounds();
        (hull.mins.z + hull.maxs.z) * 0.5
    })
}
/// EyePosition's height: the model's $eyeposition (SetDefaultEyeOffset), read from the installed
/// models of each class; classic_torso.mdl's is 24 (owned check in ai::zombie).
pub fn eye_height(class: &str) -> f32 {
    match class {
        "npc_zombie_torso" => 24.,
        // CBaseHeadcrab::Spawn: SetViewOffset(Vector(6, 0, 11)).
        "npc_headcrab" | "npc_headcrab_fast" | "npc_headcrab_black" | "npc_headcrab_poison" => {
            crate::ai::headcrab::EYE_HEIGHT
        }
        "npc_crow" | "npc_pigeon" | "npc_seagull" => crate::ai::bird::EYE_HEIGHT,
        "npc_cscanner" => crate::ai::scanner::EYE_HEIGHT,
        "npc_manhack" => crate::ai::manhack::EYE_HEIGHT,
        crate::ai::strider::CLASS => crate::ai::strider::EYE_HEIGHT,
        // Neither has eyes in its model: a bullseye has none.
        "npc_helicopter" | "npc_combinedropship" | "npc_bullseye" => 0.,
        "npc_vortigaunt" => 43.,
        "npc_alyx" | "npc_mossman" => 65.,
        "npc_citizen" | "npc_barney" | "npc_kleiner" | "npc_eli" | "npc_breen" | "npc_gman"
        | "npc_monk" => 70.,
        "npc_metropolice" => 72.,
        "npc_combine_s" | "npc_stalker" => 73.,
        _ => 64.,
    }
}
/// CAI_BaseNPC::BodyTarget's height, where somebody who shoots at an NPC of this class aims:
/// between three quarters of the way to its middle (`share` 0) and its eyes (1).
pub fn aim_height(class: &str, share: f32) -> f32 {
    let low = center_height(class) * 0.75;
    low + (eye_height(class) - low) * share
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hull_table_follows_ai_hull_cpp() {
        assert_eq!(HullType::Tiny.index(), 3);
        assert_eq!(HullType::MediumTall.index(), 9);
        assert_eq!(HullType::Tiny.bounds().maxs, Vec3::new(12., 12., 24.));
        // The non-HL1 wide human hull.
        assert_eq!(HullType::WideHuman.bounds().maxs.x, 15.);
        assert_eq!(
            HullType::from_bounds(HullType::Human.scaled(1.2), 1.2),
            Some(HullType::Human)
        );
        assert_eq!(HullType::from_bounds(HullType::Tiny.bounds(), 1.2), None);
        assert_eq!(class_hull("npc_zombie_torso"), Some(HullType::Tiny));
        // Shots at a person go between his belly and his eyes, at a bullseye to its place.
        assert_eq!(aim_height("npc_citizen", 0.), 27.);
        assert_eq!(aim_height("npc_citizen", 1.), 70.);
        assert_eq!(aim_height("npc_bullseye", 0.3), 0.);
        assert_eq!(class_hull("npc_zombie"), Some(HullType::Human));
        assert_eq!(HullType::named("tiny_hull"), HullType::Tiny);
        assert_eq!(HullType::named("no such hull"), HullType::Human);
    }

    #[test]
    fn standing_eyes_do_not_change_hulls_or_unknown_classes() {
        assert_eq!(eye_height("npc_combine_s"), 73.);
        assert_eq!(eye_height("npc_stalker"), 73.);
        assert_eq!(eye_height("npc_alyx"), 65.);
        assert_eq!(eye_height("npc_custom"), 64.);
        assert_eq!(eye_height("npc_zombie"), 64.);
        assert_eq!(eye_height("npc_zombie_torso"), 24.);
        assert_eq!(center_height("npc_combine_s"), 36.);
    }

    #[test]
    #[ignore = "requires installed models"]
    fn owned_standing_offsets_match_model_headers() {
        let vfs =
            source_assets::vpk::Vfs::mount(&source_assets::install::discover().unwrap()).unwrap();
        let check = |class: &str, path: &str| {
            let eye = source_assets::models::read_eye_position(&vfs, path).unwrap();
            assert_eq!(eye_height(class), eye.z, "{class} using {path}");
        };
        for (class, model) in [
            ("npc_metropolice", "police"),
            ("npc_combine_s", "combine_soldier"),
            ("npc_combine_s", "combine_super_soldier"),
            ("npc_combine_s", "combine_soldier_prisonguard"),
            ("npc_stalker", "stalker"),
            ("npc_vortigaunt", "vortigaunt"),
            ("npc_citizen", "odessa"),
            ("npc_zombie", "zombie/classic"),
        ] {
            check(class, &format!("models/{model}.mdl"));
        }
        for name in [
            "barney", "kleiner", "eli", "breen", "gman", "monk", "alyx", "mossman",
        ] {
            check(&format!("npc_{name}"), &format!("models/{name}.mdl"));
        }
        for group in ["group01", "group02", "group03", "group03m"] {
            for head in crate::citizens::RANDOM_HEADS {
                check("npc_citizen", &format!("models/humans/{group}/{head}"));
            }
        }
    }
}
