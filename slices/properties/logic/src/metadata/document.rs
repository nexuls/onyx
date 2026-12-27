//! Pages and plain text.

use std::fs::File;
use std::io::Read as _;

use lopdf::Document;

use super::{Detail, line};

/// The library keeps the whole file in memory. Larger ones are almost only scans.
const LARGEST_PDF: u64 = 256 * 1024 * 1024;
/// Nobody asks for the number of words in a larger one, and it is mostly a log.
const LARGEST_TEXT: u64 = 64 * 1024 * 1024;

fn is_within(file: &File, limit: u64) -> bool {
    file.metadata().is_ok_and(|file| file.len() <= limit)
}

pub(super) fn pdf(file: &File) -> Vec<Detail> {
    if !is_within(file, LARGEST_PDF) {
        return Vec::new();
    }
    let found = match Document::load_metadata_from(file) {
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

pub(super) fn text(file: &File) -> Vec<Detail> {
    if !is_within(file, LARGEST_TEXT) {
        return Vec::new();
    }
    // Everything that is no text in UTF-8 ends here, such as a table or an old encoding.
    let mut text = String::new();
    let mut file = file;
    if file.read_to_string(&mut text).is_err() || text.contains('\0') {
        return Vec::new();
    }
    vec![
        Detail::Lines(text.lines().count() as u64),
        Detail::Words(text.split_whitespace().count() as u64),
        Detail::Letters(text.chars().count() as u64),
    ]
}
