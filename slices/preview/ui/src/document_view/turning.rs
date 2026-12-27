//! Goes from page to page where not all of them are shown at once.

use std::time::{Duration, Instant};

use gpui_kit::{Context, Pixels, ScrollEvent, Window, px};
use onyx_preview::{Layout, Zoom};

use super::DocumentView;

/// How far to go on beyond the end of a page until the next one comes. A notch of a wheel
/// is enough.
const FAR: Pixels = px(40.0);
/// A page stays at least this long, so that one swipe does not run through many.
const STAY: Duration = Duration::from_millis(250);

/// The way beyond the end of a page.
#[derive(Default)]
pub(super) struct Turning {
    gone: Pixels,
    last: Option<Instant>,
}

/// Where to begin on another page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Begin {
    Top,
    Bottom,
}

impl DocumentView {
    /// Shows all pages, one, or two, beginning with the one in sight.
    pub(super) fn choose_layout(&mut self, layout: Layout, cx: &mut Context<Self>) {
        let page = self.current();
        self.layout = layout;
        self.zoom = match layout {
            Layout::All => Zoom::Usual,
            Layout::One | Layout::Two => Zoom::Page,
        };
        self.shelf = self.lay(page, self.zoom);
        self.go_to_page(page, cx);
    }

    pub(super) fn next_page(&mut self, cx: &mut Context<Self>) {
        self.go_to_next(Begin::Top, cx);
    }

    pub(super) fn previous_page(&mut self, cx: &mut Context<Self>) {
        self.go_to_previous(Begin::Top, cx);
    }

    fn go_to_next(&mut self, begin: Begin, cx: &mut Context<Self>) {
        let next = match self.layout {
            Layout::All => self.current() + 1,
            Layout::One | Layout::Two => self.shelf.shown().end,
        };
        if next < self.count() {
            self.go_and_begin(next, begin, cx);
        }
    }

    fn go_to_previous(&mut self, begin: Begin, cx: &mut Context<Self>) {
        if let Some(previous) = self.current().checked_sub(1) {
            self.go_and_begin(previous, begin, cx);
        }
    }

    fn go_and_begin(&mut self, page: usize, begin: Begin, cx: &mut Context<Self>) {
        self.go_to_page(page, cx);
        if begin == Begin::Bottom {
            self.scroll_by((0.0, self.shelf.size().1), cx);
        }
    }

    /// Goes down by so much, or up, and from the end of a page on to the next one.
    pub(super) fn go_by(&mut self, way: f32, cx: &mut Context<Self>) {
        if self.layout == Layout::All || !self.is_at_end(way) {
            self.scroll_by((0.0, way), cx);
        } else if way > 0.0 {
            self.go_to_next(Begin::Top, cx);
        } else {
            self.go_to_previous(Begin::Bottom, cx);
        }
    }

    /// Whether there is nothing more in this direction.
    fn is_at_end(&self, way: f32) -> bool {
        let (_, top) = self.offset();
        let most = (self.shelf.size().1 - f32::from(self.room.height)).max(0.0);
        if way > 0.0 {
            top >= most - 1.0
        } else {
            top <= 1.0
        }
    }

    /// Turns the page if the wheel goes on where it ends.
    pub(super) fn wheel_beyond(
        &mut self,
        event: &ScrollEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let way = -event.delta.pixel_delta(window.line_height()).y;
        if self.layout == Layout::All || way == px(0.0) {
            return;
        }
        let now = cx.background_executor().now();
        let is_fresh = |last: Instant| now.saturating_duration_since(last) < STAY;
        if !self.is_at_end(f32::from(way)) {
            self.turning = Turning::default();
            return;
        }
        // Set while a page has just come.
        if self.turning.last.is_some_and(is_fresh) {
            // A touchpad goes on for a while after the fingers have left it.
            if event.delta.precise() {
                self.turning.last = Some(now);
            }
            return;
        }
        let goes_back = (self.turning.gone < px(0.0)) != (way < px(0.0));
        if goes_back {
            self.turning.gone = px(0.0);
        }
        self.turning.gone += way;
        if self.turning.gone.abs() >= FAR {
            self.turning = Turning {
                gone: px(0.0),
                last: Some(now),
            };
            self.go_by(f32::from(way), cx);
        }
    }
}
