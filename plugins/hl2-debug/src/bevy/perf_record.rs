//! Host adapter for `perf_record`: times frames, feeds the recorder and writes its lines. Off
//! (no record running) every hook returns at once. Lines go through a buffered file that is
//! flushed at most every `FLUSH` and at shutdown, never per frame.
use crate::perf_record::{Command, Frame, Recorder, Settings};
use hl2_bevy::extensions::Context;
use hl2_bevy::ui_host::Console;
use std::io::{BufWriter, Write};
use std::time::{Duration, Instant};

const FLUSH: Duration = Duration::from_secs(10);

struct Session {
    recorder: Recorder,
    writer: BufWriter<std::fs::File>,
    path: String,
    last_frame: Option<Instant>,
    flushed: Instant,
}

#[derive(Default)]
pub struct PerfRecord {
    session: Option<Session>,
}

fn unix_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0., |d| d.as_secs_f64())
}

impl Session {
    /// Writes pending lines; flushes when `force` or every `FLUSH`.
    fn write(&mut self, force: bool) -> std::io::Result<()> {
        let text = self.recorder.take_output();
        if !text.is_empty() {
            self.writer.write_all(text.as_bytes())?;
        }
        if force || self.flushed.elapsed() >= FLUSH {
            self.writer.flush()?;
            self.flushed = Instant::now();
        }
        Ok(())
    }
}

impl PerfRecord {
    pub fn command(&mut self, ui: &mut Console, command: Command) {
        match command {
            Command::Start { path, budget_ms } => {
                self.stop(ui);
                let settings = Settings {
                    budget_ms: budget_ms.unwrap_or(Settings::default().budget_ms),
                    ..Settings::default()
                };
                match std::fs::File::create(&path) {
                    Ok(file) => {
                        ui.source.log(format!(
                            "perf_record: recording to {path} (budget {:.2} ms)",
                            settings.budget_ms
                        ));
                        self.session = Some(Session {
                            recorder: Recorder::new(settings, unix_now()),
                            writer: BufWriter::new(file),
                            path,
                            last_frame: None,
                            flushed: Instant::now(),
                        });
                    }
                    Err(error) => ui.source.log(format!("perf_record: {path}: {error}")),
                }
            }
            Command::Stop => self.stop(ui),
            Command::Status => ui.source.log(match &self.session {
                Some(s) => format!("perf_record: {}: {}", s.path, s.recorder.status()),
                None => "perf_record: not recording".to_owned(),
            }),
        }
    }

    fn stop(&mut self, ui: &mut Console) {
        if let Some(path) = self.finish() {
            ui.source
                .log(format!("perf_record: stopped, {path} written"));
        }
    }

    /// Ends the record and writes its last lines; the record's path, if one ran.
    pub fn finish(&mut self) -> Option<String> {
        let mut session = self.session.take()?;
        session.recorder.finish(unix_now());
        let _ = session.write(true);
        Some(session.path)
    }

    /// One frame: times it and feeds the recorder.
    pub fn input(&mut self, context: &mut Context<'_>) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let now = Instant::now();
        let ms = session
            .last_frame
            .replace(now)
            .map_or(0., |last| (now - last).as_secs_f64() * 1000.);
        let sim = &*context.simulation;
        if let Some(game) = context.gameplay.as_deref() {
            let live = super::objectives::snapshot::live(sim, game, context.console.as_deref());
            session.recorder.frame(&Frame {
                unix: unix_now(),
                ms,
                live,
                map: &game.world.name,
                eye: sim.eye(),
                yaw: sim.yaw.to_degrees(),
                pitch: -sim.pitch.to_degrees(),
            });
        }
        if let Err(error) = session.write(false) {
            let path = std::mem::take(&mut session.path);
            self.session = None;
            if let Some(ui) = context.console.as_deref_mut() {
                ui.source
                    .log(format!("perf_record: {path}: {error}; recording stopped"));
            }
        }
    }
}
