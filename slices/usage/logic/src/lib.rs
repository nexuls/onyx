//! The `usage` slice: what takes the room on a drive or in a folder (USG).
//!
//! [`Scan`] walks through a folder on threads of its own and builds a [`UsageTree`]. The
//! other types lay that tree out for the eyes, without knowing anything about pixels on a
//! screen: [`Outline`] as rows, [`Rings`] as a circle and [`Treemap`] as tiles.

mod outline;
mod rings;
mod scan;
mod tree;
mod treemap;

pub use onyx_fs::FolderError;
pub use outline::{Outline, Row};
pub use rings::{RINGS, Rings, Segment};
pub use scan::{News, Progress, Scan};
pub use tree::{Node, NodeId, NodeKind, Reach, UsageTree};
pub use treemap::{Area, HEADER, Tile, Treemap};
