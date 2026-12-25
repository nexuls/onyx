//! [`Lanes`]: the lines of the graph, from one commit to the next.
//!
//! Commits come from top to bottom, and none after its parents. A lane is a column in
//! which a line runs down to a commit that is still to come. The commit then takes
//! the place of the line, and its own lines go on from there to its parents.
//!
//! A lane never moves to another column, and goes on from a commit to its first parent.
//! So a branch is one straight line, however many others leave it or come back. Several
//! lanes can lead to the same commit, and end there.

use super::Commit;
use crate::CommitId;

/// So many colours tell lines apart: as many as a theme has for places.
const HUES: u8 = 5;

/// One of a few colours. Which one is up to the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Hue(u8);

impl Hue {
    /// All of them.
    pub const COUNT: usize = HUES as usize;

    /// Its place among all.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// A line in a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(missing_docs, reason = "the names say everything")]
pub struct Line {
    pub column: usize,
    pub hue: Hue,
}

/// What the graph shows beside one commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphRow {
    /// The commit.
    pub dot: Line,
    /// Lines that come down to it, each from its own column. If there are none,
    /// nothing was made from it yet.
    pub from_above: Vec<Line>,
    /// Lines that run through, from top to bottom.
    pub passing: Vec<Line>,
    /// Lines from the commit down to its parents. The column is that at the bottom. If
    /// a line passes there, both are one from then on.
    pub parents: Vec<Line>,
}

impl GraphRow {
    /// How many columns it needs.
    #[must_use]
    pub fn width(&self) -> usize {
        let lines = self
            .from_above
            .iter()
            .chain(&self.passing)
            .chain(&self.parents);
        let last = lines.map(|line| line.column).max();
        last.unwrap_or(0).max(self.dot.column) + 1
    }
}

/// The lines between two commits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Lanes {
    columns: Vec<Option<Lane>>,
    /// The colour to try first for a new line.
    next: Hue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Lane {
    /// The commit at its end.
    to: CommitId,
    hue: Hue,
}

impl Lanes {
    /// Goes on to the next commit.
    pub(super) fn step(&mut self, commit: &Commit) -> GraphRow {
        let (from_above, passing) = self.lines_around(&commit.id);
        // The first one is most likely the main branch.
        let dot = from_above.first().copied().unwrap_or_else(|| Line {
            column: self.free(),
            hue: self.next_hue(),
        });
        // The columns of the others stay taken for the moment. A line to a parent in one
        // of them would look as if it had nothing to do with the commit.
        let mut parents = commit.parents.iter();
        let first = parents.next().map(|parent| self.put(dot, parent));
        let merged = parents.map(|parent| self.line_to(parent));
        let parents = first.into_iter().chain(merged).collect();
        for lane in &mut self.columns {
            if lane.as_ref().is_some_and(|lane| lane.to == commit.id) {
                *lane = None;
            }
        }
        while self.columns.last().is_some_and(Option::is_none) {
            self.columns.pop();
        }
        GraphRow {
            dot,
            from_above,
            passing,
            parents,
        }
    }

    /// The lines that lead to a commit, and all others.
    fn lines_around(&self, id: &CommitId) -> (Vec<Line>, Vec<Line>) {
        let (mut to_it, mut others) = (Vec::new(), Vec::new());
        for (column, lane) in self.columns.iter().enumerate() {
            if let Some(Lane { to, hue }) = lane {
                let lines = if to == id { &mut to_it } else { &mut others };
                lines.push(Line { column, hue: *hue });
            }
        }
        (to_it, others)
    }

    /// A line to something that was merged. It joins one that leads there already.
    fn line_to(&mut self, parent: &CommitId) -> Line {
        let known = self.lines_around(parent).0.first().copied();
        known.unwrap_or_else(|| {
            let line = Line {
                column: self.free(),
                hue: self.next_hue(),
            };
            self.put(line, parent)
        })
    }

    fn put(&mut self, line: Line, to: &CommitId) -> Line {
        if self.columns.len() <= line.column {
            self.columns.resize(line.column + 1, None);
        }
        self.columns[line.column] = Some(Lane {
            to: to.clone(),
            hue: line.hue,
        });
        line
    }

    /// The first column without a line.
    fn free(&self) -> usize {
        let free = self.columns.iter().position(Option::is_none);
        free.unwrap_or(self.columns.len())
    }

    /// A colour that no line has at the moment, as long as there is one.
    fn next_hue(&mut self) -> Hue {
        let after = |hue: Hue, steps: u8| Hue((hue.0 + steps) % HUES);
        let in_use = |hue: &Hue| self.columns.iter().flatten().any(|lane| lane.hue == *hue);
        let mut hues = (0..HUES).map(|steps| after(self.next, steps));
        let hue = hues.find(|hue| !in_use(hue)).unwrap_or(self.next);
        self.next = after(hue, 1);
        hue
    }
}

#[cfg(test)]
mod tests;
