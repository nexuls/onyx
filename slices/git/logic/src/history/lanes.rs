//! [`Lanes`]: the lines of the graph, from one commit to the next.
//!
//! Commits come from top to bottom, and none after its parents. A lane is a column in
//! which a line runs down to a commit that is still to come. The commit then takes
//! the place of the line, and its own lines go on from there to its parents.
//!
//! A lane never moves to another column, so that the eye can follow it. Two lines to
//! the same commit become one as early as possible. This keeps the graph narrow, and
//! means that at most one lane waits for a commit.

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
    /// Whether a line comes down to it. If not, nothing was made from it yet.
    pub from_above: bool,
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
        let lines = self.passing.iter().chain(&self.parents);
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
        let waiting = self.column_to(&commit.id);
        let column = waiting.unwrap_or_else(|| self.free());
        let lane = self.columns.get_mut(column).and_then(Option::take);
        let dot = Line {
            column,
            hue: lane.map_or_else(|| self.next_hue(), |lane| lane.hue),
        };
        let passing = self.columns.iter().enumerate();
        let passing = passing.filter_map(|(column, lane)| {
            let hue = lane.as_ref()?.hue;
            Some(Line { column, hue })
        });
        let passing = passing.collect();
        let parents = commit.parents.iter().enumerate();
        let parents = parents
            .map(|(place, parent)| self.line_to(parent, place, dot))
            .collect();
        while self.columns.last().is_some_and(Option::is_none) {
            self.columns.pop();
        }
        GraphRow {
            dot,
            from_above: waiting.is_some(),
            passing,
            parents,
        }
    }

    /// A line from a commit to one of its parents.
    fn line_to(&mut self, parent: &CommitId, place: usize, dot: Line) -> Line {
        // The first parent is what the branch was before, so its line goes on in the
        // same colour. The others are what was merged.
        let goes_on = place == 0;
        if let Some(column) = self.column_to(parent) {
            let known = self.columns[column].as_ref().map(|lane| lane.hue);
            let hue = known.filter(|_| !goes_on).unwrap_or(dot.hue);
            return Line { column, hue };
        }
        let (column, hue) = if goes_on {
            (dot.column, dot.hue)
        } else {
            (self.free(), self.next_hue())
        };
        if self.columns.len() <= column {
            self.columns.resize(column + 1, None);
        }
        self.columns[column] = Some(Lane {
            to: parent.clone(),
            hue,
        });
        Line { column, hue }
    }

    fn column_to(&self, id: &CommitId) -> Option<usize> {
        let mut columns = self.columns.iter();
        columns.position(|lane| lane.as_ref().is_some_and(|lane| lane.to == *id))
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
