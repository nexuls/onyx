//! Where the entries are on the page and on the screen.
//!
//! Keeps the same rows in sight while files come and go.

use gpui_kit::{App, Bounds, Pixels, Point, ScrollStrategy, point, px};
use onyx_browse::{Lattice, PagePoint, Rows, Track};
use onyx_core::EntryName;
use onyx_ui::tokens::space;

use super::{Arrangement, BrowseView};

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

    /// Where the entries are drawn, in the window.
    pub(super) fn list_area(&self) -> Bounds<Pixels> {
        self.scroll.0.borrow().base_handle.bounds()
    }

    /// Where a point of the window is on the page.
    pub(super) fn on_page(&self, position: Point<Pixels>) -> PagePoint {
        let origin = self.list_area().origin + self.scroll.0.borrow().base_handle.offset();
        let place = position - origin;
        (place.x.into(), place.y.into())
    }

    /// Where the entries lie on the page.
    pub(super) fn lattice(&self, cx: &App) -> Lattice {
        let count = self.rows().map_or(0, Rows::count);
        let height = self.arrangement.line_height(cx).into();
        match self.arrangement {
            Arrangement::List => {
                let lines = Track {
                    step: height,
                    gap: 0.0,
                };
                Lattice::list(count, lines)
            }
            Arrangement::Grid(_) => {
                let gap = space::TIGHT.into();
                let columns = self.columns();
                #[allow(clippy::cast_precision_loss, reason = "a few dozen at most")]
                let step = (self.width() + space::TIGHT) / columns as f32;
                let (lines, across) = (
                    Track { step: height, gap },
                    Track {
                        step: step.into(),
                        gap,
                    },
                );
                Lattice::grid(count, lines, columns, across)
            }
        }
    }
}
