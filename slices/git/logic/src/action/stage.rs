//! Puts files into the next commit, and takes them out again.
//!
//! `git add` looks into every submodule that it meets, and runs the programs that are set
//! up in there. So submodules are left out, and their commits are noted by a command that
//! does not look inside.

use std::collections::{BTreeSet, HashSet};

use onyx_core::NonEmpty;
use onyx_jobs::Control;

use super::ActionError;
use super::command::Step;
use crate::os_bytes::records;
use crate::submodules::submodule;
use crate::{Read, RepoPath, Repository};

/// Paths go through the input, since there can be more than fit into a command.
const FROM_INPUT: [&str; 2] = ["--pathspec-from-file=-", "--pathspec-file-nul"];

/// Before a path, so that a file called `*.rs` is just that.
const EXACTLY: &[u8] = b":(top,literal)";
const EXCEPT: &[u8] = b":(top,literal,exclude)";

pub(super) fn stage(
    repository: &Repository,
    paths: &NonEmpty<RepoPath>,
    control: &Control,
) -> Result<Vec<Step>, ActionError> {
    let entries = repository.read(&Read::Entries, control)?;
    let submodules: BTreeSet<_> = records(&entries).filter_map(submodule).collect();
    let paths: BTreeSet<_> = paths.iter().map(RepoPath::with_slashes).collect();

    let (chosen, others): (Vec<_>, Vec<_>) = paths
        .iter()
        .partition(|path| submodules.contains(&path[..]));
    // Also those in a folder that is staged as a whole.
    let within = submodules.into_iter().filter(|submodule| {
        let slashes = submodule
            .iter()
            .enumerate()
            .filter(|(_, byte)| **byte == b'/');
        slashes
            .into_iter()
            .any(|(end, _)| paths.contains(&submodule[..end]))
    });
    let within: Vec<_> = within.collect();

    let mut steps = Vec::new();
    // Git refuses to add a file by its name if its folder is ignored, even one that it knows.
    // To update it is fine.
    let known: HashSet<_> = records(&entries).filter_map(path).collect();
    let (known, others): (Vec<_>, Vec<_>) = others
        .into_iter()
        .partition(|path| known.contains(&path[..]));
    if !known.is_empty() {
        let input = lines(known.into_iter().map(|path| [EXACTLY, path]));
        let arguments = ["add", "--update"].into_iter().chain(FROM_INPUT);
        steps.push(Step::new(repository, arguments, input));
    }
    // Git would take everything if only exceptions were left.
    if !others.is_empty() {
        let exactly = others.iter().map(|path| [EXACTLY, path]);
        let except = within.iter().map(|path| [EXCEPT, path]);
        let input = lines(exactly.chain(except));
        let arguments = ["add", "--all"].into_iter().chain(FROM_INPUT);
        steps.push(Step::new(repository, arguments, input));
    }
    if !(chosen.is_empty() && within.is_empty()) {
        let chosen = chosen.into_iter().map(|path| &path[..]);
        let input = lines(chosen.chain(within).map(|path| [path, b""]));
        let arguments = ["update-index", "--add", "--remove", "-z", "--stdin"];
        steps.push(Step::new(repository, arguments, input));
    }
    Ok(steps)
}

pub(super) fn unstage(repository: &Repository, paths: &NonEmpty<RepoPath>) -> Step {
    let paths: Vec<_> = paths.iter().map(RepoPath::with_slashes).collect();
    let input = lines(paths.iter().map(|path| [EXACTLY, path]));
    // Without a commit to go back to, as in a new repository, this empties the index.
    // That is right as well.
    let arguments = ["reset", "--quiet"].into_iter().chain(FROM_INPUT);
    Step::new(repository, arguments, input)
}

/// The path of an entry of the index.
fn path(entry: &[u8]) -> Option<&[u8]> {
    let tab = entry.iter().position(|byte| *byte == b'\t')?;
    entry.get(tab + 1..)
}

fn lines<'a>(parts: impl Iterator<Item = [&'a [u8]; 2]>) -> Vec<u8> {
    let mut input = Vec::new();
    for [mark, path] in parts {
        input.extend_from_slice(mark);
        input.extend_from_slice(path);
        input.push(0);
    }
    input
}
