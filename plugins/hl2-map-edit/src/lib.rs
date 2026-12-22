//! Brush editing (optional, non-retail): headless create, read, update and delete of a decoded
//! map's brushes, with their collision planes, side materials and visible faces, and the
//! axis-aligned geometry under them. No Bevy, no file access: callers hand it a `World`.
//!
//! - [`brush`]: the operations.
//! - [`edit`]: the same operations as data, as map files list them.
//! - [`command`]: the `brush` console grammar, resolved against a world into reports or edits.
//! - [`entity`]: placed brushes, the records brush entities are built from.
//! - [`lift`]: a map brush as a placed one.
//! - [`fill`]: faces for what an edit uncovers.
//! - [`sky`]: the sky an edit opens a view of.
//! - [`geometry`]: boxes, rectangles, triangle clipping and the faces made from them.

pub mod baked;
pub mod brush;
pub mod command;
pub mod edit;
pub mod entity;
pub mod fill;
pub mod geometry;
pub mod lift;
#[cfg(test)]
mod lift_tests;
pub mod material;
pub mod polygon;
pub mod sky;
#[cfg(test)]
mod tests;
