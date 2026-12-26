//! [`Lanes`]: the lines of the graph, from one commit to the next.
//!
//! Commits come from top to bottom, and none after its parents. A lane is a column in
//! which a line runs down to a commit that is still to come. The commit then takes
//! the place of the line, and its own lines go on from there to its parents.
//!
//! The lanes work as in the graph of VS Code (`scmHistory.ts`, MIT License). No column is
//! ever empty: when a line ends, those to its right move over, so the graph stays narrow. A
//! commit goes straight on to its first parent, and lines to other parents begin at the
//! right. Several lanes can lead to the same commit, and end there.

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

/// A line that runs past a commit, from the top of the row to its bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passing {
    /// The column at the top.
    pub from: usize,
    /// The one at the bottom. It is further left if a line before it has ended.
    pub to: usize,
    /// Its colour.
    pub hue: Hue,
}

/// What the graph shows beside one commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphRow {
    /// The commit.
    pub dot: Line,
    /// Lines that come down to it, each from its own column. The first is right above it. If
    /// there are none, nothing was made from it yet.
    pub from_above: Vec<Line>,
    /// Lines that lead to other commits.
    pub passing: Vec<Passing>,
    /// Lines from the commit down to its parents. The column is that at the bottom. The
    /// first is right below it, and the others are to its right.
    pub parents: Vec<Line>,
}

impl GraphRow {
    /// How many columns it needs.
    #[must_use]
    pub fn width(&self) -> usize {
        let lines = self.from_above.iter().chain(&self.parents);
        let columns = lines.map(|line| line.column);
        // They never move to the right.
        let columns = columns.chain(self.passing.iter().map(|line| line.from));
        columns.max().unwrap_or(0).max(self.dot.column) + 1
    }
}

/// The lines between two commits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Lanes {
    columns: Vec<Lane>,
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
        let lanes = self.columns.iter().enumerate();
        let to_it = lanes.filter(|(_, lane)| lane.to == commit.id);
        let from_above: Vec<_> = to_it
            .map(|(column, lane)| Line {
                column,
                hue: lane.hue,
            })
            .collect();
        // The first one is most likely the main branch.
        let dot = from_above.first().copied().unwrap_or_else(|| Line {
            column: self.columns.len(),
            hue: self.next_hue(),
        });

        let mut parents = commit.parents.iter();
        let mut first = parents.next().map(|parent| Lane {
            to: parent.clone(),
            hue: dot.hue,
        });
        let first_line = first.as_ref().map(|_| dot);
        let mut passing = Vec::new();
        let before = std::mem::take(&mut self.columns);
        for (from, lane) in before.into_iter().enumerate() {
            if lane.to == commit.id {
                // All of them end here, and one goes on.
                self.columns.extend(first.take());
            } else {
                passing.push(Passing {
                    from,
                    to: self.columns.len(),
                    hue: lane.hue,
                });
                self.columns.push(lane);
            }
        }
        self.columns.extend(first);
        let merged = parents.map(|parent| self.line_to(parent));
        GraphRow {
            dot,
            from_above,
            passing,
            parents: first_line.into_iter().chain(merged).collect(),
        }
    }

    /// A new line to something that was merged. It has the colour of one that leads there
    /// already.
    fn line_to(&mut self, parent: &CommitId) -> Line {
        let known = self.columns.iter().find(|lane| lane.to == *parent);
        let hue = known.map(|lane| lane.hue);
        let line = Line {
            column: self.columns.len(),
            hue: hue.unwrap_or_else(|| self.next_hue()),
        };
        self.columns.push(Lane {
            to: parent.clone(),
            hue: line.hue,
        });
        line
    }

    /// A colour that no line has at the moment, as long as there is one.
    fn next_hue(&mut self) -> Hue {
        let after = |hue: Hue, steps: u8| Hue((hue.0 + steps) % HUES);
        let in_use = |hue: &Hue| self.columns.iter().any(|lane| lane.hue == *hue);
        let mut hues = (0..HUES).map(|steps| after(self.next, steps));
        let hue = hues.find(|hue| !in_use(hue)).unwrap_or(self.next);
        self.next = after(hue, 1);
        hue
    }
}

#[cfg(test)]
mod tests;
