//! [`Body`]: what a notice says below its title. Git and hooks can say a lot, so it lies
//! in a box of its own that never gets taller than its room, and scrolls.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::prelude::*;
use gpui_kit::{App, Axis, ElementId, Pixels, ScrollHandle, SharedString, Window, div, px};
use onyx_ui::tokens::{radius, space};
use onyx_ui::{ActiveStrata as _, ToHsla as _, scroll_fade};

use super::cards::detail;
use crate::notice::Notice;

/// About ten lines.
const TALLEST: Pixels = px(188.0);
/// About three.
const LOWEST: Pixels = px(56.0);

#[derive(IntoElement)]
pub(super) struct Body {
    /// Keeps the place where the user reads.
    id: ElementId,
    lines: Vec<SharedString>,
    tallest: Pixels,
}

impl Body {
    /// Nothing if the title says everything.
    pub(super) fn of(notice: &Notice, id: impl Into<ElementId>) -> Option<Self> {
        let lines: Vec<_> = notice.lines.iter().map(SharedString::from).collect();
        (!lines.is_empty()).then(|| Self {
            id: id.into(),
            lines,
            tallest: TALLEST,
        })
    }

    /// Gets no taller than this, but stays high enough to read in.
    pub(super) fn within(mut self, room: Pixels) -> Self {
        self.tallest = room.clamp(LOWEST, TALLEST);
        self
    }
}

impl RenderOnce for Body {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = cx.strata().palette();
        let scroll = window.use_keyed_state(self.id.clone(), cx, |_, _| ScrollHandle::new());
        let scroll = scroll.read(cx).clone();
        let surface = palette.sheet.hsla();
        let lines = self.lines.into_iter();
        // They would shrink to fit instead of scrolling.
        let lines = lines.map(|line| detail(line, &palette).flex_none());
        let words = div()
            .id(self.id)
            .aria_label("Details")
            .test_support()
            .max_h(self.tallest)
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .px(space::SMALL)
            .py(space::TIGHT)
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .children(lines);
        // It covers the words only. Over a round corner it would show as a square one.
        let fade = div()
            .absolute()
            .inset_0()
            .left(space::SMALL)
            .right(space::SMALL);
        let fade = fade.child(scroll_fade(&scroll, Axis::Vertical, surface));
        div()
            .relative()
            .rounded(radius::CONTROL)
            .border_1()
            .border_color(palette.hairline.hsla())
            .bg(surface)
            .overflow_hidden()
            .child(words)
            .child(fade)
            .vertical_scrollbar(&scroll)
    }
}
