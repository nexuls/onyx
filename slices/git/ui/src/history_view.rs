//! [`HistoryView`]: the commits of a repository below each other, with their graph.
//!
//! In a sidebar each commit has one line, and in a tab two. There can be
//! hundreds of thousands of commits, so only those in sight are drawn, and the
//! search runs off the UI thread.

use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, SharedString, Subscription,
    UniformListScrollHandle, Window, point,
};
use onyx_git::{Commit, CommitId, HistoryOf, RepoPath, Repository};

use self::commits::Commits;
use self::finding::Finding;
use self::peeking::Peeking;
use self::reading::Reading;
use crate::{Choice, Ground};

mod badges;
mod card;
mod choosing;
mod commits;
mod finding;
mod flight;
mod graph;
mod hues;
mod message;
mod peeking;
mod reading;
mod render;
mod row;
mod summary;
#[cfg(test)]
mod tests;
mod words;

/// Quicker answers never show that they are awaited.
const PATIENCE: Duration = Duration::from_millis(150);

/// The user chose a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEvent(pub CommitId, pub Choice);

/// The commits of a repository below each other.
pub struct HistoryView {
    /// What is on screen, or will be as soon as it is read.
    about: Option<(Repository, HistoryOf)>,
    commits: Commits,
    progress: Progress,
    reading: Option<Reading>,
    search: Entity<InputState>,
    finding: Option<Finding>,
    chosen: Option<CommitId>,
    scroll: UniformListScrollHandle,
    /// The list, without the search.
    focus: FocusHandle,
    _typing: Subscription,
    ground: Ground,
    peeking: Peeking,
}

/// How far the reading is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Progress {
    /// Not long enough to say so.
    Quietly,
    Long,
    Done,
    /// The words say why something is missing.
    Failed(SharedString),
}

impl EventEmitter<HistoryEvent> for HistoryView {}

impl Focusable for HistoryView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl HistoryView {
    /// A view that waits for a history.
    #[must_use]
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let typing = cx.subscribe_in(&search, window, |view, _, event, window, cx| match event {
            InputEvent::Change => view.find(cx),
            // On to the results.
            InputEvent::PressEnter { .. } => {
                window.focus(&view.focus, cx);
                view.choose_something(cx);
            }
            InputEvent::Focus | InputEvent::Blur => {}
        });
        Self {
            about: None,
            commits: Commits::default(),
            progress: Progress::Quietly,
            reading: None,
            search,
            finding: None,
            chosen: None,
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle().tab_stop(true),
            _typing: typing,
            ground: Ground::default(),
            peeking: Peeking::default(),
        }
    }

    /// For a view that lies on something else than a pane.
    #[must_use]
    pub const fn on(mut self, ground: Ground) -> Self {
        self.ground = ground;
        self
    }

    /// Which commits are shown.
    #[must_use]
    pub fn of(&self) -> Option<&HistoryOf> {
        self.about.as_ref().map(|(_, of)| of)
    }

    /// The commit that commands act on.
    #[must_use]
    pub const fn chosen(&self) -> Option<&CommitId> {
        self.chosen.as_ref()
    }

    /// Whether everything is on screen that will be, also what was searched for.
    #[must_use]
    pub fn is_settled(&self) -> bool {
        let found = self.finding.as_ref().is_none_or(Finding::is_done);
        self.reading.is_none() && found
    }

    /// What the file was called in a commit, if this is the history of one.
    pub(crate) fn path_in(&self, id: &CommitId) -> Option<RepoPath> {
        self.commits.get(self.commits.row_of(id)?)?.path.clone()
    }

    /// So many commits are in the list so far.
    #[must_use]
    pub fn count(&self) -> usize {
        match &self.finding {
            Some(finding) => finding.rows().len(),
            None => self.commits.count(),
        }
    }

    /// The place among all commits of one that is in the list.
    fn row(&self, position: usize) -> Option<usize> {
        match &self.finding {
            Some(finding) => finding.rows().get(position).copied(),
            None => Some(position),
        }
    }

    fn commit(&self, position: usize) -> Option<&Commit> {
        self.commits.get(self.row(position)?)
    }

    /// Where a commit is in the list.
    fn position(&self, id: &CommitId) -> Option<usize> {
        let row = self.commits.row_of(id)?;
        match &self.finding {
            // They are in the same order as all commits.
            Some(finding) => finding.rows().binary_search(&row).ok(),
            None => Some(row),
        }
    }

    /// The commit at the top, and how much of it is scrolled out. `None` at the start of
    /// the list, where new commits should come into sight.
    fn place(&self, cx: &App) -> Option<(CommitId, Pixels)> {
        let height = self.ground.commit(cx);
        let scrolled = -self.scroll.0.borrow().base_handle.offset().y;
        if scrolled < height {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "positive, and far below the limit"
        )]
        let position = (scrolled / height) as usize;
        let id = self.commit(position)?.id.clone();
        #[expect(clippy::cast_precision_loss, reason = "exact up to 16 million rows")]
        let rest = scrolled - height * position as f32;
        Some((id, rest))
    }

    /// Scrolls so that a place is at the top again, or else to the start.
    fn go_back_to(&self, place: Option<&(CommitId, Pixels)>, cx: &App) {
        let position = place.and_then(|(id, rest)| Some((self.position(id)?, *rest)));
        #[expect(clippy::cast_precision_loss, reason = "exact up to 16 million rows")]
        let top = position.map_or(Pixels::ZERO, |(position, rest)| {
            self.ground.commit(cx) * position as f32 + rest
        });
        let scroll = self.scroll.0.borrow();
        scroll.base_handle.set_offset(point(Pixels::ZERO, -top));
    }
}
