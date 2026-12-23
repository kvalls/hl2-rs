//! The agent's process. It leads its own process group, so that ending it ends what it
//! started; dropping it does that.
use crate::prompt::launch::Launch;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;

/// The most kept of what it prints.
const PRINT_LIMIT: u64 = 4 * 1024 * 1024;

pub(super) struct Output {
    pub printed: String,
    pub errors: String,
}

pub(super) struct Process {
    child: Child,
    readers: Option<[JoinHandle<String>; 2]>,
    files: Vec<std::path::PathBuf>,
}

fn reader(from: impl Read + Send + 'static) -> JoinHandle<String> {
    std::thread::spawn(move || {
        let mut from = from;
        let mut kept = Vec::new();
        let _ = (&mut from).take(PRINT_LIMIT).read_to_end(&mut kept);
        // The rest is read and dropped, so that the program is not held up.
        let _ = io::copy(&mut from, &mut io::sink());
        String::from_utf8_lossy(&kept).into_owned()
    })
}

fn write_private(path: &Path, text: &str) -> io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

impl Process {
    /// Starts `program` in `folder`, without a shell.
    pub fn start(program: &Path, launch: Launch, folder: &Path) -> io::Result<Self> {
        for (path, text) in &launch.files {
            write_private(path, text)?;
        }
        let files = launch.files.iter().map(|(path, _)| path.clone()).collect();
        let mut command = Command::new(program);
        command
            .args(&launch.args)
            .envs(launch.env.iter().map(|(k, v)| (*k, v)))
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // A game started by an agent would hand its session on.
        for name in [
            "CLAUDECODE",
            "CLAUDE_CODE_ENTRYPOINT",
            "CLAUDE_CODE_SESSION_ID",
        ] {
            command.env_remove(name);
        }
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command.spawn()?;
        let printed = reader(child.stdout.take().expect("piped"));
        let errors = reader(child.stderr.take().expect("piped"));
        Ok(Self {
            child,
            readers: Some([printed, errors]),
            files,
        })
    }

    /// What it printed, once it has ended.
    pub fn finished(&mut self) -> Option<Output> {
        if matches!(self.child.try_wait(), Ok(None)) {
            return None;
        }
        self.end();
        let [printed, errors] = self.readers.take()?.map(|r| r.join().unwrap_or_default());
        Some(Output { printed, errors })
    }

    /// Ends the whole group and reaps the program.
    fn end(&mut self) {
        let id = self.child.id();
        #[cfg(unix)]
        let group = Command::new("/bin/kill")
            .args(["-KILL", "--", &format!("-{id}")])
            .stderr(Stdio::null())
            .status();
        #[cfg(windows)]
        let group = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &id.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = group;
        let _ = self.child.kill();
        let _ = self.child.wait();
        for path in self.files.drain(..) {
            let _ = std::fs::remove_file(path);
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // Once reaped its id may belong to another program.
        if self.readers.is_some() {
            self.end();
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::{Launch, Process};
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    fn shell(script: &str) -> Launch {
        Launch {
            args: ["-c", script].map(Into::into).into(),
            env: Vec::new(),
            files: Vec::new(),
        }
    }

    fn alive(id: &str) -> bool {
        let mut kill = Command::new("/bin/kill");
        kill.args(["-0", id]).stderr(Stdio::null());
        kill.status().unwrap().success()
    }

    fn waited(mut done: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        while !done() {
            if start.elapsed() > Duration::from_secs(10) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }

    /// A cancel, the time limit and closing the game all drop the process.
    #[test]
    fn dropping_it_ends_its_children_too() {
        let folder = std::env::temp_dir().join(format!("hl2rs-prompt-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let note = folder.join("child");
        let _ = std::fs::remove_file(&note);
        let launch = shell("sleep 60 & echo $! > child; wait");
        let process = Process::start(Path::new("/bin/sh"), launch, &folder).unwrap();
        let read = || std::fs::read_to_string(&note).unwrap_or_default();
        assert!(waited(|| read().ends_with('\n')));
        let child = read().trim().to_owned();
        assert!(alive(&child));
        drop(process);
        assert!(waited(|| !alive(&child)), "the child outlived the request");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn its_output_comes_when_it_ends_and_arguments_stay_whole() {
        let mut launch = shell("printf %s \"$0\"");
        launch.args.push(r#"a "b"; $(echo c)"#.into());
        let mut process =
            Process::start(Path::new("/bin/sh"), launch, &std::env::temp_dir()).unwrap();
        let mut output = None;
        assert!(waited(|| {
            output = process.finished();
            output.is_some()
        }));
        assert_eq!(output.unwrap().printed, r#"a "b"; $(echo c)"#);
    }
}
