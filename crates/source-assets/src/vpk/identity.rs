//! Which archived file a name resolves to, without reading it.
use super::{normalize, Layer, Vfs};
use anyhow::Result;
use std::path::PathBuf;

/// One file of one installed archive, with the checksum its directory records: two equal ones
/// hold the same bytes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ArchivedFile {
    directory: PathBuf,
    archive: u16,
    offset: u32,
    size: u32,
    crc: u32,
}

impl Vfs {
    /// The archived file [`Vfs::read`] would return for `name`. `None` when there is none, or
    /// when a map's own file or a loose one comes first: only their bytes tell those apart.
    pub fn archived(&self, name: &str) -> Result<Option<ArchivedFile>> {
        let name = normalize(name)?;
        if self.embedded.contains_key(&name) {
            return Ok(None);
        }
        for layer in &self.layers {
            match layer {
                Layer::Dir(folder) if folder.join(&name).is_file() => return Ok(None),
                Layer::Dir(_) => {}
                Layer::Pak(vpk) => {
                    if let Some(entry) = vpk.entries.get(&name) {
                        return Ok(Some(ArchivedFile {
                            directory: vpk.path.clone(),
                            archive: entry.archive,
                            offset: entry.offset,
                            size: entry.size,
                            crc: entry.crc,
                        }));
                    }
                }
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vpk::{Entry, Vpk};

    fn pak(name: &str, crc: u32) -> Layer {
        let entry = Entry {
            crc,
            archive: 0,
            offset: 8,
            size: 4,
            preload: Vec::new(),
        };
        Layer::Pak(Vpk {
            path: name.into(),
            version: 2,
            entries: [("sound/a.wav".to_owned(), entry)].into(),
            data_start: 0,
            archives: Default::default(),
        })
    }

    #[test]
    fn a_name_resolves_to_the_first_archive_unless_the_map_brings_its_own() {
        let mut vfs = Vfs {
            layers: vec![pak("ep2_dir.vpk", 1), pak("hl2_dir.vpk", 2)],
            ..Default::default()
        };
        let found = vfs.archived("Sound\\A.wav").unwrap().unwrap();
        assert_eq!(
            (found.crc, found.directory.to_str()),
            (1, Some("ep2_dir.vpk"))
        );
        vfs.layers.remove(0);
        assert_ne!(vfs.archived("sound/a.wav").unwrap().unwrap(), found);
        assert!(vfs.archived("sound/none.wav").unwrap().is_none());
        vfs.embedded.insert("sound/a.wav".into(), b"own".to_vec());
        assert!(vfs.archived("sound/a.wav").unwrap().is_none());
    }
}
