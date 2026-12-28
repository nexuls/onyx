//! [`Sheet`]: the changed lines of a file, ready to be drawn.
//!
//! Everything that takes long for a large file is done here, once and off the UI
//! thread: decoding the text, finding the line that a removed one became, and
//! comparing the words of both.

use std::ops::Range;
use std::sync::Arc;

use super::shown::{LineEnds, TAB, shown, shown_with};
use super::words::{Differences, differences};
use super::{Line, Patch, Side};

/// Lines in a row that changed are compared each with each, up to this many pairs.
const MOST_PAIRS: usize = 1_024;

/// The changed lines of a file, ready to be drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    /// The lines of all hunks.
    pub lines: Vec<SheetLine>,
    /// Where they belong to.
    pub hunks: Vec<SheetHunk>,
    /// How wide its tabs are.
    pub tab: usize,
}

/// A run of lines without gaps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetHunk {
    /// Which lines of the sheet.
    pub lines: Range<usize>,
    /// The line that git shows to say where this is. Often empty.
    pub heading: Arc<str>,
}

/// A line as it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetLine {
    /// Which file has it.
    pub side: Side,
    /// Whether a line break follows.
    pub ended: bool,
    /// What to show, without signs that nobody would see.
    pub text: Arc<str>,
    /// Which parts of the text differ from the other version of the line.
    pub differences: Vec<Range<usize>>,
    /// The other version of a line that was changed. The place of an added line for a
    /// removed one, and the other way round.
    pub partner: Option<usize>,
}

impl Sheet {
    /// Prepares the lines of a file. Takes a while for a large one.
    #[must_use]
    pub fn new(patch: &Patch) -> Self {
        Self::with_tab(patch, TAB)
    }

    /// The same with tabs that go on to the next multiple of `tab`, which is not zero.
    #[must_use]
    pub fn with_tab(patch: &Patch, tab: usize) -> Self {
        let ends = line_ends(patch);
        let mut lines = Vec::new();
        let mut hunks = Vec::new();
        for hunk in patch.hunks() {
            let first = lines.len();
            lines.extend(hunk.lines.iter().map(|line| SheetLine {
                side: line.side,
                ended: line.ended,
                text: shown_with(patch.text(line), ends, tab).into(),
                differences: Vec::new(),
                partner: None,
            }));
            hunks.push(SheetHunk {
                lines: first..lines.len(),
                heading: shown(patch.heading(hunk), LineEnds::Alike).into(),
            });
        }
        let mut sheet = Self { lines, hunks, tab };
        for hunk in 0..sheet.hunks.len() {
            for change in sheet.changes(hunk) {
                sheet.find_partners(&change);
            }
        }
        sheet
    }

    /// The runs of removed and added lines in a hunk.
    pub(super) fn changes(&self, hunk: usize) -> Vec<Change> {
        let mut changes = Vec::new();
        let hunk = self.hunks[hunk].lines.clone();
        let mut at = hunk.start;
        let mut skip = |wanted: fn(&Side) -> bool| {
            let rest = self.lines[at..hunk.end].iter();
            let from = at;
            at += rest.take_while(|line| wanted(&line.side)).count();
            from..at
        };
        loop {
            let same = skip(|side| matches!(side, Side::Both { .. }));
            let removed = skip(|side| matches!(side, Side::Old(_)));
            let added = skip(|side| matches!(side, Side::New(_)));
            if same.is_empty() && removed.is_empty() && added.is_empty() {
                return changes;
            }
            changes.push(Change {
                same,
                removed,
                added,
            });
        }
    }

    fn find_partners(&mut self, change: &Change) {
        let (removed, added) = (change.removed.clone(), change.added.clone());
        // Too many to look for the best ones. If a word was replaced everywhere, they
        // still stand in the same order.
        let in_order = removed.len() * added.len() > MOST_PAIRS;
        let mut next = added.start;
        for old in removed.clone() {
            let candidates = if in_order {
                let at = added.start + (old - removed.start);
                at..added.end.min(at + 1)
            } else {
                next..added.end
            };
            let text = &self.lines[old].text;
            let mut candidates =
                candidates.filter_map(|new| Some((new, differences(text, &self.lines[new].text)?)));
            if let Some((new, found)) = candidates.next() {
                next = new + 1;
                self.join(old, new, found);
            }
        }
    }

    fn join(&mut self, old: usize, new: usize, found: Differences) {
        for (line, partner, differences) in [(old, new, found.old), (new, old, found.new)] {
            self.lines[line].partner = Some(partner);
            self.lines[line].differences = differences;
        }
    }
}

/// Lines that stayed, then those that were removed, then those that were added.
pub(super) struct Change {
    pub(super) same: Range<usize>,
    pub(super) removed: Range<usize>,
    pub(super) added: Range<usize>,
}

fn line_ends(patch: &Patch) -> LineEnds {
    let lines = patch.hunks().iter().flat_map(|hunk| &hunk.lines);
    let has_return = |line: &Line| patch.text(line).ends_with(b"\r");
    // The last line of a file has no line break that could differ.
    if lines.filter(|line| line.ended).all(has_return) {
        LineEnds::Alike
    } else {
        LineEnds::Mixed
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::sheet;
    use super::*;

    /// What stands in the lines, with the place of the partner.
    fn partners(sheet: &Sheet) -> Vec<(&str, Option<usize>)> {
        let lines = sheet.lines.iter();
        lines.map(|line| (&*line.text, line.partner)).collect()
    }

    #[test]
    fn changed_lines_find_each_other() {
        let sheet = sheet(
            "@@ -1,3 +1,4 @@ fn f()\n same\n-let a = 1;\n-let b = 2;\n+// new\n+let a = 10;\n+let b = 20;\n",
        );
        assert_eq!(
            partners(&sheet),
            [
                ("same", None),
                ("let a = 1;", Some(4)),
                ("let b = 2;", Some(5)),
                ("// new", None),
                ("let a = 10;", Some(1)),
                ("let b = 20;", Some(2)),
            ]
        );
        assert_eq!(sheet.lines[4].differences, [Range { start: 8, end: 10 }]);
        assert_eq!(&*sheet.hunks[0].heading, "fn f()");
    }

    #[test]
    fn many_lines_are_paired_in_their_order() {
        let count = 200;
        let lines = |start: &str| -> String {
            let numbers = 0..count;
            numbers
                .flat_map(|line| {
                    [
                        start.to_owned(),
                        line.to_string(),
                        "
"
                        .to_owned(),
                    ]
                })
                .collect()
        };
        let text = format!(
            "@@ -1,{count} +1,{count} @@\n{}{}",
            lines("-one is "),
            lines("+two is ")
        );
        let sheet = sheet(&text);
        assert!((0..count).all(|line| sheet.lines[line].partner == Some(line + count)));
    }

    #[test]
    fn a_new_kind_of_line_break_is_shown() {
        let only = sheet("@@ -1 +1 @@\n-one\n+one\r\n");
        assert_eq!(partners(&only), [("one", Some(1)), ("one␍", Some(0))]);
        let all = sheet("@@ -1 +1 @@\n-one a\r\n+one b\r\n");
        assert_eq!(&*all.lines[0].text, "one a");
    }
}
