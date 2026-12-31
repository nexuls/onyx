//! What the user sees of archives: the commands, what is inside of one, the card for a new
//! one, and questions of a job that unpacks.
//!
//! An [`Asker`] goes along with the job and waits there for an answer. Its questions come
//! out of [`Asks`], and an [`AskView`] shows one of them. This slice runs no jobs, and
//! writes only temporary copies of files that the user opens in an archive: the app connects it with the transfer slice.

mod actions;
mod archive_view;
mod ask;
mod ask_view;
mod compress_view;

pub use actions::{Compress, ExtractHere, ExtractToFolder, LookInside, init, shortcuts};
pub use archive_view::{ArchiveEvent, ArchiveView, Around, Wanted};
pub use ask::{About, Ask, Asker, Asks, asker};
pub use ask_view::{AskEvent, AskView};
pub use compress_view::{CompressEvent, CompressView};

/// Problems are told as the end of a sentence, but here they stand alone.
fn sentence(words: &str) -> gpui_kit::SharedString {
    let mut rest = words.chars();
    let first = rest.next().into_iter().flat_map(char::to_uppercase);
    let whole: String = first.chain(rest.as_str().chars()).collect();
    format!("{whole}.").into()
}
