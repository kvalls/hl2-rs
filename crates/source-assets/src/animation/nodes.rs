//! The nodes of a model's transition graph: `studiohdr_t` names them (numlocalnodes @248,
//! localnodenameindex @256), every `mstudioseqdesc_t` says on which it begins (localentrynode
//! @112) and ends (localexitnode @116), counted from 1.

use super::{offset, string};
use crate::i32le;
use anyhow::{Context, Result};
use modkit_core::animation::Rig;
use std::collections::BTreeSet;

/// The nodes the sequence at `at` begins and ends on, by the model's own numbers.
fn local(data: &[u8], at: usize) -> Result<(usize, usize)> {
    let node = |field| Ok::<_, anyhow::Error>(usize::try_from(i32le(data, field)?).unwrap_or(0));
    Ok((node(at + 112)?, node(at + 116)?))
}

/// The same by the numbers of `rig`.
pub(super) fn of(data: &[u8], at: usize, rig: &mut Rig) -> Result<(u16, u16)> {
    let count = offset(data, 248)?;
    let mut shared = |node: usize| {
        if node == 0 || node > count {
            return Ok(0);
        }
        let names = offset(data, 256)?;
        let name = string(data, offset(data, names + (node - 1) * 4)?).context("node name")?;
        Ok::<_, anyhow::Error>(rig.node(&name))
    };
    let (begins, ends) = local(data, at)?;
    Ok((shared(begins)?, shared(ends)?))
}

/// Adds the sequences that lead from a node one of the `selected` ends on to a node another one
/// begins on: an NPC changes its pose through them.
pub(super) fn add_links(
    data: &[u8],
    (sequences, base): (usize, usize),
    selected: &mut BTreeSet<usize>,
) -> Result<()> {
    let nodes = (0..sequences).map(|id| local(data, base + id * 212));
    let nodes = nodes.collect::<Result<Vec<_>>>()?;
    let begins: BTreeSet<_> = selected.iter().map(|&id| nodes[id].0).collect();
    let ends: BTreeSet<_> = selected.iter().map(|&id| nodes[id].1).collect();
    let links = nodes.iter().enumerate().filter(|(_, &(from, to))| {
        from != to && from != 0 && to != 0 && ends.contains(&from) && begins.contains(&to)
    });
    selected.extend(links.map(|(id, _)| id));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vpk::Vfs;

    /// Four sequences on two named nodes, or on none.
    fn model() -> Vec<u8> {
        let mut data = vec![0; 300 + 4 * 212];
        let mut put =
            |at: usize, value: i32| data[at..at + 4].copy_from_slice(&value.to_le_bytes());
        put(248, 2);
        put(256, 260);
        put(260, 268);
        put(264, 277);
        for (id, nodes) in [(1, 1), (2, 2), (1, 2), (0, 0)].into_iter().enumerate() {
            put(300 + id * 212 + 112, nodes.0);
            put(300 + id * 212 + 116, nodes.1);
        }
        data[268..277].copy_from_slice(b"standing\0");
        data[277..286].copy_from_slice(b"shooting\0");
        data
    }

    #[test]
    fn what_links_two_wanted_sequences_is_loaded_with_them() {
        let data = model();
        let with_links = |wanted: &[usize]| {
            let mut selected = wanted.iter().copied().collect();
            add_links(&data, (4, 300), &mut selected).unwrap();
            selected.into_iter().collect::<Vec<_>>()
        };
        assert_eq!(with_links(&[0, 1]), [0, 1, 2]);
        assert_eq!(with_links(&[0, 3]), [0, 3]);
        assert_eq!(with_links(&[1]), [1]);
    }

    #[test]
    fn nodes_of_the_same_name_are_one() {
        let mut rig = Rig::default();
        assert_eq!(rig.node("Shooting"), 1);
        let of = |id: usize, rig: &mut Rig| of(&model(), 300 + id * 212, rig).unwrap();
        assert_eq!(of(2, &mut rig), (2, 1));
        assert_eq!(of(3, &mut rig), (0, 0));
        assert_eq!(rig.nodes, ["Shooting", "standing"]);
    }

    #[test]
    #[ignore = "requires owned HL2 installation"]
    fn owned_police_and_citizens_raise_their_guns_before_they_aim() {
        let vfs = Vfs::mount(&crate::install::discover().unwrap()).unwrap();
        for (model, standing, aiming, link) in [
            (
                "models/police.mdl",
                "run_hold_pistol",
                "pistolangryidle2",
                "standtoshootpistol",
            ),
            (
                "models/police.mdl",
                "pistolangryidle2",
                "pistolidle1",
                "shoottostandpistol",
            ),
            (
                "models/humans/group03/male_07.mdl",
                "idle_angry_smg1",
                "shoot_smg1",
                "idleangrytoshoot",
            ),
        ] {
            let wanted = [standing, aiming].map(str::to_owned).into();
            let rig = super::super::load(&vfs, model, &wanted).unwrap();
            assert_eq!(rig.transition(standing, aiming), Some(link), "{model}");
            assert!(rig.clips.contains_key(link), "{model}");
        }
    }
}
