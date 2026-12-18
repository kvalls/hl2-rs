//! Brush editing (optional, non-retail): headless create, read, update and delete of a decoded
//! map's brushes, with their collision planes, side materials and visible faces, and the
//! axis-aligned geometry under them. No Bevy, no file access: callers hand it a `World`.
//!
//! - [`brush`]: the operations.
//! - [`edit`]: the same operations as data, as map files list them.
//! - [`command`]: the `brush` console grammar, resolved against a world into reports or edits.
//! - [`geometry`]: boxes, rectangles, triangle clipping and the faces made from them.

pub mod brush;
pub mod command;
pub mod edit;
pub mod entity;
pub mod geometry;
#[cfg(test)]
mod tests;
