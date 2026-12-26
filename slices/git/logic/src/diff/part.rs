//! A patch that takes only some of the changed lines over.
//!
//! It always goes forward, from what is in the index to what shall be there. So taking
//! lines back is the same as staging them, with both sides exchanged. Lines that were not
//! chosen stay as they are in the index: those that the index has become lines that did
//! not change, and the others are left out.

use std::collections::BTreeSet;
use std::ops::Range;

use super::sheet::Change;
use super::{Content, FileDiff, Line, Mode, Patch, Sheet, quoted};
use crate::Edit;

/// Which way lines go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From the files into the next commit.
    Stage,
    /// Out of the next commit, which gets what the last one had.
    Unstage,
}

/// What `git apply` needs.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PartPatch {
    pub(crate) bytes: Vec<u8>,
    /// Whether a hunk ends with a change. That is either the end of the file, or the user
    /// wants to see no lines around a change, and git has to hear about that.
    pub(crate) bare: bool,
}

/// What becomes of a line in the index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    Stays,
    Goes,
    Comes,
}

#[derive(Clone, Copy, Debug)]
struct Entry<'a> {
    line: &'a Line,
    fate: Fate,
    ended: bool,
}

impl FileDiff {
    /// Whether lines of it can be staged or taken back without the others. Where a link
    /// leads is no text in lines.
    #[must_use]
    pub fn has_parts(&self, way: Way) -> bool {
        let is_file = matches!(self.mode, Some(Mode::File | Mode::Program));
        let is_there = match (&self.edit, way) {
            // The index has nothing at the new place yet.
            (Edit::Renamed(_) | Edit::Copied(_), Way::Stage) => false,
            (Edit::Renamed(_) | Edit::Copied(_), Way::Unstage)
            | (Edit::Modified | Edit::Retyped | Edit::Added | Edit::Deleted, _) => true,
        };
        is_file && is_there && matches!(self.content, Content::Text(_))
    }

    /// The patch for these lines, counted through all hunks. `None` if there is nothing
    /// to do.
    pub(crate) fn part(&self, way: Way, chosen: &BTreeSet<usize>) -> Option<PartPatch> {
        let Content::Text(patch) = &self.content else {
            return None;
        };
        let part = Part {
            patch,
            sheet: Sheet::new(patch),
            lines: patch.lines().collect(),
            way,
            chosen,
        };
        let mut hunks = Vec::new();
        let (mut shift, mut bare, mut empties) = (0, false, true);
        for (place, hunk) in patch.hunks().iter().enumerate() {
            let entries = part.entries(&part.sheet.changes(place));
            if entries.iter().all(|entry| entry.fate == Fate::Stays) {
                empties = false;
                continue;
            }
            let count = |without| {
                let entries = entries.iter().filter(|entry| entry.fate != without);
                entries.count()
            };
            let (before, after) = (count(Fate::Comes), count(Fate::Goes));
            let first = i64::from(match way {
                Way::Stage => hunk.first_old,
                Way::Unstage => hunk.first_new,
            });
            bare |= hunk
                .lines
                .last()
                .is_some_and(|line| line.side.has_changed());
            empties &= after == 0;
            let old = span((first, before));
            // Git begins to look for the lines at the new place. If none are left there, the
            // line before would be named, which can be the same but for its line break.
            let new = format!("{},{after}", first + shift);
            hunks.extend_from_slice(format!("@@ -{old} +{new} @@\n").as_bytes());
            shift += i64::try_from(after).ok()? - i64::try_from(before).ok()?;
            for entry in &entries {
                part.write(entry, &mut hunks);
            }
        }
        if hunks.is_empty() {
            return None;
        }
        let mut bytes = self.head(way, empties)?;
        bytes.append(&mut hunks);
        Some(PartPatch { bytes, bare })
    }

    /// The lines above the hunks.
    fn head(&self, way: Way, empties: bool) -> Option<Vec<u8>> {
        // Which side has no file.
        let (missing, wanted) = match way {
            Way::Stage => (Edit::Added, Edit::Deleted),
            Way::Unstage => (Edit::Deleted, Edit::Added),
        };
        let mode = match self.mode? {
            Mode::File => "100644",
            Mode::Program => "100755",
            Mode::Link | Mode::Submodule => return None,
        };
        let path = self.path.with_slashes();
        let [old, new] = [b"a/", b"b/"].map(|side| quoted::write(&[side, &path[..]].concat()));
        let nothing = b"/dev/null".to_vec();
        let (event, from, to) = if self.edit == missing {
            (format!("new file mode {mode}\n"), &nothing, &new)
        } else if self.edit == wanted && empties {
            (format!("deleted file mode {mode}\n"), &old, &nothing)
        } else {
            (String::new(), &old, &new)
        };
        let head: [&[u8]; 11] = [
            b"diff --git ",
            &old,
            b" ",
            &new,
            b"\n",
            event.as_bytes(),
            b"--- ",
            from,
            b"\n+++ ",
            to,
            b"\n",
        ];
        Some(head.concat())
    }
}

struct Part<'a> {
    patch: &'a Patch,
    /// Knows which lines are versions of each other.
    sheet: Sheet,
    /// Those of all hunks.
    lines: Vec<&'a Line>,
    way: Way,
    chosen: &'a BTreeSet<usize>,
}

impl<'a> Part<'a> {
    /// What happens in a hunk, in the order of what will be in the index.
    fn entries(&self, changes: &[Change]) -> Vec<Entry<'a>> {
        let mut entries = Vec::new();
        for change in changes {
            let same = change.same.clone();
            entries.extend(same.filter_map(|line| self.entry(line, Fate::Stays)));
            let (mut here, mut there) = match self.way {
                Way::Stage => (change.removed.clone(), change.added.clone()),
                Way::Unstage => (change.added.clone(), change.removed.clone()),
            };
            // A line that was changed is replaced in its place, and not after others that
            // were not chosen.
            while let Some((line, partner)) = self.next_pair(&here) {
                self.join(here.start..line, there.start..partner, &mut entries);
                self.join(line..line + 1, partner..partner + 1, &mut entries);
                (here.start, there.start) = (line + 1, partner + 1);
            }
            self.join(here, there, &mut entries);
        }
        with_breaks(entries)
    }

    /// The next line that is there in another version.
    fn next_pair(&self, here: &Range<usize>) -> Option<(usize, usize)> {
        let partner = |line: usize| Some((line, self.sheet.lines.get(line)?.partner?));
        here.clone().find_map(partner)
    }

    /// Puts the lines that come where the first one goes. If none does, they follow.
    fn join(&self, here: Range<usize>, there: Range<usize>, entries: &mut Vec<Entry<'a>>) {
        let there = there.filter(|line| self.chosen.contains(line));
        let mut come = there.filter_map(|line| self.entry(line, Fate::Comes));
        for line in here {
            if self.chosen.contains(&line) {
                entries.extend(self.entry(line, Fate::Goes));
                entries.extend(come.by_ref());
            } else {
                entries.extend(self.entry(line, Fate::Stays));
            }
        }
        entries.extend(come);
    }

    fn entry(&self, line: usize, fate: Fate) -> Option<Entry<'a>> {
        let line = *self.lines.get(line)?;
        let ended = line.ended;
        Some(Entry { line, fate, ended })
    }

    fn write(&self, entry: &Entry<'_>, to: &mut Vec<u8>) {
        to.push(match entry.fate {
            Fate::Stays => b' ',
            Fate::Goes => b'-',
            Fate::Comes => b'+',
        });
        to.extend_from_slice(self.patch.text(entry.line));
        to.push(b'\n');
        if !entry.ended {
            to.extend_from_slice(b"\\ No newline at end of file\n");
        }
    }
}

/// Only the last line can lack its line break. One that is followed by another now gets
/// it, or both would become one line.
fn with_breaks(entries: Vec<Entry<'_>>) -> Vec<Entry<'_>> {
    let last = entries.iter().rposition(|entry| entry.fate != Fate::Goes);
    let mut mended = Vec::with_capacity(entries.len() + 1);
    for (place, entry) in entries.into_iter().enumerate() {
        let is_followed = last.is_some_and(|last| place < last);
        let ended = Entry {
            fate: Fate::Comes,
            ended: true,
            ..entry
        };
        match entry.fate {
            Fate::Stays if is_followed && !entry.ended => {
                let fate = Fate::Goes;
                mended.extend([Entry { fate, ..entry }, ended]);
            }
            Fate::Comes if is_followed => mended.push(ended),
            Fate::Stays | Fate::Goes | Fate::Comes => mended.push(entry),
        }
    }
    mended
}

/// The place of a hunk on one side. Without lines it is named after the line before.
fn span((first, count): (i64, usize)) -> String {
    let first = if count == 0 { first - 1 } else { first };
    format!("{first},{count}")
}
