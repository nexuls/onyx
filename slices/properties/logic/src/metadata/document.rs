//! Pages and plain text.

use std::fs;
use std::path::Path;

use lopdf::Document;

use super::{Detail, line};

/// The library keeps the whole file in memory. Larger ones are almost only scans.
const LARGEST_PDF: u64 = 256 * 1024 * 1024;
/// Nobody asks for the number of words in a larger one, and it is mostly a log.
const LARGEST_TEXT: u64 = 64 * 1024 * 1024;

fn is_within(path: &Path, limit: u64) -> bool {
    fs::metadata(path).is_ok_and(|file| file.len() <= limit)
}

pub(super) fn pdf(path: &Path) -> Vec<Detail> {
    if !is_within(path, LARGEST_PDF) {
        return Vec::new();
    }
    let found = match Document::load_metadata(path) {
        Ok(found) => found,
        Err(error) => {
            log::debug!("a document says nothing about itself: {error}");
            return Vec::new();
        }
    };
    let words = |text: &Option<String>| line(text.as_deref()?);
    [
        words(&found.title).map(Detail::Title),
        words(&found.author).map(Detail::Author),
        words(&found.subject).map(Detail::Description),
        (found.page_count > 0).then_some(Detail::Pages(found.page_count)),
        words(&found.creator)
            .or_else(|| words(&found.producer))
            .map(Detail::Program),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub(super) fn text(path: &Path) -> Vec<Detail> {
    if !is_within(path, LARGEST_TEXT) {
        return Vec::new();
    }
    // Everything that is no text in UTF-8 ends here, such as a table or an old encoding.
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    if text.contains('\0') {
        return Vec::new();
    }
    vec![
        Detail::Lines(text.lines().count() as u64),
        Detail::Words(text.split_whitespace().count() as u64),
        Detail::Letters(text.chars().count() as u64),
    ]
}
