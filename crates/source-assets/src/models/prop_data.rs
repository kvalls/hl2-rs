//! A model's prop_data block, resolved through propdata.txt's base chain.

fn section<'a>(
    entries: &'a [crate::keyvalues::Entry],
    name: &str,
) -> Option<&'a crate::keyvalues::Entry> {
    entries.iter().find_map(|e| {
        if e.key.eq_ignore_ascii_case(name) && !e.children().is_empty() {
            Some(e)
        } else if e.key.eq_ignore_ascii_case("BreakableModels") {
            None
        } else {
            section(e.children(), name)
        }
    })
}
fn apply(
    prop_data: &[crate::keyvalues::Entry],
    block: &crate::keyvalues::Entry,
    interactions: &[crate::keyvalues::Entry],
    depth: usize,
    data: &mut modkit_core::PropData,
) {
    if let Some(base) = block
        .get("base")
        .and_then(|b| b.text())
        .filter(|_| depth < 8)
        .and_then(|base| section(prop_data, base))
    {
        // ParsePropFromBase: a base's interactions are inside its own section.
        apply(prop_data, base, base.children(), depth + 1, data);
    }
    apply_interactions(interactions, data);
    apply_values(block, data);
}
/// The model's or base's interaction sections.
fn apply_interactions(interactions: &[crate::keyvalues::Entry], data: &mut modkit_core::PropData) {
    // sPropdataInteractionSections: a key set to exactly this value sets the flag.
    let interaction = |section: &str, key: &str, value: &str| {
        interactions
            .iter()
            .find(|e| e.key.eq_ignore_ascii_case(section))
            .and_then(|e| e.get(key))
            .and_then(|e| e.text())
            .is_some_and(|v| v.trim().eq_ignore_ascii_case(value))
    };
    data.flammable |= interaction("fire_interactions", "flammable", "yes");
    data.explosive_resist |= interaction("fire_interactions", "explosive_resist", "yes");
    data.ignite_halfhealth |= interaction("fire_interactions", "ignite", "halfhealth");
    data.break_explode |= interaction("physgun_interactions", "onbreak", "explode_fire");
    data.spin_z |= interaction("physgun_interactions", "onlaunch", "spin_zaxis");
    data.world_stick |= interaction("physgun_interactions", "onworldimpact", "stick");
    // GetPropDataAngles: UTIL_StringToVector of the key's text.
    if let Some(angles) = interactions
        .iter()
        .find(|e| e.key.eq_ignore_ascii_case("physgun_interactions"))
        .and_then(|e| e.get("preferred_carryangles"))
        .and_then(|e| e.text())
    {
        let mut v = [0f32; 3];
        for (slot, word) in v.iter_mut().zip(angles.split_whitespace()) {
            *slot = word.parse().unwrap_or(0.);
        }
        data.carry_angles = Some(v);
    }
}
/// The block's own keys.
fn apply_values(block: &crate::keyvalues::Entry, data: &mut modkit_core::PropData) {
    let text = |key: &str| {
        block
            .children()
            .iter()
            .find(|e| e.key.eq_ignore_ascii_case(key))
            .and_then(|e| e.text())
            .map(str::trim)
    };
    let number = |key: &str| text(key).and_then(|v| v.parse::<f32>().ok());
    if let Some(v) = number("health") {
        data.health = v;
    }
    if let Some(v) = number("dmg.bullets") {
        data.dmg_bullets = v;
    }
    if let Some(v) = number("dmg.club") {
        data.dmg_club = v;
    }
    if let Some(v) = number("dmg.explosive") {
        data.dmg_explosive = v;
    }
    if let Some(v) = number("explosive_damage") {
        data.explosive_damage = Some(v);
    }
    if let Some(v) = number("explosive_radius") {
        data.explosive_radius = Some(v);
    }
    if let Some(v) = text("damage_table") {
        data.damage_table = (!v.is_empty()).then(|| v.to_string());
    }
    if let Some(v) = text("breakable_model") {
        data.breakable_model = (!v.is_empty()).then(|| v.to_string());
    }
    // GetInt: atoi of the text.
    if let Some(v) = number("breakable_count") {
        data.breakable_count = v as i32;
    }
    if let Some(v) = number("breakable_skin") {
        data.breakable_skin = v as i32;
    }
}

/// CPropData::ParsePropFromKV: the model's prop_data block over its propdata.txt "base"
/// chain (the base is parsed first, then the block's own keys override). None when the
/// model has no prop_data.
pub fn resolve_prop_data(
    prop_data: &[crate::keyvalues::Entry],
    model_keyvalues: &str,
) -> Option<modkit_core::PropData> {
    let entries = crate::keyvalues::parse(model_keyvalues).ok()?;
    // The studio keyvalue text wraps its blocks in "mdlkeyvalue { ... }".
    let block = entries
        .iter()
        .flat_map(|e| std::iter::once(e).chain(e.children()))
        .find(|e| e.key.eq_ignore_ascii_case("prop_data"))?;
    // The model's interaction sections are the prop_data block's siblings.
    let siblings: Vec<crate::keyvalues::Entry> = entries
        .iter()
        .find(|e| e.children().iter().any(|c| std::ptr::eq(c, block)))
        .map_or_else(|| entries.clone(), |parent| parent.children().to_vec());
    let mut data = modkit_core::PropData::default();
    apply(prop_data, block, &siblings, 0, &mut data);
    Some(data)
}

/// What a `func_breakable`'s `propdata` number names (Source SDK `game/server/func_break.cpp`
/// pFGDPropData), from 1.
const BRUSH_SECTIONS: &[&str] = &[
    "Wooden.Tiny",
    "Wooden.Small",
    "Wooden.Medium",
    "Wooden.Large",
    "Wooden.Huge",
    "Metal.Small",
    "Metal.Medium",
    "Metal.Large",
    "Cardboard.Small",
    "Cardboard.Medium",
    "Cardboard.Large",
    "Stone.Small",
    "Stone.Medium",
    "Stone.Large",
    "Stone.Huge",
    "Glass.Small",
    "Plastic.Small",
    "Plastic.Medium",
    "Plastic.Large",
    "Pottery.Small",
    "Pottery.Medium",
    "Pottery.Large",
    "Pottery.Huge",
    "Glass.Window",
];

/// CBreakable's modifiers: func_breakdmg_bullet 0.5, func_breakdmg_club 1.5,
/// func_breakdmg_explosive 1.25 (props.cpp convar defaults); prop data goes over them.
pub const FUNC_BREAKABLE_DAMAGE: modkit_core::PropData = modkit_core::PropData {
    dmg_bullets: 0.5,
    dmg_club: 1.5,
    dmg_explosive: 1.25,
    ..modkit_core::PropData::DEFAULT
};

/// What propdata.txt gives every map: the chunk sets and the breakable brushes' sections.
pub(super) fn record_tables(world: &mut modkit_core::World, prop_data: &[crate::keyvalues::Entry]) {
    world.breakable_chunks = super::breakable_chunks(prop_data);
    for (number, name) in (1..).zip(BRUSH_SECTIONS) {
        if let Some(base) = section(prop_data, name) {
            // Below 0: the section has no health of its own, so the brush keeps its keyvalue.
            let mut data = modkit_core::PropData {
                health: -1.,
                ..FUNC_BREAKABLE_DAMAGE
            };
            apply(prop_data, base, base.children(), 0, &mut data);
            world.brush_prop_data.insert(number, data);
        }
    }
}

/// The prop data of a `func_breakable` or `func_physbox`, if it names any.
pub fn brush_prop_data<'a>(
    world: &'a modkit_core::World,
    entity: &modkit_core::Entity,
) -> Option<&'a modkit_core::PropData> {
    let number = entity.get("propdata")?.trim().parse().ok()?;
    world.brush_prop_data.get(&number)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A numbered section goes over its base, and both over the brushes' own modifiers.
    #[test]
    fn brushes_take_the_numbered_prop_data() {
        let text = r#""PropData.txt" { "Wooden" { "health" "5" "dmg.club" "2" }
            "Wooden.Medium" { "base" "Wooden" "health" "20" }
            "Metal.Small" { "health" "0" } "Metal.Large" { "dmg.club" "1" } }"#;
        let mut world = modkit_core::World::default();
        record_tables(&mut world, &crate::keyvalues::parse(text).unwrap());
        let brush = |number: &str| modkit_core::Entity {
            properties: vec![("propdata".into(), number.into())],
        };
        let medium = brush_prop_data(&world, &brush("3")).unwrap();
        assert_eq!((medium.health, medium.dmg_club), (20., 2.));
        assert_eq!(medium.dmg_bullets, 0.5);
        // No health for damage to take, and none of its own.
        assert_eq!(brush_prop_data(&world, &brush("6")).unwrap().health, 0.);
        assert!(brush_prop_data(&world, &brush("8")).unwrap().health < 0.);
        assert!(brush_prop_data(&world, &brush("0")).is_none());
    }

    #[test]
    #[ignore = "requires an owned Half-Life 2 installation"]
    fn the_installed_file_has_every_brush_section() {
        let root = crate::install::discover().unwrap();
        let vfs = crate::vpk::Vfs::mount(&root).unwrap();
        let data = vfs.read("scripts/propdata.txt").unwrap().unwrap();
        let parsed = crate::keyvalues::parse(&String::from_utf8_lossy(&data)).unwrap();
        let mut world = modkit_core::World::default();
        record_tables(&mut world, &parsed);
        assert_eq!(world.brush_prop_data.len(), BRUSH_SECTIONS.len());
        for (number, data) in &world.brush_prop_data {
            println!("{number}: {} health, {data:?}", data.health);
        }
    }
}
