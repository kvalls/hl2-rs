//! Off-thread `exec` script reading: contributed script folders first (none in retail), then the
//! mounted VFS.

use hl2_ui::console::ExecRead;
use source_assets::keyvalues::decode_text;
use source_assets::vpk::Vfs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

/// Scripts over 1 MiB are refused (matching retail's 1 MB limit).
pub(crate) const MAX_EXEC_BYTES: u64 = 1024 * 1024;

pub(crate) struct PendingExec {
    cell: Arc<OnceLock<ExecRead>>,
}

impl PendingExec {
    pub(crate) fn try_take(&mut self) -> Option<ExecRead> {
        self.cell.get().cloned()
    }
}

pub(crate) fn start(path: String, folders: Vec<PathBuf>, vfs: Option<Arc<Vfs>>) -> PendingExec {
    let cell = Arc::new(OnceLock::new());
    let out = cell.clone();
    if let Err(err) = crate::priority::spawn_background("exec-read", move || {
        let _ = out.set(read_script(&folders, &path, vfs.as_deref()));
    }) {
        let _ = cell.set(ExecRead::Error(err.to_string()));
    }
    PendingExec { cell }
}

fn decode(bytes: &[u8]) -> ExecRead {
    match decode_text(bytes) {
        Ok(text) => ExecRead::Ok(text),
        Err(err) => ExecRead::Error(err.to_string()),
    }
}

fn read_script(folders: &[PathBuf], path: &str, vfs: Option<&Vfs>) -> ExecRead {
    for folder in folders {
        if let Some(read) = read_local(&folder.join(path)) {
            return read;
        }
    }
    if let Some(vfs) = vfs {
        match vfs.read_prefix(path, MAX_EXEC_BYTES as usize + 1) {
            Ok(Some(bytes)) => {
                if bytes.len() as u64 > MAX_EXEC_BYTES {
                    return ExecRead::TooLarge;
                }
                return decode(&bytes);
            }
            Ok(None) => {}
            Err(err) => return ExecRead::Error(err.to_string()),
        }
    }
    ExecRead::Missing
}

/// A script file outside the VFS; `None` when it is absent.
fn read_local(local: &Path) -> Option<ExecRead> {
    match std::fs::metadata(local) {
        Ok(meta) if meta.is_file() => {
            if meta.len() > MAX_EXEC_BYTES {
                return Some(ExecRead::TooLarge);
            }
            // Bounded: the file may have grown since its size was read.
            let mut bytes = Vec::new();
            let read = std::fs::File::open(local).and_then(|file| {
                use std::io::Read;
                file.take(MAX_EXEC_BYTES + 1).read_to_end(&mut bytes)
            });
            Some(match read {
                Ok(_) if bytes.len() as u64 > MAX_EXEC_BYTES => ExecRead::TooLarge,
                Ok(_) => decode(&bytes),
                Err(err) => ExecRead::Error(err.to_string()),
            })
        }
        Ok(_) => None,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => Some(ExecRead::Error(err.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_contributed_folders_first_then_vfs_missing_and_size_limit() {
        let root = std::env::temp_dir().join(format!(
            "hl2rs-exec-script-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let cwd = root.join("cwd");
        let game = root.join("game");
        std::fs::create_dir_all(cwd.join("cfg")).unwrap();
        std::fs::create_dir_all(game.join("hl2/cfg")).unwrap();
        std::fs::write(game.join("hl2/cfg/shared.cfg"), "echo vfs\n").unwrap();
        std::fs::write(game.join("hl2/cfg/only_vfs.cfg"), "echo only_vfs\n").unwrap();
        std::fs::write(cwd.join("cfg/shared.cfg"), "echo local\n").unwrap();
        std::fs::write(
            cwd.join("cfg/too_big.cfg"),
            vec![b'a'; (MAX_EXEC_BYTES as usize) + 1],
        )
        .unwrap();

        let vfs = Vfs::mount(&game).unwrap();
        assert_eq!(
            read_script(std::slice::from_ref(&cwd), "cfg/shared.cfg", Some(&vfs)),
            ExecRead::Ok("echo local\n".into())
        );
        assert_eq!(
            read_script(std::slice::from_ref(&cwd), "cfg/only_vfs.cfg", Some(&vfs)),
            ExecRead::Ok("echo only_vfs\n".into())
        );
        assert_eq!(
            read_script(std::slice::from_ref(&cwd), "cfg/absent.cfg", Some(&vfs)),
            ExecRead::Missing
        );
        assert_eq!(
            read_script(std::slice::from_ref(&cwd), "cfg/too_big.cfg", Some(&vfs)),
            ExecRead::TooLarge
        );

        assert_eq!(
            read_script(&[], "cfg/shared.cfg", Some(&vfs)),
            ExecRead::Ok("echo vfs\n".into()),
            "without contributed folders only the game's files are read, like retail"
        );

        let _ = std::fs::remove_dir_all(root);
    }
}
