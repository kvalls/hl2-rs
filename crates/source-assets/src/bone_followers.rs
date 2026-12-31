//! The collision of animated props, bone by bone (SDK props.cpp CDynamicProp::CreateBoneFollowers):
//! gates, elevator doors and guns whose solids move with their animation.

use crate::keyvalues::Entry;
use crate::models::studio_keyvalues;
use crate::vpk::Vfs;
use anyhow::{Context, Result};
use modkit_core::{ConvexPiece, World};
use std::collections::BTreeSet;

/// A model can be shared by an animated prop and an independent rigid body.
pub fn supports_class(class: &str) -> bool {
    class.starts_with("prop_dynamic") || class == "npc_furniture"
}

/// Fills `World::bone_followers` for the solid prop_dynamics of a map whose models are loaded, and
/// for its npc_furniture.
pub fn resolve(world: &mut World, vfs: &Vfs) {
    let props = world.model_instances.iter();
    let animated = props.filter(|i| i.solid && supports_class(&i.kind));
    let models: BTreeSet<(String, String)> =
        animated.map(|i| (i.asset_key(), i.model.clone())).collect();
    for (key, model) in models {
        let Some(rig) = world.rigs.get(&key) else {
            continue;
        };
        let bones: Vec<&str> = rig.bones.iter().map(|b| b.name.as_str()).collect();
        match read(vfs, &model, &bones) {
            Ok(followers) if followers.is_empty() => {}
            Ok(followers) => {
                world.bone_followers.insert(key, followers);
            }
            Err(e) => (world.warnings).push(format!("bone followers of {model}: {e:#}")),
        }
    }
}

/// The bones that carry a solid, each with the solid's pieces in the bone's space: those the
/// model's `bone_followers` lists, else all when there is more than one solid.
fn read(vfs: &Vfs, model: &str, bones: &[&str]) -> Result<Vec<(usize, Vec<ConvexPiece>)>> {
    let Some(phy) = vfs.read(&format!("{}.phy", model.trim_end_matches(".mdl")))? else {
        return Ok(Vec::new());
    };
    let mdl = vfs.read(model)?.context("model missing")?;
    let listed = studio_keyvalues(&mdl)?.map_or_else(Vec::new, |text| listed(&text));
    let names = solid_names(&crate::phy::read_keyvalues(&phy)?);
    if listed.is_empty() && names.len() < 2 {
        return Ok(Vec::new());
    }
    let solids = crate::phy::read_solids(&phy, crate::phy::studio_checksum(&mdl)?)?;
    let mut followers = Vec::new();
    for (name, solid) in names.iter().zip(solids) {
        if !listed.is_empty() && !listed.iter().any(|l| l.eq_ignore_ascii_case(name)) {
            continue;
        }
        let bone = bones.iter().position(|b| b.eq_ignore_ascii_case(name));
        followers.push((
            bone.with_context(|| format!("no bone {name}"))?,
            solid.pieces,
        ));
    }
    Ok(followers)
}

/// The bone names of a model's `bone_followers` block.
fn listed(text: &str) -> Vec<String> {
    let entries = crate::keyvalues::parse(text).unwrap_or_default();
    let mut blocks = (entries.iter()).flat_map(|e| std::iter::once(e).chain(e.children()));
    let block = blocks.find(|e| e.key.eq_ignore_ascii_case("bone_followers"));
    let bones = block.map_or(&[][..], Entry::children).iter();
    bones.filter_map(|b| b.text().map(str::to_owned)).collect()
}

/// The solids' names in the order of their index, which is the order they are stored in.
fn solid_names(entries: &[Entry]) -> Vec<String> {
    let mut names: Vec<(usize, String)> = entries
        .iter()
        .filter(|e| e.key.eq_ignore_ascii_case("solid"))
        .filter_map(|solid| {
            let text = |key: &str| solid.get(key).and_then(Entry::text);
            Some((
                text("index")?.trim().parse().ok()?,
                text("name")?.to_owned(),
            ))
        })
        .collect();
    names.sort();
    names.into_iter().map(|(_, name)| name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_lists_the_bones_that_carry_its_solids() {
        let text = "mdlkeyvalue\n{\nbone_followers {\n\"bone\" \"cube4\" \"bone\" \"cube5\"  }\n}";
        assert_eq!(listed(text), ["cube4", "cube5"]);
        assert!(listed("mdlkeyvalue { prop_data { base Metal } }").is_empty());
    }

    #[test]
    fn solids_are_named_in_the_order_they_are_stored() {
        let text = "solid { index 1 name cube4 } solid { index 0 name cube5 } editparams { }";
        let entries = crate::keyvalues::parse(text).unwrap();
        assert_eq!(solid_names(&entries), ["cube5", "cube4"]);
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_elevator_door_has_two_leaves_on_their_bones() {
        let vfs = Vfs::mount(&crate::install::discover().unwrap()).unwrap();
        let model = "models/props_lab/elevatordoor.mdl";
        let rig = crate::animation::load(&vfs, model, &["open".to_owned()].into()).unwrap();
        let bones: Vec<&str> = rig.bones.iter().map(|b| b.name.as_str()).collect();
        let followers = read(&vfs, model, &bones).unwrap();
        let names: Vec<&str> = followers.iter().map(|(bone, _)| bones[*bone]).collect();
        assert_eq!(names, ["cube5", "cube4"]);
        assert!(followers.iter().all(|(_, pieces)| !pieces.is_empty()));
    }
}
