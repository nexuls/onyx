//! Which places of the interface lie in others, to know when two commands share a key.
//!
//! A key goes to the innermost place that knows it. So a key of the list of files hides the
//! same key of the folder around it, although their places have different names. Only the app
//! sees all slices, so only it can know this.

use gpui_kit::{KeyBindingContextPredicate, KeyContext};

/// From the outside to the inside. Text fields are left out: the keys that write and move in
/// them are not to be offered to anybody.
const PATHS: &[&[&str]] = &[
    &["Browse", "FileList FileGrid", "FileHeader"],
    &["Browse", "PathField"],
    &["Trash", "TrashList"],
    &["Usage", "UsageList"],
    &["Settings", "SettingsPages"],
    &["GitRepository", "GitChanges", "GitFiles"],
    &["GitRepository", "GitChanges", "GitDiff"],
    &["GitRepository", "GitChanges", "GitMessage"],
    &["GitRepository", "GitHistory", "GitCommits"],
    &["GitRepository", "GitHistory", "GitDiff"],
    &["GitRepository", "GitBranches"],
    &["GitRepository", "GitStashes"],
    &["GitInsight", "GitPeople"],
    &["Viewer", "Document"],
    &["Viewer", "Cells"],
    &["Viewer", "Prose"],
    &["Viewer QuickPreview", "Reader", "Document"],
    &["Viewer QuickPreview", "Reader", "Cells"],
    &["Viewer QuickPreview", "Reader", "Prose"],
    &["Viewer QuickPreview", "Reader", "Player"],
    &["Viewer QuickPreview", "Reader", "TextEditor TextPage"],
    &["Viewer QuickPreview", "Reader", "Archive", "InArchive"],
    &["Archive", "InArchive"],
    &["Browse", "Reader", "Archive", "InArchive"],
    &["Browse", "Reader", "Player"],
    &["Browse", "Reader", "TextEditor TextPage"],
];

/// Whether both can hear a key that is pressed in one spot. Without a place it is everywhere.
pub(super) fn meet(
    one: Option<&KeyBindingContextPredicate>,
    other: Option<&KeyBindingContextPredicate>,
) -> bool {
    let (Some(one), Some(other)) = (one, other) else {
        return true;
    };
    one == other
        || one.is_superset(other)
        || other.is_superset(one)
        || PATHS.iter().any(|path| {
            let path: Vec<_> = path
                .iter()
                .filter_map(|place| KeyContext::parse(place).ok())
                .collect();
            one.depth_of(&path).is_some() && other.depth_of(&path).is_some()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_meets_what_lies_in_it_and_nothing_else() {
        let place = |text| KeyBindingContextPredicate::parse(text).unwrap();
        let meets = |one, other| meet(Some(&place(one)), Some(&place(other)));
        assert!(meets("FileList", "Browse") && meets("Browse", "FileList"));
        assert!(meets("GitFiles", "GitRepository"));
        assert!(!meets("FileList", "Terminal") && !meets("GitFiles", "GitDiff"));
        assert!(meets("Terminal", "Terminal") && meet(None, Some(&place("Terminal"))));
    }

    #[test]
    fn every_place_can_be_read() {
        for place in PATHS.iter().copied().flatten() {
            assert!(KeyContext::parse(place).is_ok(), "{place}");
        }
    }
}
