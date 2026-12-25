//! What a vehicle's model says about getting in and out (`CBaseServerVehicle::ParseEntryExitAnims`):
//! the animations named in its key values, and the boxes the player has to stand in.

use crate::{bytes, i32le, keyvalues, vec3};
use anyhow::{bail, Result};
use glam::Vec3;
use modkit_core::animation::Hitbox;

/// The airboat's sequences that code plays.
pub const AIRBOAT_SEQUENCES: &[&str] = &[
    "idle",
    "propeller_spin1",
    "enter1",
    "enter2",
    "enter3",
    "enter4",
    "enter5",
    "enter6",
    "enter7",
    "enter8",
    "exit1",
    "exit2",
    "exit3",
    "exit4",
    "exit5",
    "exit6",
    "exit7",
    "exit8",
    "exit9",
    "exit10",
];

#[derive(Clone, Debug, Default)]
pub struct VehicleModel {
    /// `vehicle_entry`: an animation, and the group of the boxes it is for.
    pub entries: Vec<(String, i32)>,
    /// `vehicle_exit`: an animation, and whether it is for a vehicle the right way up.
    pub exits: Vec<(String, bool)>,
    /// The hitbox set `entryboxes`.
    pub boxes: Vec<Hitbox>,
}

impl VehicleModel {
    pub fn read(mdl: &[u8]) -> Result<Self> {
        let text = crate::models::studio_keyvalues(mdl)?.unwrap_or_default();
        Ok(Self {
            boxes: hitbox_set(mdl, "entryboxes")?,
            ..Self::animations(&text)?
        })
    }

    /// The text starts with the bare name of its only block, `mdlkeyvalue`.
    fn animations(text: &str) -> Result<Self> {
        let blocks = keyvalues::parse(text)?;
        let list = |name: &str| {
            let found = blocks.iter().find_map(|block| block.get(name));
            let entries = found.map(|entry| entry.children()).unwrap_or_default();
            let pairs = entries
                .iter()
                .filter_map(|e| Some((e.key.clone(), e.text()?)));
            pairs.collect::<Vec<_>>()
        };
        let group = |text: &str| text.trim().parse().unwrap_or(0);
        Ok(Self {
            entries: (list("vehicle_entry").into_iter())
                .map(|(name, text)| (name, group(text)))
                .collect(),
            exits: (list("vehicle_exit").into_iter())
                .map(|(name, text)| (name, !text.starts_with("upsidedown")))
                .collect(),
            boxes: Vec::new(),
        })
    }

    /// The entry animation of the box a point is in. `to_bone` brings the point into the space
    /// of a bone. A model without entry animations can be entered from everywhere.
    pub fn entry_at(&self, to_bone: impl Fn(usize) -> Option<Vec3>) -> Entry<'_> {
        if self.entries.is_empty() {
            return Entry::Anywhere;
        }
        let inside = |hitbox: &&Hitbox| {
            to_bone(hitbox.bone).is_some_and(|point| {
                point.cmpge(hitbox.mins).all() && point.cmple(hitbox.maxs).all()
            })
        };
        let name = self.boxes.iter().filter(inside).find_map(|hitbox| {
            let of_group = |(_, group): &&(String, i32)| *group == hitbox.group;
            self.entries.iter().find(of_group)
        });
        name.map_or(Entry::Outside, |(name, _)| Entry::Animation(name))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry<'a> {
    Anywhere,
    Animation(&'a str),
    Outside,
}

/// A hitbox set by name: sets are 12 bytes (name, count, first box), boxes 68 (bone, group,
/// mins, maxs), and offsets count from the set.
fn hitbox_set(mdl: &[u8], name: &str) -> Result<Vec<Hitbox>> {
    let at = |offset: usize| Ok::<usize, anyhow::Error>(usize::try_from(i32le(mdl, offset)?)?);
    let (sets, table, bones) = (at(172)?, at(176)?, at(156)?);
    for set in (0..sets.min(64)).map(|i| table + i * 12) {
        let title = set + at(set)?;
        if bytes(mdl, title, name.len() + 1)? != [name.as_bytes(), b"\0"].concat() {
            continue;
        }
        let (count, first) = (at(set + 4)?, set + at(set + 8)?);
        if count > 512 {
            bail!("hitbox set {name} has {count} boxes");
        }
        let hitbox = |at: usize| {
            let bone = usize::try_from(i32le(mdl, at)?)?;
            if bone >= bones {
                bail!("hitbox bone outside skeleton");
            }
            Ok(Hitbox {
                bone,
                group: i32le(mdl, at + 4)?,
                mins: vec3(mdl, at + 8)?,
                maxs: vec3(mdl, at + 20)?,
            })
        };
        return (0..count).map(|i| hitbox(first + i * 68)).collect();
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> VehicleModel {
        let text = r#"mdlkeyvalue
        {
            vehicle_entry { "in_left" "0" "in_right" "1" }
            vehicle_exit { "out_left" "upright" "out_low" "upsidedown" }
        }"#;
        let at = |x: f32, group| Hitbox {
            bone: 0,
            group,
            mins: Vec3::new(x, 0., 0.),
            maxs: Vec3::new(x + 10., 10., 10.),
        };
        VehicleModel {
            boxes: vec![at(-10., 0), at(5., 1), at(40., 7)],
            ..VehicleModel::animations(text).unwrap()
        }
    }

    #[test]
    fn the_key_values_name_the_ways_in_and_out() {
        let model = model();
        assert_eq!(
            model.entries,
            [("in_left".to_owned(), 0), ("in_right".to_owned(), 1)]
        );
        assert_eq!(
            model.exits,
            [("out_left".to_owned(), true), ("out_low".to_owned(), false)]
        );
    }

    #[test]
    fn the_box_a_point_is_in_gives_its_entry() {
        let model = model();
        let entry = |x: f32| model.entry_at(|_| Some(Vec3::new(x, 5., 5.)));
        assert_eq!(entry(-5.), Entry::Animation("in_left"));
        assert_eq!(entry(8.), Entry::Animation("in_right"));
        assert_eq!(entry(30.), Entry::Outside);
        assert_eq!(entry(45.), Entry::Outside, "a box without an animation");
        let open = VehicleModel::default();
        assert_eq!(open.entry_at(|_| None), Entry::Anywhere);
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn owned_airboat_has_eight_entries_and_their_boxes() {
        let game = crate::install::discover().unwrap();
        let vfs = crate::vpk::Vfs::mount(&game).unwrap();
        let mdl = vfs.read("models/airboat.mdl").unwrap().unwrap();
        let model = VehicleModel::read(&mdl).unwrap();
        assert_eq!((model.entries.len(), model.boxes.len()), (8, 8));
        assert_eq!(model.exits.len(), 11);
        assert_eq!(model.exits.iter().filter(|(_, up)| *up).count(), 7);
    }
}
