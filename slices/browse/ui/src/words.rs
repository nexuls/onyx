//! Everything the view says in words: sizes, errors and the status.

use onyx_browse::{FolderError, Row, Rows, Selection};
use onyx_core::{ByteSize, EntryKind, LinkTarget};

/// The size column, which has the number of entries for folders. Entries without a size say why, if that is not obvious.
pub(crate) fn size(row: &Row) -> String {
    match row.kind {
        EntryKind::File { size } | EntryKind::Link(LinkTarget::File { size }) => size.to_string(),
        // Nothing until it is counted, and for good when it cannot be.
        EntryKind::Folder | EntryKind::Link(LinkTarget::Folder) => {
            row.items().map_or_default(count)
        }
        EntryKind::Link(LinkTarget::Broken) => "Broken link".into(),
        EntryKind::Special | EntryKind::Link(LinkTarget::Special) => "Device".into(),
        EntryKind::Unreadable => "No access".into(),
    }
}

/// What is selected, or else what is there.
pub(crate) fn status(rows: &Rows, selection: &Selection) -> String {
    let Some(chosen) = selection.rows(rows) else {
        let hidden = match rows.hidden {
            0 => String::new(),
            hidden => format!(", {hidden} hidden"),
        };
        return format!("{}{hidden}", count(rows.count()));
    };
    let sizes = chosen.iter().filter_map(|row| row.kind.size());
    let total = sizes
        .map(ByteSize::bytes)
        .fold(None, |total: Option<u64>, size| {
            Some(total.unwrap_or(0).saturating_add(size))
        });
    // The size of folders is unknown, so a mix would show too little.
    let folders = chosen.iter().any(|row| row.kind.opens_as_folder());
    match total.filter(|_| !folders) {
        Some(total) => format!(
            "{} selected, {}",
            count(chosen.count()),
            ByteSize::new(total)
        ),
        None => format!("{} selected", count(chosen.count())),
    }
}

fn count(items: usize) -> String {
    if items == 1 {
        "1 item".into()
    } else {
        format!("{items} items")
    }
}

/// A title and an explanation for a folder that cannot be shown.
pub(crate) fn failure(error: &FolderError) -> (&'static str, String) {
    match error {
        FolderError::Missing => (
            "This folder does not exist",
            "It may have been moved, renamed or deleted. It appears here if it comes back.".into(),
        ),
        FolderError::NotAFolder => (
            "This is not a folder",
            "Go up to see what is around it.".into(),
        ),
        FolderError::Denied => (
            "You may not open this folder",
            "Its permissions do not let you look inside.".into(),
        ),
        FolderError::Io(error) => ("This folder could not be read", format!("{error}.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_agree_with_their_noun() {
        assert_eq!(count(0), "0 items");
        assert_eq!(count(1), "1 item");
    }
}
