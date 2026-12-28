//! What the user sees while files are changed: jobs, questions and results.
//!
//! [`TransferModel`] runs the jobs and remembers what can be undone. A
//! [`TransferView`] lies over a window: it shows long jobs as cards in a corner,
//! and asks what only the user can decide. The app says which files a command is
//! about, and hears a [`TransferEvent`] when they have arrived.

mod actions;
mod model;
mod notice;
mod titles;
mod view;
mod words;

pub use actions::{
    Copy, CreateLink, Cut, DeleteForGood, Duplicate, MoveToTrash, NewFile, NewFolder, Paste,
    PasteAsLinks, Redo, Undo, init, shortcuts,
};
pub use model::{Activity, TransferEvent, TransferModel};
pub use view::{Settled, TransferView};
