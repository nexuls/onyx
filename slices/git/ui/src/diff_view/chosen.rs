//! [`Chosen`]: lines of a file, chosen in one or more runs.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use std::sync::Arc;

use onyx_git::{FileDiff, Pair, Row};

use super::file::Lines;

/// Lines of one file.
#[derive(Clone, Debug)]
pub(super) struct Chosen {
    /// The very same one, since another version has other lines.
    file: Arc<FileDiff>,
    /// What was chosen before the latest run of rows.
    before: BTreeMap<usize, Sides>,
    run: Run,
}

/// Rows in one go.
#[derive(Clone, Copy, Debug)]
struct Run {
    half: Half,
    /// The row where the mouse went down, and where it is now.
    from: usize,
    to: usize,
    does: Does,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    Choose,
    Forget,
}

/// Which part of a row is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Half {
    /// All of it.
    Whole,
    Old,
    New,
}

/// Whether the old side of a row is chosen, and the new one.
#[derive(Clone, Copy, Debug, Default)]
struct Sides {
    old: bool,
    new: bool,
}

impl Run {
    fn rows(&self) -> RangeInclusive<usize> {
        self.from.min(self.to)..=self.from.max(self.to)
    }
}

impl Chosen {
    pub(super) fn new(file: &Arc<FileDiff>, half: Half, row: usize) -> Self {
        Self {
            file: Arc::clone(file),
            before: BTreeMap::new(),
            run: Run {
                half,
                from: row,
                to: row,
                does: Does::Choose,
            },
        }
    }

    fn sides(&self, row: usize) -> Sides {
        let mut sides = self.before.get(&row).copied().unwrap_or_default();
        if self.run.rows().contains(&row) {
            let chosen = self.run.does == Does::Choose;
            if self.run.half != Half::New {
                sides.old = chosen;
            }
            if self.run.half != Half::Old {
                sides.new = chosen;
            }
        }
        sides
    }

    /// Begins another run, and keeps what there is. One that begins at a chosen line
    /// takes lines away.
    pub(super) fn go_on(&mut self, half: Half, row: usize) {
        self.before = self.rows().map(|row| (row, self.sides(row))).collect();
        let sides = self.sides(row);
        let is_chosen = match half {
            Half::Whole => sides.old && sides.new,
            Half::Old => sides.old,
            Half::New => sides.new,
        };
        let does = if is_chosen {
            Does::Forget
        } else {
            Does::Choose
        };
        self.run = Run {
            half,
            from: row,
            to: row,
            does,
        };
    }

    fn rows(&self) -> impl Iterator<Item = usize> + use<> {
        let rows: BTreeSet<_> = self.before.keys().copied().chain(self.run.rows()).collect();
        rows.into_iter()
    }

    /// Moves the end of the latest run.
    pub(super) const fn go_to(&mut self, row: usize) {
        self.run.to = row;
    }

    /// Where the latest run ends, and on which side it is.
    pub(super) const fn end(&self) -> (usize, Half) {
        (self.run.to, self.run.half)
    }

    pub(super) fn is_in(&self, file: &Arc<FileDiff>) -> bool {
        Arc::ptr_eq(file, &self.file)
    }

    /// What is chosen in a row of a file.
    pub(super) fn part_of(&self, file: &Arc<FileDiff>, row: usize) -> Option<Half> {
        let sides = self.is_in(file).then(|| self.sides(row))?;
        match (sides.old, sides.new) {
            (true, true) => Some(Half::Whole),
            (true, false) => Some(Half::Old),
            (false, true) => Some(Half::New),
            (false, false) => None,
        }
    }

    /// The chosen lines with their rows, by their place in the sheet.
    pub(super) fn lines(&self, lines: &Lines) -> BTreeMap<usize, usize> {
        let rows = self.rows().filter_map(|row| {
            let Sides { old, new } = self.sides(row);
            let (left, right) = match *lines.rows.get(row)? {
                Row::Hunk(_) => (None, None),
                Row::Line(line) => (None, (old || new).then_some(line)),
                Row::Pair(Pair::Old(line)) => (old.then_some(line), None),
                Row::Pair(Pair::New(line)) => (None, new.then_some(line)),
                Row::Pair(Pair::Both {
                    old: left,
                    new: right,
                }) => (old.then_some(left), new.then_some(right)),
            };
            Some(
                [left, right]
                    .into_iter()
                    .flatten()
                    .map(move |line| (line, row)),
            )
        });
        rows.flatten().collect()
    }
}
