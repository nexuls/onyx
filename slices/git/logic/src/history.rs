//! [`History`]: the commits of a repository, read as a stream.
//!
//! There can be hundreds of thousands of them. They arrive in [`Block`]s of a fixed
//! size, so that the first ones are on screen while git still looks for the rest.

use std::sync::Arc;
use std::thread;

use onyx_jobs::Control;

use crate::{GitError, Read, RepoPath, Repository};

mod commit;
mod records;

pub use commit::{Commit, Reference};
use records::Records;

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

/// Commits in a row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Block {
    /// The newest first.
    pub commits: Vec<Commit>,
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
    let mut records = Records::default();
    let mut blocks = Blocks::new(publish);
    let mut understood = Ok(());
    repository.stream(&Read::History(of), control, |chunk| {
        if chunk.is_empty() {
            blocks.publish();
        } else if understood.is_ok() {
            understood = records.push(chunk, |commit| blocks.push(commit));
        }
    })?;
    blocks.publish();
    understood.and_then(|()| records.finish())
}

/// Puts commits into blocks.
struct Blocks<'a, F> {
    publish: &'a mut F,
    place: usize,
    block: Block,
    /// How much of the block is known elsewhere.
    published: usize,
}

impl<'a, F: FnMut(Part)> Blocks<'a, F> {
    fn new(publish: &'a mut F) -> Self {
        Self {
            publish,
            place: 0,
            block: Block::default(),
            published: 0,
        }
    }

    fn push(&mut self, commit: Commit) {
        self.block.commits.push(commit);
        if self.block.commits.len() == BLOCK {
            let full = std::mem::take(&mut self.block);
            (self.publish)(Part::Block(self.place, full.into()));
            self.place += 1;
            self.published = 0;
        }
    }

    /// Hands over the last block, if it has grown.
    fn publish(&mut self) {
        if self.block.commits.len() > self.published {
            self.published = self.block.commits.len();
            let block = Arc::new(self.block.clone());
            (self.publish)(Part::Block(self.place, block));
        }
    }
}

#[cfg(test)]
mod tests;
