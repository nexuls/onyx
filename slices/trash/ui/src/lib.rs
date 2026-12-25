//! The trash as a view: what is in it, where it came from, and what to do with
//! it.
//!
//! [`TrashView`] follows the trash by itself. It changes nothing: the app hears a
//! [`TrashEvent`] and starts the job, which can ask, report and be undone.

mod actions;
mod render;
mod row;
mod trash_view;

pub use actions::{init, shortcuts};
pub use trash_view::{TrashEvent, TrashView};
