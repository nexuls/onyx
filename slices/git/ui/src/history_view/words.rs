//! What is said about commits.

use onyx_git::{Commit, GitError, HistoryOf, Reference};

/// Everything in a row, for people who hear it.
pub(super) fn row(commit: &Commit, date: &str) -> String {
    let mut words = format!("{}, {}, {date}", commit.subject, commit.author);
    if commit.parents.len() > 1 {
        words.push_str(", merge");
    }
    for reference in &commit.references {
        let (what, name) = match reference {
            Reference::Detached => ("checked out", String::new()),
            Reference::Current(name) => ("current branch ", name.to_string()),
            Reference::Branch(name) => ("branch ", name.to_string()),
            Reference::Remote(name) => ("branch on a server ", name.to_string()),
            Reference::Tag(name) => ("tag ", name.to_string()),
        };
        words.extend([", ", what, &name]);
    }
    words
}

/// How many commits there are. `found` is how many of them a search has found.
pub(super) fn count(all: usize, found: Option<usize>) -> String {
    let commits = if all == 1 { "commit" } else { "commits" };
    match found {
        Some(found) => format!("{found} of {all} {commits}"),
        None => format!("{all} {commits}"),
    }
}

/// Why the list is empty.
pub(super) const fn nothing(of: Option<&HistoryOf>) -> &'static str {
    match of {
        Some(HistoryOf::Folder(_)) => "No commit has changed anything in this folder.",
        Some(HistoryOf::File(_)) => "No commit has changed this file.",
        Some(HistoryOf::AllBranches | HistoryOf::CurrentBranch) | None => {
            "There are no commits yet."
        }
    }
}

/// Why commits are missing.
pub(super) fn failure(error: &GitError) -> String {
    match error {
        GitError::Failed { words } if !words.is_empty() => {
            format!("The history could not be read. Git says: {words}")
        }
        GitError::Failed { .. }
        | GitError::Start(_)
        | GitError::Answer(_)
        | GitError::Cancelled
        | GitError::Misunderstood
        | GitError::Unprotected => format!("The history could not be read: {error}."),
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use onyx_git::{BranchName, CommitId};

    use super::*;

    #[test]
    fn a_row_says_everything_that_it_shows() {
        let id = |digit: u8| CommitId::parse([digit; 40]).unwrap();
        let commit = Commit {
            id: id(b'1'),
            parents: vec![id(b'2'), id(b'3')],
            author: "Ada".into(),
            time: SystemTime::UNIX_EPOCH,
            subject: "Join both".into(),
            references: vec![
                Reference::Current(BranchName::parse("main").unwrap()),
                Reference::Tag(BranchName::parse("v1").unwrap()),
            ],
        };
        let words = row(&commit, "Today");
        assert_eq!(
            words,
            "Join both, Ada, Today, merge, current branch main, tag v1"
        );
    }

    #[test]
    fn commits_are_counted() {
        assert_eq!(count(1, None), "1 commit");
        assert_eq!(count(12, Some(1)), "1 of 12 commits");
    }
}
