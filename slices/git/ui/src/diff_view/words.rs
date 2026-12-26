//! What is said about a changed file.

use onyx_git::{Area, CommitId, Content, Edit, FileDiff, Mode, RepoPath, Way};

/// What happened to a file besides its lines.
pub(super) fn remark(file: &FileDiff, area: Area) -> Option<String> {
    let edit = match &file.edit {
        Edit::Modified => None,
        Edit::Retyped => Some("another kind of file".to_owned()),
        Edit::Added => Some("new".to_owned()),
        Edit::Deleted => Some("deleted".to_owned()),
        Edit::Renamed(from) => Some(format!("was {}", from.display())),
        Edit::Copied(from) => Some(format!("copy of {}", from.display())),
    };
    let mode = match (file.mode_before, file.mode) {
        (Some(_), Some(Mode::Program)) => Some("can be run now"),
        (Some(Mode::Program), Some(Mode::File)) => Some("cannot be run any more"),
        // Whether a new file can be run is worth to know.
        (None, Some(Mode::Program)) if file.edit == Edit::Added => Some("can be run"),
        (None, Some(Mode::Link)) => Some("link"),
        (None, Some(Mode::Submodule)) => Some("submodule"),
        (_, None | Some(Mode::File | Mode::Program | Mode::Link | Mode::Submodule)) => None,
    };
    // Only where the same file can be twice below each other.
    let staged = (area == Area::Staged).then(|| "staged".to_owned());
    let remarks: Vec<_> = staged
        .into_iter()
        .chain(edit)
        .chain(mode.map(str::to_owned))
        .collect();
    (!remarks.is_empty()).then(|| remarks.join(", "))
}

/// Everything in the heading, for people who hear it.
pub(super) fn heading(file: &FileDiff, area: Area) -> String {
    let counts = file.counts();
    let mut words = file.path.display();
    if let Some(remark) = remark(file, area) {
        words = format!("{words}, {remark}");
    }
    for (count, what) in [(counts.added, "added"), (counts.removed, "removed")] {
        if count > 0 {
            words = format!("{words}, {count} {what}");
        }
    }
    words
}

/// Why there are no lines.
pub(super) fn note(file: &FileDiff) -> String {
    match &file.content {
        Content::Same => match (&file.edit, file.mode_before) {
            (Edit::Added, _) => "The file is empty.",
            (Edit::Deleted, _) => "The file was empty.",
            (_, Some(_)) => "Only the permissions have changed.",
            (_, None) => "The content is the same.",
        }
        .into(),
        Content::Binary => "The content is not text.".into(),
        Content::Conflict => "Both sides changed this file, and git could not join them.".into(),
        Content::TooLarge => "The file is new, and too large to be shown.".into(),
        Content::Unreadable => "The file is new, and you may not read it.".into(),
        Content::Submodule { old, new } => submodule(old.as_ref(), new.as_ref()),
        Content::Text(_) => String::new(),
    }
}

fn submodule(old: Option<&CommitId>, new: Option<&CommitId>) -> String {
    match (old, new) {
        (Some(old), Some(new)) => {
            format!(
                "Another commit is checked out: {}, and before {}.",
                new.short(),
                old.short()
            )
        }
        (None, Some(new)) => format!("The commit {} is checked out.", new.short()),
        (Some(old), None) => format!("The commit {} was checked out.", old.short()),
        (None, None) => "Another repository is in this folder.".into(),
    }
}

/// What the button of a hunk says.
pub(super) const fn stage(way: Way) -> &'static str {
    match way {
        Way::Stage => "Stage",
        Way::Unstage => "Take back",
    }
}

/// The same for people who hear it, and cannot see where the button is.
pub(super) fn stage_hunk(way: Way, line: Option<u32>, path: &RepoPath) -> String {
    let (line, path) = (line.unwrap_or(1), path.display());
    match way {
        Way::Stage => format!("Stage the change at line {line} of {path}"),
        Way::Unstage => format!("Take the change at line {line} of {path} back"),
    }
}

/// The same for a file that is not shown in lines.
pub(super) fn stage_file(way: Way, path: &RepoPath) -> String {
    let path = path.display();
    match way {
        Way::Stage => format!("Stage {path}"),
        Way::Unstage => format!("Take {path} back"),
    }
}

/// What the button of the chosen lines says.
pub(super) fn stage_lines(way: Way, count: usize) -> String {
    let lines = if count == 1 { "line" } else { "lines" };
    match way {
        Way::Stage => format!("Stage {count} {lines}"),
        Way::Unstage => format!("Take {count} {lines} back"),
    }
}

/// Why the lines are not shown yet.
pub(super) fn large(lines: usize) -> String {
    format!("Folded because it is very large: {lines} lines.")
}
