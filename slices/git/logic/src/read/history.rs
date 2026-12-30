//! The arguments that list commits.

use std::ffi::{OsStr, OsString};

use super::{COMMIT, LOG, NAMED};
use crate::os_bytes::os_string;
use crate::{BranchName, HistoryOf};

/// Without the branch itself, which would otherwise count as another one.
pub(super) fn only_in(branch: &BranchName) -> Vec<OsString> {
    let name = os_string(branch.as_bytes()).unwrap_or_else(|| "?".into());
    let with = |before: &str| {
        let mut word = OsString::from(before);
        word.push(&name);
        word
    };
    let mut words: Vec<_> = LOG.iter().map(OsString::from).collect();
    words.extend([COMMIT.into(), with("refs/heads/"), "--not".into()]);
    words.extend(["HEAD".into(), with("--exclude=")]);
    words.extend(NAMED.iter().map(OsString::from));
    words
}

pub(super) fn arguments(of: &HistoryOf) -> Vec<&OsStr> {
    // Not all references: stashes and notes are commits too, but no history.
    let (which, path): (&[&str], _) = match of {
        HistoryOf::AllBranches => (&["--topo-order", "--branches", "--remotes", "--tags"], None),
        HistoryOf::CurrentBranch => (&["--topo-order"], None),
        // The user can have following as a default, which works for files only.
        HistoryOf::Folder(path) => (&["--no-follow"], Some(path)),
        // With the name that the file had in each commit. Merges have no list of files, and
        // could otherwise be made again to get one, with programs of the repository.
        HistoryOf::File(path) => (
            &["--follow", "--name-only", "--diff-merges=off"],
            Some(path),
        ),
    };
    let names_only = matches!(of, HistoryOf::File(_));
    let log = LOG.into_iter();
    let log: Vec<_> = log
        .filter(|word| !(names_only && *word == "--no-patch"))
        .collect();
    let words = [
        &log[..],
        &[COMMIT, "--decorate=full"],
        which,
        &["HEAD", "--"],
    ]
    .concat();
    let path = path.map(|path| path.as_path().as_os_str());
    words.into_iter().map(OsStr::new).chain(path).collect()
}
