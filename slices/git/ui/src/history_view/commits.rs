//! [`Commits`]: what has arrived of a history.

use std::ops::Range;
use std::sync::Arc;

use onyx_git::{BLOCK, Block, Commit, CommitId, GraphRow, Search};

/// Blocks of commits. All but the last one are full, so that the place of a commit
/// says in which block it is.
#[derive(Clone, Debug, Default)]
pub(super) struct Commits(Vec<Arc<Block>>);

impl Commits {
    /// Takes a new block, or the last one again after it has grown.
    pub(super) fn put(&mut self, place: usize, block: Arc<Block>) {
        self.0.truncate(place);
        self.0.push(block);
    }

    pub(super) fn count(&self) -> usize {
        let last = self.0.last().map_or(0, |block| block.commits.len());
        self.0.len().saturating_sub(1) * BLOCK + last
    }

    pub(super) fn get(&self, row: usize) -> Option<&Commit> {
        self.0.get(row / BLOCK)?.commits.get(row % BLOCK)
    }

    /// The place of a commit. Quick enough for a key, but not for each frame.
    pub(super) fn row_of(&self, id: &CommitId) -> Option<usize> {
        self.iter().position(|commit| commit.id == *id)
    }

    /// The places of all commits that a search finds. Not for the UI thread.
    pub(super) fn find(&self, search: &Search) -> Vec<usize> {
        let commits = self.iter().enumerate();
        let found = commits.filter(|(_, commit)| search.finds(commit));
        found.map(|(row, _)| row).collect()
    }

    /// Commits in sight, with their part of the graph if there is one.
    pub(super) fn rows(&self, range: Range<usize>) -> Vec<(usize, &Commit, Option<GraphRow>)> {
        let blocks = self.0.iter().enumerate();
        let blocks = blocks
            .skip(range.start / BLOCK)
            .take_while(|(place, _)| place * BLOCK < range.end);
        let rows = blocks.flat_map(|(place, block)| {
            let mut graph = block.graph().map(Vec::into_iter);
            block.commits.iter().enumerate().map(move |(row, commit)| {
                let graph = graph.as_mut().and_then(Iterator::next);
                (place * BLOCK + row, commit, graph)
            })
        });
        rows.filter(|(row, ..)| range.contains(row)).collect()
    }

    fn iter(&self) -> impl Iterator<Item = &Commit> {
        self.0.iter().flat_map(|block| &block.commits)
    }
}
