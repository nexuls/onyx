//! What is known of files, in words.

use onyx_core::{ByteSize, EntryKind, LinkTarget};
use onyx_properties::{Comparison, Details, Editable, Facts, FileKind, Kinds, Measured, Warning};

/// The name of a single file, or how many there are.
pub(crate) fn heading(facts: &Facts) -> String {
    match facts.single() {
        Some(item) => item.entry.name.display().to_string(),
        None => format!("{} items", grouped(facts.items().count() as u64)),
    }
}

/// What it is, or how many of each kind there are.
pub(crate) fn kind(facts: &Facts) -> String {
    match facts.single() {
        Some(item) => one_kind(item, facts.kind.as_ref()),
        None => many_kinds(facts.kinds()),
    }
}

fn one_kind(item: &Details, kind: Option<&FileKind>) -> String {
    match item.entry.kind {
        EntryKind::File { .. } => match kind {
            Some(kind) => kind.title.clone().unwrap_or_else(|| kind.name.clone()),
            None => "File".into(),
        },
        EntryKind::Folder => "Folder".into(),
        EntryKind::Link(LinkTarget::Folder) => "Link to a folder".into(),
        EntryKind::Link(LinkTarget::File { .. } | LinkTarget::Special) => "Link to a file".into(),
        EntryKind::Link(LinkTarget::Broken) => "Broken link".into(),
        EntryKind::Special => "Device, pipe or socket".into(),
        EntryKind::Unreadable => "Not readable".into(),
    }
}

pub(crate) fn many_kinds(kinds: Kinds) -> String {
    let all = [
        (kinds.files, "file"),
        (kinds.folders, "folder"),
        (kinds.links, "link"),
    ];
    let there = all.into_iter().filter(|(number, _)| *number > 0);
    let words: Vec<_> = there
        .map(|(number, what)| count(number as u64, what))
        .collect();
    match &words[..] {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        _ => words.concat(),
    }
}

/// `1 file` or `1,204 files`.
fn count(number: u64, what: &str) -> String {
    let ending = if number == 1 { "" } else { "s" };
    format!("{} {what}{ending}", grouped(number))
}

/// `1,204`.
pub(crate) fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// `4.2 KB (4,213 bytes)`, since only the second can be compared.
pub(crate) fn size(size: ByteSize) -> String {
    if size.bytes() < 1000 {
        return size.to_string();
    }
    format!("{size} ({} bytes)", grouped(size.bytes()))
}

/// What is in the folders.
pub(crate) fn contents(measured: &Measured) -> String {
    let (files, folders) = (measured.files, measured.folders);
    format!("{}, {}", count(files, "file"), count(folders, "folder"))
}

/// Why the sum of folders is too small.
pub(crate) fn left_out(measured: &Measured) -> Option<String> {
    let mut reasons = Vec::new();
    if measured.unreadable > 0 {
        let number = count(measured.unreadable, "item");
        reasons.push(format!("{number} could not be read"));
    }
    if measured.elsewhere > 0 {
        let number = count(measured.elsewhere, "folder");
        reasons.push(format!("{number} on another drive"));
    }
    (!reasons.is_empty()).then(|| format!("Not counted: {}", reasons.join(", ")))
}

/// Why permissions cannot be changed, or not all of them.
pub(crate) const fn editable(editable: Editable) -> Option<&'static str> {
    match editable {
        Editable::Yes => None,
        Editable::Partly => {
            Some("Links and files of other users are among them. Those will stay as they are.")
        }
        Editable::OnlyLinks => {
            Some("A link has no permissions of its own. Those of the file it leads to count.")
        }
        Editable::NotOwner => Some("Only the owner can change this."),
        Editable::NotHere => Some("Onyx cannot show the permissions of this system yet."),
    }
}

pub(crate) const fn warning(warning: Warning) -> &'static str {
    match warning {
        Warning::ClosesFolders => "The owner could no longer open these folders.",
        Warning::OpenToAll => "Every user of this computer could change these.",
        Warning::RunsEverything => "Every file inside could be run as a program.",
    }
}

/// What came of comparing a checksum.
pub(crate) fn comparison(comparison: Comparison) -> String {
    match comparison {
        Comparison::Same(sum) => format!("The {} is the same.", sum.title()),
        Comparison::Different => "It is different. The file is another one, or damaged.".into(),
        Comparison::Unknown => "This is no SHA-256, BLAKE3 or MD5 checksum.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_easy_to_read() {
        assert_eq!(
            [0, 999, 1000, 1_234_567].map(grouped),
            ["0", "999", "1,000", "1,234,567"]
        );
        assert_eq!(size(ByteSize::new(4213)), "4.2 KB (4,213 bytes)");
        assert_eq!(size(ByteSize::new(1)), "1 byte");
    }

    #[test]
    fn a_mixture_is_counted() {
        let words = |files, folders, links| {
            many_kinds(Kinds {
                files,
                folders,
                links,
            })
        };
        assert_eq!(words(2, 0, 0), "2 files");
        assert_eq!(words(1, 2, 0), "1 file and 2 folders");
        assert_eq!(words(1200, 1, 1), "1,200 files, 1 folder and 1 link");
    }

    #[test]
    fn what_is_missing_in_a_sum_is_said() {
        let mut measured = Measured::default();
        assert_eq!(left_out(&measured), None);
        measured.unreadable = 1;
        measured.elsewhere = 2;
        let words = "Not counted: 1 item could not be read, 2 folders on another drive";
        assert_eq!(left_out(&measured).as_deref(), Some(words));
    }
}
