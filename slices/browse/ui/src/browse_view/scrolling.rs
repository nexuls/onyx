//! Keeps the same rows in sight while files come and go.

use gpui_kit::{App, Pixels, ScrollStrategy, point, px};
use onyx_core::EntryName;

use super::BrowseView;

impl BrowseView {
    /// The first entry in the topmost visible line, unless the list is at its
    /// top, and how much of that line is scrolled out.
    pub(super) fn top_row(&self, cx: &App) -> Option<(EntryName, Pixels)> {
        let height = self.arrangement.line_height(cx);
        let scrolled = -self.scroll.0.borrow().base_handle.offset().y;
        if scrolled < height {
            return None;
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "positive, and far below the limit"
        )]
        let line = (scrolled / height) as usize;
        let row = self.rows()?.get(line * self.columns())?;
        #[allow(clippy::cast_precision_loss, reason = "exact up to 16 million lines")]
        let offset = scrolled - height * line as f32;
        Some((row.name.clone(), offset))
    }

    /// Puts the line of an entry at the top, scrolled out by `offset`.
    pub(super) fn scroll_to(&self, position: usize, offset: Pixels, cx: &App) {
        #[allow(clippy::cast_precision_loss, reason = "exact up to 16 million lines")]
        let line = (position / self.columns()) as f32;
        let y = self.arrangement.line_height(cx) * line + offset;
        let scroll = self.scroll.0.borrow();
        scroll.base_handle.set_offset(point(px(0.0), -y));
    }

    /// Scrolls just far enough to show an entry.
    pub(super) fn reveal(&self, position: usize, strategy: ScrollStrategy) {
        let line = position / self.columns();
        self.scroll.scroll_to_item(line, strategy);
    }
}
