//! [`ChosenLines`]: puts single lines into the next commit, or takes them out again.
//!
//! The user decides by what is on screen, which can be old. So git is asked for the change
//! again, and the lines have to be there as they were. Other parts of the file may have
//! been staged meanwhile, as when somebody goes through a file and stages one hunk after
//! the other.

use std::collections::BTreeSet;
use std::mem::discriminant;
use std::sync::Arc;

use onyx_jobs::Control;

use super::ActionError;
use super::command::Step;
use crate::diff::{content_of_new, read_new_files};
use crate::os_bytes::records;
use crate::process::run;
use crate::{Area, CommitId, Content, Diff, Edit, FileDiff, GitError, Hunk, Patch, Read};
use crate::{Repository, Way};

/// Changed lines of one file, at least one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChosenLines {
    way: Way,
    file: Arc<FileDiff>,
    /// Counted through all hunks.
    lines: BTreeSet<usize>,
}

impl ChosenLines {
    /// Takes the changed ones of these lines, which are counted through all hunks of the
    /// file. `None` if there are none, or if the file can only be staged as a whole.
    #[must_use]
    pub fn new(
        way: Way,
        file: &Arc<FileDiff>,
        lines: impl IntoIterator<Item = usize>,
    ) -> Option<Self> {
        let Content::Text(patch) = &file.content else {
            return None;
        };
        let wanted: BTreeSet<_> = lines.into_iter().collect();
        let all = patch.lines().enumerate();
        let chosen = all.filter(|(place, line)| line.side.has_changed() && wanted.contains(place));
        let lines: BTreeSet<_> = chosen.map(|(place, _)| place).collect();
        (file.has_parts(way) && !lines.is_empty()).then(|| Self {
            way,
            file: Arc::clone(file),
            lines,
        })
    }

    /// Where they go.
    #[must_use]
    pub const fn way(&self) -> Way {
        self.way
    }

    /// How many they are.
    #[must_use]
    pub fn count(&self) -> usize {
        self.lines.len()
    }
}

impl Way {
    /// What can be done with changes that are there. Nothing alters a commit.
    #[must_use]
    pub const fn from(area: Area) -> Option<Self> {
        match area {
            Area::Files => Some(Self::Stage),
            Area::Staged => Some(Self::Unstage),
            Area::Commit => None,
        }
    }
}

pub(super) fn step(
    repository: &Repository,
    chosen: &ChosenLines,
    control: &Control,
) -> Result<Step, ActionError> {
    let part = match known(repository, chosen, control)? {
        Some(file) => {
            let lines = find(chosen, &file).ok_or(ActionError::Changed)?;
            file.part(chosen.way, &lines)
        }
        None => new_file(repository, chosen, control)?.part(chosen.way, &chosen.lines),
    };
    let part = part.ok_or(ActionError::Changed)?;
    // Settings of the user could make git less exact, or have it mend white space.
    let apply = [
        "apply",
        "--cached",
        "--whitespace=nowarn",
        "--no-ignore-whitespace",
    ];
    let bare = part.bare.then_some("--unidiff-zero");
    let arguments = apply.into_iter().chain(bare).chain(["-"]);
    Ok(Step::new(repository, arguments, part.bytes))
}

/// The change of the file as git sees it now. `None` if git does not know the file.
///
/// This runs the filters that the repository brings, unlike the reading for the screen,
/// since only then the lines are those that git would commit.
fn known(
    repository: &Repository,
    chosen: &ChosenLines,
    control: &Control,
) -> Result<Option<Arc<FileDiff>>, ActionError> {
    let question = match chosen.way {
        Way::Stage => Read::Unstaged,
        Way::Unstage => Read::Staged,
    };
    let mut command = repository.changes();
    command
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args(question.arguments());
    let mut files = Diff::parse(&run(&mut command, control)?)?.files.into_iter();
    // A file that has become a link is there twice, but only one of them has lines.
    let is_it = |file: &Arc<FileDiff>| file.path == chosen.file.path && file.has_parts(chosen.way);
    match files.find(is_it) {
        None if chosen.way == Way::Stage && chosen.file.edit == Edit::Added => Ok(None),
        None => Err(ActionError::Changed),
        found => Ok(found),
    }
}

/// Where the chosen lines are in another version of the change. `None` if one of their
/// hunks is not there as it was.
fn find(chosen: &ChosenLines, now: &FileDiff) -> Option<BTreeSet<usize>> {
    let (Content::Text(seen), Content::Text(now)) = (&chosen.file.content, &now.content) else {
        return None;
    };
    let mut lines = BTreeSet::new();
    let mut start = 0;
    for hunk in seen.hunks() {
        let places = start..start + hunk.lines.len();
        let mut wanted = chosen.lines.range(places.clone()).peekable();
        if wanted.peek().is_some() {
            let mut before = 0;
            let same = now.hunks().iter().find(|other| {
                let is_same = is_same(chosen.way, (seen, hunk), (now, other));
                before += if is_same { 0 } else { other.lines.len() };
                is_same
            });
            same?;
            lines.extend(wanted.map(|line| line - start + before));
        }
        start = places.end;
    }
    Some(lines)
}

/// Whether a hunk has the same lines, at the same place of the side that staging does not
/// change.
fn is_same(way: Way, (seen, hunk): (&Patch, &Hunk), (now, other): (&Patch, &Hunk)) -> bool {
    let same_place = match way {
        Way::Stage => hunk.first_new == other.first_new,
        Way::Unstage => hunk.first_old == other.first_old,
    };
    let mut both = hunk.lines.iter().zip(&other.lines);
    same_place
        && hunk.lines.len() == other.lines.len()
        && both.all(|(line, other)| {
            discriminant(&line.side) == discriminant(&other.side)
                && line.ended == other.ended
                && seen.text(line) == now.text(other)
        })
}

/// A file that git does not know, with the content that git would give it: in many
/// repositories on Windows the line breaks are others.
fn new_file(
    repository: &Repository,
    chosen: &ChosenLines,
    control: &Control,
) -> Result<FileDiff, ActionError> {
    let seen = &chosen.file;
    let path = seen.path.with_slashes();
    // It may have been staged since, just as it is.
    let known = repository.read(&Read::KnownFiles, control)?;
    let is_known = records(&known).any(|known| known == path);
    let list = [&path[..], b"\0"].concat();
    let now = read_new_files(&list, repository.root(), control)?;
    if is_known || now.first() != Some(&**seen) {
        return Err(ActionError::Changed);
    }
    let mut write = repository.changes();
    write.args(["hash-object", "-w", "--"]);
    let id = run(write.arg(seen.path.as_path()), control)?;
    let id = CommitId::parse(id.trim_ascii()).map_err(|_| GitError::Misunderstood)?;
    let mut read = repository.changes();
    read.args(["cat-file", "blob", id.as_str()]);
    let content = content_of_new(&run(&mut read, control)?);
    let is_same = match (&content, &seen.content) {
        (Content::Text(new), Content::Text(seen)) => {
            let text = |patch: &Patch| -> Vec<Vec<u8>> {
                let texts = patch.lines().map(|line| patch.text(line));
                let texts = texts.map(|text| text.strip_suffix(b"\r").unwrap_or(text).to_vec());
                texts.collect()
            };
            text(new) == text(seen)
        }
        _ => false,
    };
    if !is_same {
        return Err(ActionError::Changed);
    }
    Ok(FileDiff {
        content,
        ..FileDiff::clone(seen)
    })
}
