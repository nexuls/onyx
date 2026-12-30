//! [`Insight`]: what the commits of a repository tell about it (GIT-15).
//!
//! Everything is read once, on a thread of its own, and kept in a small form. A [`Report`]
//! for a time or a person is then counted from memory, so choosing another one asks git
//! nothing. It counts the commits that led to what is checked out.

use std::ops::Range;

use crate::{CommitId, RepoPath};

mod contents;
mod day;
mod gathering;
mod language;
mod noise;
mod people;
mod record;
mod report;
#[cfg(test)]
mod tests;
mod timeline;

pub use contents::Spoken;
pub use day::Day;
pub use gathering::{Gathered, Gathering};
pub use language::{Kind, Language};
pub use people::Person;
pub use report::{Contribution, Hotspot, Report, Scope, Totals, Worked};
pub use timeline::{Bucket, Timeline};

/// The commits of a repository, in a form that is quick to count.
#[derive(Debug)]
pub struct Insight {
    tip: CommitId,
    people: Vec<Person>,
    /// The newest first.
    entries: Vec<Entry>,
    touches: Vec<Touch>,
    files: Vec<File>,
    /// What is in the files now, the largest language first.
    languages: Vec<Spoken>,
}

/// A file that some commit changed.
#[derive(Clone, Debug)]
struct File {
    /// Its newest name.
    path: RepoPath,
    language: Language,
    /// Whether there still is such a text.
    is_there: bool,
}

/// A commit.
#[derive(Clone, Debug)]
struct Entry {
    /// Its place among the people.
    person: usize,
    /// Where its author lived, since nobody works at night because of a time zone.
    day: Day,
    hour: u8,
    is_merge: bool,
    /// Who made the pull request that came with it, if one did.
    pull_request: Option<usize>,
    /// Its places among the touches.
    touches: Range<usize>,
}

/// What a commit did to a file.
#[derive(Clone, Copy, Debug)]
struct Touch {
    file: usize,
    lines: Lines,
}

/// Lines that came and went.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    /// New ones.
    pub added: u64,
    /// Those that are gone. A changed line is in both.
    pub removed: u64,
}

impl std::ops::AddAssign for Lines {
    fn add_assign(&mut self, other: Self) {
        self.added += other.added;
        self.removed += other.removed;
    }
}

impl Insight {
    /// The commit that all of this leads to.
    #[must_use]
    pub const fn tip(&self) -> &CommitId {
        &self.tip
    }

    /// Everybody who wrote a commit. Their places are what other values call a person.
    #[must_use]
    pub fn people(&self) -> &[Person] {
        &self.people
    }

    /// The languages of the files as they are now, the one with most lines first.
    #[must_use]
    pub fn languages(&self) -> &[Spoken] {
        &self.languages
    }

    /// Counts what is in a scope. `today` is where its time ends. Takes a moment in large
    /// repositories, so it belongs on another thread than the one that draws.
    #[must_use]
    pub fn report(&self, scope: Scope, today: Day) -> Report {
        Report::new(self, scope, today)
    }
}
