//! Debug objectives: a declarative plan of timed tasks for guided playtests and profiling
//! captures. Tasks form a graph of sequential steps and parallel groups (with optional
//! members); the runner unlocks what is ready, tracks progress against monotonic counters,
//! keeps a wall-clock capture budget and an objective clock that stops in menus, and stamps every
//! transition for the run report. Portable: the host adapter supplies a [`world::WorldSnapshot`]
//! and the time, so all behavior is tested without an engine.
pub mod clock;
pub mod command;
pub mod condition;
mod graph;
pub mod hud_text;
mod navigation;
pub mod plan;
pub mod report;
pub mod runner;
mod status;
pub mod timeline;
pub mod world;

pub use plan::Plan;
pub use runner::{FinishReason, Outcome, Outputs, Phase, Runner};

#[cfg(test)]
mod tests;
