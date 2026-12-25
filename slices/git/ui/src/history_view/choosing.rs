//! Which commit is chosen, and how the keys move on from it.

use gpui_kit::{Context, ScrollStrategy};
use onyx_git::CommitId;
use onyx_ui::ActiveStrata as _;
use onyx_ui::tokens::RowSizes as _;

use super::{HistoryEvent, HistoryView};

impl HistoryView {
    /// Chooses a commit, which may not have arrived yet.
    pub fn choose(&mut self, id: CommitId, cx: &mut Context<Self>) {
        self.chosen = Some(id);
        self.show_chosen();
        cx.notify();
    }

    pub(super) fn show_chosen(&self) {
        let position = self.chosen.as_ref().and_then(|id| self.position(id));
        if let Some(position) = position {
            self.scroll
                .scroll_to_item(position, ScrollStrategy::Nearest);
        }
    }

    pub(super) fn open_chosen(&self, cx: &mut Context<Self>) {
        // A search may have left it out.
        let chosen = self.chosen.as_ref();
        if let Some(id) = chosen.filter(|id| self.position(id).is_some()) {
            cx.emit(HistoryEvent::Opened(id.clone()));
        }
    }

    /// Makes sure that the keys have something to act on.
    pub(super) fn choose_something(&mut self, cx: &mut Context<Self>) {
        self.step(0, cx);
    }

    pub(super) fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let now = self.chosen.as_ref().and_then(|id| self.position(id));
        // The first step lands on the first commit.
        self.go_to(now.map_or(0, |now| now.saturating_add_signed(by)), cx);
    }

    /// Chooses a commit by its place, or the last one if there are not so many.
    pub(super) fn go_to(&mut self, position: usize, cx: &mut Context<Self>) {
        let position = position.min(self.count().saturating_sub(1));
        if let Some(commit) = self.commit(position) {
            self.chosen = Some(commit.id.clone());
            self.scroll
                .scroll_to_item(position, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    /// How many commits fit, less one that stays in sight.
    pub(super) fn page(&self, cx: &Context<Self>) -> isize {
        let height = self.scroll.0.borrow().base_handle.bounds().size.height;
        #[expect(clippy::cast_possible_truncation, reason = "no screen is that high")]
        let rows = (height / cx.strata().density.row_height()) as isize;
        (rows - 1).max(1)
    }
}
