//! Keeps the same rows in sight while files come and go.

use gpui_kit::{App, Pixels, point, px};
use onyx_core::EntryName;
use onyx_ui::ActiveStrata as _;

use super::BrowseView;

impl BrowseView {
    /// The first visible row, unless the list is at its top, and how much of it
    /// is scrolled out.
    pub(super) fn top_row(&self, cx: &App) -> Option<(EntryName, Pixels)> {
        let height = cx.strata().density.row_height();
        let scrolled = -self.scroll.0.borrow().base_handle.offset().y;
        if scrolled < height {
            return None;
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "positive, and far below the limit"
        )]
        let position = (scrolled / height) as usize;
        let row = self.rows()?.get(position)?;
        #[allow(clippy::cast_precision_loss, reason = "exact up to 16 million rows")]
        let offset = scrolled - height * position as f32;
        Some((row.name.clone(), offset))
    }

    /// Puts a row at the top, scrolled out by `offset`.
    pub(super) fn scroll_to(&self, position: usize, offset: Pixels, cx: &App) {
        #[allow(clippy::cast_precision_loss, reason = "exact up to 16 million rows")]
        let y = cx.strata().density.row_height() * position as f32 + offset;
        let scroll = self.scroll.0.borrow();
        scroll.base_handle.set_offset(point(px(0.0), -y));
    }
}
