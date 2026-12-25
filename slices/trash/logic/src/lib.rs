//! What is in the trash, on every drive at once.
//!
//! A [`Feed`] looks into the trashes and watches them, and a [`TrashList`] holds
//! what it found together with what the user has chosen. Putting things back and
//! deleting them is not done here: those are jobs of the `transfer` slice, which
//! can report problems and be undone.

mod feed;
mod list;

pub use feed::{Feed, Source};
pub use list::{Choice, TrashList};
/// What a list is made of, and where it comes from.
pub use onyx_fs::{Trash, TrashEntry, TrashedItem};
pub use onyx_platform::volumes::Mounts;
