//! What is said about a repository.

use onyx_git::{Area, Changed, Counts, Extent, GitError, Head, RepoPath, State, Unfinished};
use onyx_ui::components::MarkLetter;

/// What is checked out, how far it is from its other side, and what was stopped half
/// way: `main ↑2 ↓1 · merging`.
pub(crate) fn branch(state: &State) -> String {
    let mut words = match (&state.unfinished, &state.status.head) {
        // Meanwhile only a commit is checked out, but the user means their branch.
        (Some(Unfinished::Rebase(Some(name))), _) | (_, Head::Branch { name, .. }) => {
            name.to_string()
        }
        (_, Head::Detached(id)) => format!("at {}", id.short()),
    };
    if let Head::Branch {
        upstream: Some(upstream),
        ..
    } = &state.status.head
        && let Some(distance) = upstream.distance
    {
        for (arrow, count) in [('↑', distance.ahead), ('↓', distance.behind)] {
            if count > 0 {
                words.extend([' ', arrow]);
                words.push_str(&count.to_string());
            }
        }
    }
    if let Some(unfinished) = &state.unfinished {
        words.push_str(" · ");
        words.push_str(match unfinished {
            Unfinished::Merge => "merging",
            Unfinished::Rebase(_) => "rebasing",
            Unfinished::CherryPick => "cherry-picking",
            Unfinished::Revert => "reverting",
            Unfinished::Mail => "applying patches",
            Unfinished::Bisect => "bisecting",
        });
    }
    words
}

/// The path of a file in two parts, the first of which ends with a slash.
pub(crate) fn folder_and_name(path: &RepoPath) -> (String, String) {
    let path = path.as_path();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty());
    let folder = folder.map(|folder| format!("{}/", folder.display()));
    (folder.unwrap_or_default(), name.into_owned())
}

/// Everything in a line of a list, for people who hear it.
pub(crate) fn changed(file: &Changed) -> String {
    let what = if file.extent == Extent::Folder {
        "folder not under version control"
    } else {
        file.mark.map_or("deleted", MarkLetter::words)
    };
    let staged = match file.area {
        Area::Staged => ", staged",
        Area::Commit | Area::Files => "",
    };
    format!("{}, {what}{staged}", file.path.as_path().display())
}

/// How much has changed: `3 files`, and the lines are said beside it.
pub(crate) fn files(count: usize) -> String {
    match count {
        1 => "1 file".into(),
        _ => format!("{count} files"),
    }
}

/// The changed lines: `31 added, 4 removed`.
pub(crate) fn lines(counts: Counts) -> String {
    format!("{} added, {} removed", counts.added, counts.removed)
}

/// Why there is no diff.
pub(crate) fn failure(error: &GitError) -> String {
    match error {
        GitError::Failed { words } if !words.is_empty() => {
            format!("The changes could not be read. Git says: {words}")
        }
        GitError::Failed { .. }
        | GitError::Start(_)
        | GitError::Answer(_)
        | GitError::Cancelled
        | GitError::Misunderstood
        | GitError::Unprotected => format!("The changes could not be read: {error}."),
    }
}

#[cfg(test)]
mod tests {
    use onyx_git::{BranchName, CommitId, Distance, References, Status, Upstream};

    use super::*;

    fn name(text: &str) -> BranchName {
        BranchName::parse(text).unwrap()
    }

    fn on_main(ahead: usize, behind: usize) -> Head {
        Head::Branch {
            name: name("main"),
            tip: None,
            upstream: Some(Upstream {
                name: name("origin/main"),
                distance: Some(Distance { ahead, behind }),
            }),
        }
    }

    #[test]
    fn the_branch_is_said_in_a_few_words() {
        let id = CommitId::parse([b'a'; 40]).unwrap();
        let short = format!("at {}", id.short());
        let rebase = Unfinished::Rebase(Some(name("side")));
        for (head, unfinished, wanted) in [
            (on_main(0, 0), None, "main"),
            (on_main(2, 0), None, "main ↑2"),
            (
                on_main(2, 1),
                Some(Unfinished::Merge),
                "main ↑2 ↓1 · merging",
            ),
            (Head::Detached(id.clone()), None, &short),
            (Head::Detached(id), Some(rebase), "side · rebasing"),
        ] {
            let status = Status {
                head,
                stashes: 0,
                changes: Vec::new(),
            };
            let state = State {
                marks: status.marks().into(),
                status,
                unfinished,
                references: References::default(),
            };
            assert_eq!(branch(&state), wanted);
        }
    }
}
