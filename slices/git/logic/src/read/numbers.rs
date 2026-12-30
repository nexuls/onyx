//! The arguments that count lines, for [`Insight`](crate::Insight).

use crate::CommitId;

/// Mark, id, parents, name, address, time on the clock of the author, and subject. Names
/// are those of `.mailmap`, in which a project says who is who.
const FORMAT: &str = "--format=%x01%H%x00%P%x00%aN%x00%aE%x00%ad%x00%s";

/// The tree without anything in it. Git knows it in every repository.
const NOTHING: [&str; 2] = [
    "4b825dc642cb6eb9a060e54bf8d69288fbee4904",
    "6ef19b41225c5369f1c104d45d8d85efa9b057b53b14b4b9b939dd74decc5321",
];

/// Neither may start a program that the repository names.
const PLAIN: [&str; 6] = [
    "-z",
    "--numstat",
    "--no-ext-diff",
    "--no-textconv",
    "--ignore-submodules=dirty",
    "--no-color",
];

pub(super) fn of_commits(id: &CommitId) -> Vec<&str> {
    let log = [
        "log",
        "--topo-order",
        "--no-show-signature",
        "--encoding=UTF-8",
        "--find-renames",
        // What a merge brings was counted in the commits themselves.
        "--diff-merges=off",
        "--date=raw",
        FORMAT,
    ];
    [&log[..], &PLAIN, &[id.as_str(), "--"]].concat()
}

pub(super) fn of_files(id: &CommitId) -> Vec<&str> {
    let nothing = NOTHING
        .into_iter()
        .find(|one| one.len() == id.as_str().len());
    let trees = [nothing.unwrap_or(NOTHING[0]), id.as_str(), "--"];
    [&["diff-tree", "-r", "--no-renames"], &PLAIN[..], &trees].concat()
}
