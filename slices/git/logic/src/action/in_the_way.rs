//! Keeps git from writing over something that it has no copy of.
//!
//! Git takes ignored files for worthless. A merge, the way back out of one, and a stash
//! replace them without a word, and putting changes aside even deletes a whole repository
//! that lies where a file was. So whatever stands where git would write is looked for first.

use std::collections::{BTreeSet, HashSet};

use onyx_core::AbsPath;
use onyx_jobs::Control;

use super::ActionError;
use crate::{Files, Read, RepoPath, Repository};

/// What git does with a file that it does not know, right where it would write another.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Before {
    /// It writes over it.
    Nothing,
    /// It makes a copy. That does not help if it is a folder, or in the place of one.
    Copies,
}

/// Fails if something that git does not know is where one of these files would be written.
pub(super) fn check(
    repository: &Repository,
    files: Files,
    before: Before,
    control: &Control,
) -> Result<(), ActionError> {
    let root = repository.root();
    let files = repository.read(&Read::Files(files), control)?;
    let there = parsed(&files).filter_map(|file| Obstacle::at(&file, root));
    let there = there.filter(|there| match there {
        Obstacle::File(_) => before == Before::Nothing,
        Obstacle::Folder(_) | Obstacle::Above(_) => true,
    });
    let there: Vec<_> = there.collect();
    if there.is_empty() {
        return Ok(());
    }
    let known = repository.read(&Read::KnownFiles, control)?;
    let known: HashSet<_> = parsed(&known).collect();
    let unknown = there.into_iter().filter_map(|there| match there {
        Obstacle::File(path) | Obstacle::Above(path) => (!known.contains(&path)).then_some(path),
        Obstacle::Folder(path) => first_unknown(path, root, &known),
    });
    // One can be above many files.
    let unknown: BTreeSet<_> = unknown.collect();
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(ActionError::InTheWay(unknown.into_iter().collect()))
    }
}

fn parsed(names: &[u8]) -> impl Iterator<Item = RepoPath> {
    let names = names.split(|byte| *byte == 0);
    names.filter_map(|name| RepoPath::parse(name).ok())
}

/// What has the place of a file.
enum Obstacle {
    /// Another file, or a link.
    File(RepoPath),
    /// A folder.
    Folder(RepoPath),
    /// Something that is no folder, where one is needed for the file.
    Above(RepoPath),
}

impl Obstacle {
    fn at(file: &RepoPath, root: &AbsPath) -> Option<Self> {
        for path in file.way_down() {
            // A link to a folder is no folder, for git as well.
            let there = path.in_folder(root).as_path().symlink_metadata().ok()?;
            let is_place = path == *file;
            match (is_place, there.is_dir()) {
                (true, true) => return Some(Self::Folder(path)),
                (true, false) => return Some(Self::File(path)),
                (false, false) => return Some(Self::Above(path)),
                (false, true) => {}
            }
        }
        None
    }
}

/// The first file that git does not know, which may belong to another repository. What
/// cannot be read counts as unknown.
fn first_unknown(folder: RepoPath, root: &AbsPath, known: &HashSet<RepoPath>) -> Option<RepoPath> {
    let mut folders = vec![folder];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(folder.in_folder(root).as_path()) else {
            return Some(folder);
        };
        for entry in entries {
            let Ok(entry) = entry else {
                return Some(folder);
            };
            let path = folder.with(&entry.file_name());
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(path);
            } else if !known.contains(&path) {
                return Some(path);
            }
        }
    }
    None
}
