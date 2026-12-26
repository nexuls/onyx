//! Reads the lines of a file in a diff.
//!
//! A hunk says how many lines it has, and only that tells where it ends: a line of the
//! file can look like anything, also like the beginning of the next file.

use std::ops::Range;

use super::parse::Lines;
use super::{Content, Counts, Hunk, Line, Patch, Side};
use crate::CommitId;

/// The lines that one side of a hunk still has to bring.
struct Left {
    next: u32,
    lines: u32,
}

impl Left {
    /// The number of the first line. Without lines, git names the one before.
    const fn first(&self) -> u32 {
        if self.lines == 0 {
            self.next.saturating_add(1)
        } else {
            self.next
        }
    }

    fn take(&mut self) -> Option<u32> {
        self.lines = self.lines.checked_sub(1)?;
        let number = self.next;
        self.next = number.checked_add(1)?;
        Some(number)
    }
}

impl Patch {
    /// Reads all hunks up to the next file.
    pub(super) fn parse(lines: &mut Lines<'_>) -> Option<Self> {
        let from = lines.at();
        let mut hunks = Vec::new();
        let mut counts = Counts::default();
        while let Some(line) = lines.next_if(|line| line.starts_with(b"@@ ")) {
            hunks.push(hunk(line, lines, from, &mut counts)?);
        }
        Some(Self {
            bytes: lines.since(from).into(),
            hunks,
            counts,
        })
    }

    /// What git writes for a submodule are lines that name a commit.
    pub(super) fn into_submodule(self) -> Option<Content> {
        let (mut old, mut new) = (None, None);
        for line in self.hunks.iter().flat_map(|hunk| &hunk.lines) {
            let id = self.text(line).strip_prefix(b"Subproject commit ")?;
            // Files that are not committed there are not shown, but better be safe.
            let id = id.strip_suffix(b"-dirty").unwrap_or(id);
            let id = Some(CommitId::parse(id).ok()?);
            match line.side {
                Side::Old(_) => old = id,
                Side::New(_) => new = id,
                Side::Both { .. } => (old, new) = (id.clone(), id),
            }
        }
        Some(Content::Submodule { old, new })
    }
}

fn hunk(head: &[u8], lines: &mut Lines<'_>, from: usize, counts: &mut Counts) -> Option<Hunk> {
    let end = lines.at() - from - 1;
    // `@@ -1,2 +1,3 @@ fn main() {`
    let head = head.strip_prefix(b"@@ -")?;
    let close = head.windows(3).position(|bytes| bytes == b" @@")?;
    let mut sides = head[..close].split(|byte| *byte == b' ');
    let mut old = span(sides.next()?)?;
    let mut new = span(sides.next()?.strip_prefix(b"+")?)?;
    let heading = head[close + 3..].len();
    let space = usize::from(heading > 0);

    let mut hunk = Hunk {
        heading: end - heading + space..end,
        first_old: old.first(),
        first_new: new.first(),
        lines: Vec::new(),
    };
    while old.lines > 0 || new.lines > 0 {
        let start = lines.at() - from;
        let line = lines.next()?;
        let text = start + 1..start + line.len();
        let (side, text): (_, Range<usize>) = match line.first() {
            Some(b' ') => (both(&mut old, &mut new)?, text),
            // Some want no space at the end of a line, and git can leave it out.
            None => (both(&mut old, &mut new)?, start..start),
            Some(b'-') => (Side::Old(old.take()?), text),
            Some(b'+') => (Side::New(new.take()?), text),
            Some(_) => return None,
        };
        match side {
            Side::Old(_) => counts.removed += 1,
            Side::New(_) => counts.added += 1,
            Side::Both { .. } => {}
        }
        // `\ No newline at end of file`, in the language of the user.
        let ended = lines.next_if(|line| line.starts_with(b"\\ ")).is_none();
        hunk.lines.push(Line { side, ended, text });
    }
    Some(hunk)
}

fn both(old: &mut Left, new: &mut Left) -> Option<Side> {
    Some(Side::Both {
        old: old.take()?,
        new: new.take()?,
    })
}

/// `12,3` are three lines from the twelfth on. One line needs no number.
fn span(text: &[u8]) -> Option<Left> {
    let mut parts = std::str::from_utf8(text).ok()?.splitn(2, ',');
    Some(Left {
        next: parts.next()?.parse().ok()?,
        lines: parts.next().map_or(Ok(1), str::parse).ok()?,
    })
}
