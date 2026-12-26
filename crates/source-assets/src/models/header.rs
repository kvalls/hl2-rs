//! What the studio header of a model says about looks and shots that meet it.
use crate::{i32le, vec3};
use anyhow::Result;
use modkit_core::model_sight::ModelSight;

const CONTENTS_SOLID: i32 = 1;
const CONTENTS_GRATE: i32 = 8;

/// Props hide what is behind them when no side is 30 units or less and one is more than 40
/// (CBaseProp::CalculateBlockLOS); prop_data's "blocklos" overrides it (doors have it).
pub(super) fn sight(mdl: &[u8], keyvalues: Option<&str>) -> Result<ModelSight> {
    let contents = i32le(mdl, 332)?;
    let size = vec3(mdl, 116)? - vec3(mdl, 104)?;
    let covers = (keyvalues.and_then(blocklos))
        .unwrap_or(size.min_element() > 30. && size.max_element() > 40.);
    Ok(ModelSight {
        grate: contents & CONTENTS_GRATE != 0 && contents & CONTENTS_SOLID == 0,
        looked_past: !covers,
    })
}

fn blocklos(keyvalues: &str) -> Option<bool> {
    let entries = crate::keyvalues::parse(keyvalues).ok()?;
    let block = (entries.iter())
        .flat_map(|e| std::iter::once(e).chain(e.children()))
        .find(|e| e.key.eq_ignore_ascii_case("prop_data"))?;
    let value = (block.children().iter()).find(|e| e.key.eq_ignore_ascii_case("blocklos"))?;
    let value: f32 = value.text()?.trim().parse().ok()?;
    Some(value != 0.)
}

#[cfg(test)]
mod tests {
    use super::super::studio_keyvalues;
    use super::*;
    use crate::vpk::Vfs;
    use glam::Vec3;

    fn of(mdl: &[u8]) -> ModelSight {
        let text = studio_keyvalues(mdl).ok().flatten();
        sight(mdl, text.as_deref()).unwrap()
    }

    /// A studio header with these contents, bounds and keyvalue text (synthetic).
    fn header(contents: i32, half: Vec3, text: &str) -> Vec<u8> {
        let mut mdl = vec![0; 408];
        mdl[..4].copy_from_slice(b"IDST");
        mdl[4..8].copy_from_slice(&48_i32.to_le_bytes());
        for (at, v) in [(104, -half), (116, half)] {
            for (i, n) in v.to_array().into_iter().enumerate() {
                mdl[at + i * 4..at + i * 4 + 4].copy_from_slice(&n.to_le_bytes());
            }
        }
        mdl[312..316].copy_from_slice(&408_i32.to_le_bytes());
        mdl[316..320].copy_from_slice(&(text.len() as i32).to_le_bytes());
        mdl[332..336].copy_from_slice(&contents.to_le_bytes());
        mdl.extend(text.bytes());
        mdl
    }

    #[test]
    fn thin_and_small_props_and_grates_are_looked_past() {
        let passed = |contents, half: [f32; 3], text| {
            let seen = of(&header(contents, half.into(), text));
            (seen.grate, seen.looked_past)
        };
        // A board, a barrel, a crate of 40 units, a wardrobe.
        assert_eq!(passed(1, [1., 4., 32.], ""), (false, true));
        assert_eq!(passed(1, [13., 13., 22.5], ""), (false, true));
        assert_eq!(passed(1, [20., 20., 20.], ""), (false, true));
        assert_eq!(passed(1, [16., 24., 40.], ""), (false, false));
        assert!(passed(8, [13., 65., 76.], "").0);
        let door = "mdlkeyvalue { prop_data { \"blocklos\" \"1\" } }";
        assert_eq!(passed(1, [2., 24., 54.], door), (false, false));
    }

    #[test]
    #[ignore = "requires an installed owned HL2 copy"]
    fn installed_doors_hide_and_fences_do_not() {
        let vfs = Vfs::mount(&crate::install::discover().unwrap()).unwrap();
        let seen = |model: &str| of(&vfs.read(model).unwrap().unwrap());
        assert!(!seen("models/props_c17/door01_left.mdl").looked_past);
        assert!(seen("models/props_wasteland/exterior_fence002e.mdl").grate);
        assert!(seen("models/props_debris/wood_board04a.mdl").looked_past);
        assert!(!seen("models/props_debris/wood_board04a.mdl").grate);
    }
}
