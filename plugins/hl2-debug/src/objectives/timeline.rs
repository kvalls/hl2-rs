//! Transition markers for slicing a capture per objective after the run.
use serde::Serialize;

/// Timeline entries kept; later ones are counted in `dropped`.
const MAX_ENTRIES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Start,
    Pause,
    Resume,
    Unlock,
    Complete,
    Timeout,
    Fail,
    Skip,
    Previous,
    Respawn,
    Drop,
    /// A group closed without meeting its completion rule.
    Incomplete,
    Finish,
}

/// What an entry is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Session,
    Task(usize),
    Group(usize),
}

/// One transition, stamped for every join key a post-run script uses: `unix_seconds` for
/// `frame_windows` and external resource samples, `stage_sample` for `pipeline_compiles` and
/// `cpu_stages`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub event: Event,
    pub subject: Subject,
    /// The `one_of` case of a completed task.
    pub case: Option<usize>,
    pub unix_seconds: f64,
    pub frame: u64,
    pub stage_sample: Option<usize>,
    pub session_s: f64,
    pub active_s: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    pub entries: Vec<Entry>,
    pub dropped: usize,
}
impl Timeline {
    pub fn push(&mut self, entry: Entry) {
        if self.entries.len() < MAX_ENTRIES {
            self.entries.push(entry);
        } else {
            self.dropped += 1;
        }
    }
    pub fn count(&self, event: Event) -> usize {
        self.entries.iter().filter(|e| e.event == event).count()
    }
    /// The entries as JSON, naming subjects with `name` and `one_of` cases with `case`.
    pub fn report(
        &self,
        name: impl Fn(Subject) -> Option<String>,
        case: impl Fn(Subject, usize) -> Option<String>,
    ) -> serde_json::Value {
        let entries: Vec<serde_json::Value> = self
            .entries
            .iter()
            .map(|e| {
                let mut entry = serde_json::json!({
                    "event": e.event,
                    "id": name(e.subject),
                    "unix_seconds": e.unix_seconds,
                    "frame": e.frame,
                    "stage_sample": e.stage_sample,
                    "session_s": e.session_s,
                    "active_s": e.active_s,
                });
                if let Some(id) = e.case.and_then(|index| case(e.subject, index)) {
                    entry["case"] = id.into();
                }
                entry
            })
            .collect();
        serde_json::json!({"entries": entries, "dropped": self.dropped})
    }
}
