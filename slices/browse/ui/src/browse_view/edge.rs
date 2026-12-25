//! Scrolls the page while the pointer drags something along its upper or lower
//! end: a rubber band, or files.

use std::time::{Duration, Instant};

use gpui_kit::{Context, Pixels, Window, point, px};

use super::BrowseView;

/// Closer to the end than this, the page scrolls.
const EDGE: Pixels = px(24.0);
/// How fast it scrolls: this many times the way into the edge, each second.
const SPEED: f32 = 15.0;
/// After a slow frame the page must not jump.
const LONGEST_FRAME: Duration = Duration::from_millis(50);

impl BrowseView {
    /// How fast the page should move, in pixels each second. Further out is
    /// faster. A band may be pulled out of the list, but files that leave it are
    /// on their way to something else.
    fn edge_speed(&self) -> Option<Pixels> {
        let area = self.list_area();
        let files = self.aim.as_ref().map(|aim| aim.pointer);
        let files = files.filter(|pointer| area.contains(pointer));
        let pointer = self.band_end().or(files)?;
        let above = (area.top() + EDGE - pointer.y).max(px(0.0));
        let below = (pointer.y - area.bottom() + EDGE).max(px(0.0));
        (above != below).then(|| (above - below) * SPEED)
    }

    /// Starts to scroll if the pointer is at an end. Without this the mouse
    /// would have to keep moving.
    pub(super) fn scroll_at_edge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.scrolled.is_none() && self.edge_speed().is_some() {
            self.scrolled = Some(Instant::now());
            cx.on_next_frame(window, Self::scroll_step);
        }
    }

    /// One frame of scrolling, which asks for the next.
    fn scroll_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.forget_old_aim(cx);
        let Some(last) = self.scrolled.take() else {
            return;
        };
        let Some(speed) = self.edge_speed() else {
            return;
        };
        let now = Instant::now();
        let spent = (now - last).min(LONGEST_FRAME);
        let handle = self.scroll.0.borrow().base_handle.clone();
        let (before, end) = (handle.offset(), -handle.max_offset().y);
        let y = before.y + speed * spent.as_secs_f32();
        let y = y.max(end).min(px(0.0));
        handle.set_offset(point(before.x, y));
        self.stretch_band(cx);
        self.aim_again(cx);
        // At the end of the page there is nothing left to do.
        let ended = if speed > px(0.0) {
            y >= px(0.0)
        } else {
            y <= end
        };
        if !ended {
            self.scrolled = Some(now);
            cx.on_next_frame(window, Self::scroll_step);
        }
    }
}
