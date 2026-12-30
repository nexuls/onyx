//! [`History`]: the commits of a repository, read as a stream.
//!
//! There can be hundreds of thousands of them. They arrive in [`Block`]s of a fixed
//! size, so that the first ones are on screen while git still looks for the rest.
//! What only a few rows need, such as the lines of the graph, is worked out when
//! they are drawn.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use onyx_jobs::Control;

use crate::{GitError, Read, RepoPath, Repository};

mod commit;
mod details;
mod hue;
mod lanes;
mod records;
mod search;
mod stranded;

pub(crate) use commit::parse_time;
pub use commit::{Commit, Reference};
pub use details::{Committer, Details};
pub use hue::{Hue, Owner};
use lanes::Lanes;
pub use lanes::{GraphRow, Line as GraphLine, Passing};
use records::{Names, Records};
pub use search::Search;

/// Which commits to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryOf {
    /// Those that any branch or tag leads to, also branches of a server.
    AllBranches,
    /// Those that led to what is checked out.
    CurrentBranch,
    /// Those of the current branch that changed something in a folder.
    Folder(RepoPath),
    /// Those of the current branch that changed a file, also under its older names.
    File(RepoPath),
}

/// So many commits are in each block but the last.
pub const BLOCK: usize = 256;

/// A block that is not full is handed over this often while it grows.
const PULSE: Duration = Duration::from_millis(50);

/// Commits in a row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Block {
    /// The newest first.
    pub commits: Vec<Commit>,
    /// The graph above the first one. There is none for a folder or a file, whose
    /// commits are not next to each other.
    before: Option<Lanes>,
    /// How many columns its graph has.
    pub width: usize,
}

impl Block {
    /// The rows of its graph, one for each commit. Quick enough for each frame.
    #[must_use]
    pub fn graph(&self) -> Option<Vec<GraphRow>> {
        let mut lanes = self.before.clone()?;
        let rows = self.commits.iter().map(|commit| lanes.step(commit));
        Some(rows.collect())
    }
}

/// News about a history.
#[derive(Debug)]
pub enum Part {
    /// The block at this place, counted from zero. The last one comes again whenever
    /// it has grown.
    Block(usize, Arc<Block>),
    /// There is nothing more, or the rest could not be read.
    End(Result<(), GitError>),
}

/// A history that is being read. Dropping it ends a git that is running.
#[derive(Debug)]
pub struct History(Control);

impl History {
    /// Reads a history on a thread of its own. `publish` is called there.
    pub fn start(
        repository: Repository,
        of: HistoryOf,
        mut publish: impl FnMut(Part) + Send + 'static,
    ) -> Self {
        let control = Control::default();
        let job = control.clone();
        let thread = thread::Builder::new().name("git history".into());
        let started = thread.spawn(move || {
            let result = read(&repository, of, &job, &mut publish);
            publish(Part::End(result));
        });
        if let Err(error) = started {
            log::error!("could not start a thread to read a history: {error}");
        }
        Self(control)
    }
}

impl Drop for History {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

fn read(
    repository: &Repository,
    of: HistoryOf,
    control: &Control,
    publish: &mut impl FnMut(Part),
) -> Result<(), GitError> {
    let lanes = match of {
        HistoryOf::AllBranches | HistoryOf::CurrentBranch => Some(Lanes::default()),
        HistoryOf::Folder(_) | HistoryOf::File(_) => None,
    };
    let names = match of {
        HistoryOf::File(_) => Names::Follow,
        HistoryOf::AllBranches | HistoryOf::CurrentBranch | HistoryOf::Folder(_) => Names::Absent,
    };
    let mut records = Records::with(names);
    let mut blocks = Blocks::new(lanes, publish);
    let mut understood = Ok(());
    repository.stream(&Read::History(of), control, |chunk| {
        if chunk.is_empty() {
            blocks.publish();
        } else if understood.is_ok() {
            understood = records.push(chunk, |commit| blocks.push(commit));
            // The commits of a file come one by one, and never pause for long.
            if blocks.last.is_none_or(|last| last.elapsed() > PULSE) {
                blocks.publish();
            }
        }
    })?;
    let result = understood.and_then(|()| records.finish(|commit| blocks.push(commit)));
    blocks.publish();
    result
}

/// Puts commits into blocks.
struct Blocks<'a, F> {
    publish: &'a mut F,
    place: usize,
    block: Block,
    /// The graph below the last commit.
    lanes: Option<Lanes>,
    /// How much of the block is known elsewhere.
    published: usize,
    /// When something was handed over.
    last: Option<Instant>,
}

impl<'a, F: FnMut(Part)> Blocks<'a, F> {
    fn new(lanes: Option<Lanes>, publish: &'a mut F) -> Self {
        Self {
            publish,
            place: 0,
            block: Block {
                before: lanes.clone(),
                ..Block::default()
            },
            lanes,
            published: 0,
            last: None,
        }
    }

    fn push(&mut self, commit: Commit) {
        if let Some(lanes) = &mut self.lanes {
            let row = lanes.step(&commit);
            self.block.width = self.block.width.max(row.width());
        }
        self.block.commits.push(commit);
        if self.block.commits.len() == BLOCK {
            let next = Block {
                before: self.lanes.clone(),
                ..Block::default()
            };
            let full = std::mem::replace(&mut self.block, next);
            (self.publish)(Part::Block(self.place, full.into()));
            self.place += 1;
            self.published = 0;
            self.last = Some(Instant::now());
        }
    }

    /// Hands over the last block, if it has grown.
    fn publish(&mut self) {
        if self.block.commits.len() > self.published {
            self.published = self.block.commits.len();
            self.last = Some(Instant::now());
            let block = Arc::new(self.block.clone());
            (self.publish)(Part::Block(self.place, block));
        }
    }
}

#[cfg(test)]
mod tests;
