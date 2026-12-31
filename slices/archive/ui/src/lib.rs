//! What the user sees of archives: the commands, the card for a new one, and questions of a
//! job that unpacks.
//!
//! An [`Asker`] goes along with the job and waits there for an answer. Its questions come
//! out of [`Asks`], and an [`AskView`] shows one of them. This slice runs no jobs and
//! writes nothing: the app connects it with the transfer slice.

mod actions;
mod ask;
mod ask_view;
mod compress_view;

pub use actions::{Compress, ExtractHere, ExtractToFolder, init, shortcuts};
pub use ask::{About, Ask, Asker, Asks, asker};
pub use ask_view::{AskEvent, AskView};
pub use compress_view::{CompressEvent, CompressView};
