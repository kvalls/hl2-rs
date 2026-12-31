//! Pictures and shader edits a movement script asks for on the way, so one launch can show
//! several states of the game, and the same frame with and without part of a shader.
//!
//! The script's clock stands still from the tick that asks until every pipeline is compiled and
//! the picture is read back. An edit changes only the shader loaded in this run: the shipped
//! files and shaders stay as they are, and a run without a script adds no system for this.
use super::Simulation;
use crate::rendering::variant_warmup::PipelineBacklog;
use bevy::{
    platform::collections::HashMap,
    prelude::{
        AppExit, AssetServer, Assets, Commands, Local, MessageWriter, On, Res, ResMut, debug, error,
    },
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
    shader::{Shader, Source},
};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Instant,
};

/// Frames without waiting pipelines before a picture: an edit or a changed setting reaches the
/// render world's queue a few frames after the script asks for it.
const SETTLED: u32 = 6;
/// Frames before a picture that never comes ends the run.
pub(crate) const PATIENCE: u32 = 3000;

/// `shot`: saved as `<capture>-<name>.png`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Shot {
    name: String,
    /// The frames after it too (`<capture>-<name>-1.png` ...), all taken at once, while the
    /// frame still moves into the script's last tick; without them the picture waits until
    /// everything is compiled.
    #[serde(default)]
    burst: u32,
}

/// `shader`: the loaded shader at `path` with each text replaced by the next one. It always
/// starts from the shipped text, so no replacements restore it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ShaderEdit {
    path: String,
    #[serde(default)]
    replace: Vec<[String; 2]>,
}

impl Shot {
    pub(super) fn valid(&self) -> bool {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        !self.name.is_empty()
            && self.name.len() <= 64
            && self.name.chars().all(plain)
            && self.burst <= 16
    }
}

impl ShaderEdit {
    /// The edited text; an error when a text to replace is not there exactly once.
    fn apply(&self, text: &str) -> Result<String, String> {
        let mut text = text.to_owned();
        for [from, to] in &self.replace {
            let found = text.matches(from.as_str()).count();
            if found != 1 {
                return Err(format!("{}: {found} places for {from:?}", self.path));
            }
            text = text.replacen(from.as_str(), to, 1);
        }
        Ok(text)
    }
}

/// Named shots and the final frozen frame need consecutive frames with an empty queue.
#[derive(Default)]
pub(crate) struct PipelineWait {
    frames: u32,
    settled: u32,
}

impl PipelineWait {
    pub(crate) fn started(&self) -> bool {
        self.frames > 0
    }

    pub(crate) fn advance(&mut self, pending: bool) -> bool {
        self.frames += 1;
        self.settled = if pending { 0 } else { self.settled + 1 };
        self.settled >= SETTLED
    }

    pub(crate) fn expired(&self) -> bool {
        self.frames > PATIENCE
    }
}

/// What the script waits for.
#[derive(Default)]
pub(crate) struct Shots {
    edits: Vec<ShaderEdit>,
    shot: Option<Shot>,
    wait: PipelineWait,
    since: Option<Instant>,
    asked: u32,
    saved: Arc<AtomicU32>,
    /// The picture asked for this frame, for the report to describe the same frame.
    pub(crate) reporting: Option<String>,
}

impl Shots {
    pub(super) fn ask(&mut self, edits: &[ShaderEdit], shot: Option<&Shot>) {
        if !edits.is_empty() || shot.is_some() {
            *self = Self {
                edits: edits.to_vec(),
                shot: shot.cloned(),
                wait: PipelineWait {
                    frames: 1,
                    ..Default::default()
                },
                since: Some(Instant::now()),
                ..Self::default()
            };
        }
    }
    /// The script's clock stands still.
    pub(crate) fn busy(&self) -> bool {
        self.wait.started()
    }
    /// Counts this frame and returns the number of the picture to ask for now, 0 the first.
    fn next(&mut self, waiting: usize) -> Option<u32> {
        let ready = self.wait.advance(waiting != 0);
        let wanted = self.shot.as_ref().map_or(0, |shot| shot.burst + 1);
        let at_once = wanted > 1;
        if self.asked == wanted || !(at_once || ready) {
            return None;
        }
        self.asked += 1;
        Some(self.asked - 1)
    }
    /// Everything asked for is compiled and saved.
    fn done(&self) -> bool {
        let wanted = self.shot.as_ref().map_or(0, |shot| shot.burst + 1);
        self.wait.settled >= SETTLED && self.saved.load(Ordering::Relaxed) == wanted
    }
}

/// The file of picture `index` of a shot, beside the run's capture.
fn file(capture: &Path, name: &str, index: u32) -> PathBuf {
    let stem = capture.file_stem().unwrap_or_default().to_string_lossy();
    capture.with_file_name(match index {
        0 => format!("{stem}-{name}.png"),
        _ => format!("{stem}-{name}-{index}.png"),
    })
}

/// Edits the loaded shaders; the shipped text of each is kept in `shipped`.
fn edit_shaders(
    edits: &[ShaderEdit],
    server: &AssetServer,
    shaders: &mut Assets<Shader>,
    shipped: &mut HashMap<String, String>,
) -> Result<(), String> {
    for edit in edits {
        let missing = || format!("{}: not a loaded shader", edit.path);
        let handle = server
            .get_handle::<Shader>(&edit.path)
            .ok_or_else(missing)?;
        let mut shader = shaders.get_mut(&handle).ok_or_else(missing)?;
        let Source::Wesl(text) = &shader.source else {
            return Err(missing());
        };
        let text = (shipped.entry(edit.path.clone())).or_insert_with(|| text.to_string());
        let edited = Shader::from_wesl(edit.apply(text)?, shader.path.clone());
        shader.imports = edited.imports;
        shader.source = edited.source;
    }
    Ok(())
}

/// Carries out what the script's last step asked for and lets it go on.
pub(crate) fn advance(
    mut commands: Commands,
    mut simulation: ResMut<Simulation>,
    (options, frame): (Res<crate::Options>, Option<Res<crate::video::GameFrame>>),
    backlog: Res<PipelineBacklog>,
    (server, mut shaders): (Res<AssetServer>, ResMut<Assets<Shader>>),
    mut shipped: Local<HashMap<String, String>>,
    mut exit: MessageWriter<AppExit>,
) {
    let shots = &mut simulation.shots;
    shots.reporting = None;
    let edits = std::mem::take(&mut shots.edits);
    let edited = edit_shaders(&edits, &server, &mut shaders, &mut shipped);
    let (Some(capture), Some(frame)) = (&options.capture, frame) else {
        error!("a movement script's shots and shader edits need --capture");
        exit.write(AppExit::error());
        return;
    };
    if let Err(problem) = edited {
        error!("movement script: {problem}");
        exit.write(AppExit::error());
        return;
    }
    if let Some(index) = shots.next(backlog.waiting())
        && let Some(shot) = &shots.shot
    {
        let path = file(capture, &shot.name, index);
        let saved = shots.saved.clone();
        let save = move |event: On<ScreenshotCaptured>| match crate::capture::save_capture(
            Some(event.image.clone()),
            Some(&path),
        ) {
            Some(problem) => error!("shot {}: {problem}", path.display()),
            None => _ = saved.fetch_add(1, Ordering::Relaxed),
        };
        (commands.spawn(Screenshot::image(frame.image.clone()))).observe(save);
        if index == 0 {
            shots.reporting = Some(shot.name.clone());
        }
    }
    if shots.done() {
        let waited = shots
            .since
            .map_or(0., |since| since.elapsed().as_secs_f32());
        let name = shots.shot.as_ref().map_or("edit", |shot| &shot.name);
        debug!(
            "script waited {waited:.2} s, {} frames: {name}",
            shots.wait.frames
        );
        *shots = Shots::default();
        simulation.finished = simulation.script_done();
    } else if shots.wait.expired() {
        error!("movement script: a shot or shader edit did not finish");
        exit.write(AppExit::error());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(burst: u32) -> Shot {
        Shot {
            name: "on".into(),
            burst,
        }
    }

    #[test]
    fn an_edit_replaces_each_text_once_and_refuses_any_other_count() {
        let edit = |from: &str| ShaderEdit {
            path: "a.wesl".into(),
            replace: vec![[from.into(), "z".into()]],
        };
        assert_eq!(edit("b").apply("a b c").unwrap(), "a z c");
        assert!(edit("d").apply("a b c").is_err());
        assert!(edit("a").apply("a b a").is_err());
        let none = ShaderEdit {
            path: "a.wesl".into(),
            replace: vec![],
        };
        assert_eq!(none.apply("a b").unwrap(), "a b");
    }

    #[test]
    fn a_shot_waits_for_the_pipelines_and_holds_the_script_until_it_is_saved() {
        let mut shots = Shots::default();
        shots.ask(&[], None);
        assert!(!shots.busy());
        shots.ask(&[], Some(&shot(0)));
        assert!(shots.busy());
        for _ in 0..3 {
            assert_eq!(shots.next(0), None);
        }
        // Pipelines queued late start the wait again.
        assert_eq!(shots.next(2), None);
        for _ in 1..SETTLED {
            assert_eq!(shots.next(0), None);
        }
        assert_eq!(shots.next(0), Some(0));
        assert_eq!(shots.next(0), None);
        assert!(!shots.done());
        shots.saved.fetch_add(1, Ordering::Relaxed);
        assert!(shots.done());
    }

    #[test]
    fn a_stalled_pipeline_wait_is_bounded_even_when_work_keeps_arriving() {
        let mut wait = PipelineWait::default();
        for frame in 1..=PATIENCE {
            assert!(!wait.advance(frame.is_multiple_of(SETTLED)));
        }
        assert!(!wait.expired());
        assert!(!wait.advance(true));
        assert!(wait.expired());
    }

    #[test]
    fn a_burst_takes_every_frame_at_once() {
        let mut shots = Shots::default();
        shots.ask(&[], Some(&shot(2)));
        assert_eq!(
            [shots.next(5), shots.next(5), shots.next(5), shots.next(5)],
            [Some(0), Some(1), Some(2), None]
        );
        assert!(!shots.done());
    }

    #[test]
    fn shots_are_saved_beside_the_capture() {
        let at = |index| file(Path::new("out/run.png"), "on", index);
        assert_eq!(at(0), Path::new("out/run-on.png"));
        assert_eq!(at(2), Path::new("out/run-on-2.png"));
        assert!(shot(0).valid());
        for name in ["", "../a", "a b"] {
            let bad = Shot {
                name: name.into(),
                burst: 0,
            };
            assert!(!bad.valid());
        }
    }
}
