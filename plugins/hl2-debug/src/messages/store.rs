//! The message folders: `NNNN` in one folder, numbered on from the highest there. Clean-up takes
//! only folders this module made, and in them only the files it writes.
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Messages kept; older ones are removed.
pub const KEPT: usize = 50;
/// The file that marks a folder as a message's.
const MARKER: &str = ".hl2rs-message";
/// Ends the name of a file that is being written.
const PART: &str = ".part";
pub const SUMMARY: &str = "summary.json";
pub const VIEW: &str = "view.png";
pub const UI_VIEW: &str = "ui.png";
pub const GEOMETRY: &str = "geometry.json";
pub const NPCS: &str = "npcs.json";
pub const UI: &str = "ui.json";
pub const ENTITIES: &str = "entities.json";
const FILES: [&str; 7] = [SUMMARY, VIEW, UI_VIEW, GEOMETRY, NPCS, UI, ENTITIES];

/// The folder of one message.
#[derive(Debug)]
pub struct Folder {
    pub number: u32,
    pub path: PathBuf,
}

impl Folder {
    /// Makes the next folder in `root`.
    pub fn claim(root: &Path) -> io::Result<Self> {
        let mut number = numbered(root)?.last().map_or(0, |f| f.0);
        loop {
            number = number
                .checked_add(1)
                .ok_or_else(|| io::Error::other("no message number left"))?;
            let path = root.join(format!("{number:04}"));
            match private_directory(&path) {
                // Another game took it.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
                Ok(()) => {
                    let folder = Self { number, path };
                    folder.write(MARKER, b"")?;
                    return Ok(folder);
                }
            }
        }
    }

    /// Writes one of [`FILES`]; it is whole as soon as it has its name.
    pub fn write(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        let part = self.path.join(format!("{name}{PART}"));
        let mut options = OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.write(true).create_new(true).open(&part)?;
        file.write_all(bytes)?;
        drop(file);
        fs::rename(&part, self.path.join(name))
    }
}

/// Removes all but the newest [`KEPT`] messages.
pub fn clean_up(root: &Path) -> io::Result<()> {
    let ours = numbered(root)?
        .into_iter()
        .filter(|(_, path)| is_file(&path.join(MARKER)))
        .collect::<Vec<_>>();
    let old = ours.len().saturating_sub(KEPT);
    for (_, path) in &ours[..old] {
        remove(path)?;
    }
    Ok(())
}

/// Removes a message's files, and its folder unless something else is in it.
fn remove(path: &Path) -> io::Result<()> {
    for name in FILES {
        for name in [name.to_owned(), format!("{name}{PART}")] {
            match fs::remove_file(path.join(name)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
    }
    let others = fs::read_dir(path)?
        .filter_map(Result::ok)
        .any(|entry| entry.file_name() != MARKER);
    if others {
        return Ok(());
    }
    fs::remove_file(path.join(MARKER))?;
    fs::remove_dir(path)
}

/// The numbered folders in `root`, lowest first. A link to a folder is not one.
fn numbered(root: &Path) -> io::Result<Vec<(u32, PathBuf)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|n| n.len() >= 4) else {
            continue;
        };
        if name.bytes().all(|b| b.is_ascii_digit())
            && let Ok(number) = name.parse()
            && entry.file_type()?.is_dir()
        {
            found.push((number, entry.path()));
        }
    }
    found.sort();
    Ok(found)
}

fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file())
}

/// Makes a folder only this user can open.
pub(crate) fn private_directory(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(false).create(path)
}

/// Makes such a folder, or accepts the one that is there.
#[cfg(feature = "bevy")]
pub(crate) fn ensure_private_directory(path: &Path) -> io::Result<()> {
    match private_directory(path) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            let metadata = fs::symlink_metadata(path)?;
            #[cfg(unix)]
            use std::os::unix::fs::PermissionsExt;
            #[cfg(unix)]
            if metadata.permissions().mode() & 0o077 != 0 {
                return Err(io::Error::other("session directory must be private"));
            }
            if !metadata.is_dir() {
                return Err(io::Error::other("invalid session directory"));
            }
            Ok(())
        }
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);
    impl Temp {
        fn new(name: &str) -> Self {
            let name = format!("hl2-debug-messages-{name}-{}", std::process::id());
            let path = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&path);
            private_directory(&path).unwrap();
            Self(path)
        }
        fn names(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.0).unwrap();
            let mut names: Vec<String> = entries
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn numbers_go_on_from_the_highest_folder() {
        let temp = Temp::new("numbers");
        let first = Folder::claim(&temp.0).unwrap();
        assert_eq!((first.number, first.path.ends_with("0001")), (1, true));
        fs::create_dir(temp.0.join("0041")).unwrap();
        fs::create_dir(temp.0.join("notes")).unwrap();
        fs::write(temp.0.join("0099"), "a file").unwrap();
        assert_eq!(Folder::claim(&temp.0).unwrap().number, 42);
        first.write(SUMMARY, b"{}").unwrap();
        assert_eq!(fs::read(first.path.join(SUMMARY)).unwrap(), b"{}");
        assert!(!first.path.join("summary.json.part").exists());
    }

    #[test]
    fn clean_up_removes_only_old_messages() {
        let temp = Temp::new("clean-up");
        // Not a message: numbered like one, but without the marker.
        fs::create_dir(temp.0.join("0001")).unwrap();
        fs::write(temp.0.join("0001").join(SUMMARY), "mine").unwrap();
        fs::create_dir(temp.0.join("keep")).unwrap();
        for _ in 0..KEPT + 3 {
            let folder = Folder::claim(&temp.0).unwrap();
            folder.write(SUMMARY, b"{}").unwrap();
            folder.write(VIEW, b"png").unwrap();
        }
        // Someone put a file of theirs into an old message.
        fs::write(temp.0.join("0002").join("notes.txt"), "mine").unwrap();
        clean_up(&temp.0).unwrap();
        let names = temp.names();
        assert!(!names.contains(&"0003".to_owned()) && !names.contains(&"0004".to_owned()));
        assert!(names.contains(&"0005".to_owned()) && names.contains(&"keep".to_owned()));
        assert_eq!(
            fs::read(temp.0.join("0001").join(SUMMARY)).unwrap(),
            b"mine"
        );
        assert!(temp.0.join("0002").join("notes.txt").exists());
        assert!(!temp.0.join("0002").join(VIEW).exists());
        assert_eq!(names.len(), KEPT + 3);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_never_followed() {
        let temp = Temp::new("links");
        let elsewhere = Temp::new("elsewhere");
        fs::write(elsewhere.0.join(MARKER), "").unwrap();
        fs::write(elsewhere.0.join(SUMMARY), "mine").unwrap();
        std::os::unix::fs::symlink(&elsewhere.0, temp.0.join("0001")).unwrap();
        for _ in 0..=KEPT {
            Folder::claim(&temp.0).unwrap();
        }
        clean_up(&temp.0).unwrap();
        assert!(elsewhere.0.join(SUMMARY).exists());
        assert!(temp.names().contains(&"0001".to_owned()));
    }
}
