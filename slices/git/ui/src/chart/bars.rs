//! [`Bars`]: how much there was in each part of a time. Some charts have a second number,
//! which goes down from the same line, on the same scale.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    Bounds, Context, Corners, Hsla, MouseMoveEvent, Pixels, Role, SharedString, Window, canvas,
    div, fill, point, px, size,
};
use onyx_ui::tokens::{Edited, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, figures};

use super::{above, drawn, part_at};

/// Between two bars, as long as they are wider than that themselves.
const GAP: Pixels = px(2.0);
/// Wider ones look like blocks.
const WIDEST: Pixels = px(28.0);
/// What there is can be seen, however little it is.
const LEAST: Pixels = px(2.0);
const ROUND: Pixels = px(3.0);

/// A part of the time.
#[derive(Clone, Debug)]
pub(crate) struct Bar {
    pub(crate) up: u64,
    pub(crate) down: u64,
    /// All about it.
    pub(crate) words: SharedString,
}

/// A chart with a bar for each part.
pub(crate) struct Bars {
    title: SharedString,
    height: Pixels,
    parts: Vec<Bar>,
    /// What is said while the pointer is elsewhere.
    summary: SharedString,
    /// Below the first and the last bar.
    ends: [SharedString; 2],
    over: Option<usize>,
    bounds: Bounds<Pixels>,
}

impl Bars {
    pub(crate) fn new(title: impl Into<SharedString>, height: Pixels) -> Self {
        Self {
            title: title.into(),
            height,
            parts: Vec::new(),
            summary: SharedString::default(),
            ends: Default::default(),
            over: None,
            bounds: Bounds::default(),
        }
    }

    /// Shows other numbers.
    pub(crate) fn show(
        &mut self,
        bars: Vec<Bar>,
        summary: SharedString,
        ends: [SharedString; 2],
        cx: &mut Context<Self>,
    ) {
        self.over = self.over.filter(|over| *over < bars.len());
        (self.parts, self.summary, self.ends) = (bars, summary, ends);
        cx.notify();
    }

    fn point_at(&mut self, over: Option<usize>, cx: &mut Context<Self>) {
        if self.over != over {
            self.over = over;
            cx.notify();
        }
    }
}

impl Render for Bars {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        let over = self.over;
        let said = over.and_then(|over| Some(self.parts.get(over)?.words.clone()));
        let said = said.unwrap_or_else(|| self.summary.clone());
        let numbers: Vec<_> = self.parts.iter().map(|bar| (bar.up, bar.down)).collect();
        let has_down = numbers.iter().any(|(_, down)| *down > 0);
        let up = if has_down {
            palette.edited(Edited::Added)
        } else {
            palette.accent
        };
        let look = Look {
            up: up.hsla(),
            down: palette.edited(Edited::Removed).hsla(),
            line: palette.hairline.hsla(),
            over: palette.hover.hsla(),
        };
        let this = cx.entity();
        let chart = canvas(
            move |bounds, _, cx| this.update(cx, |chart, _| chart.bounds = bounds),
            move |bounds, (), window, _| paint(&numbers, over, look, bounds, window),
        );
        let ends = self.ends.clone();
        let label = SharedString::from(format!("{}: {}", self.title, self.summary));
        div()
            .id(self.title.clone())
            .role(Role::Image)
            .aria_label(label)
            .test_support()
            .w_full()
            .flex()
            .flex_col()
            .gap(space::TIGHT)
            .child(above(self.title.clone(), said, cx))
            .child(
                div()
                    .id("bars")
                    .w_full()
                    .h(self.height)
                    .on_mouse_move(cx.listener(|chart, event: &MouseMoveEvent, _, cx| {
                        let over = part_at(chart.bounds, event.position, chart.parts.len());
                        chart.point_at(over, cx);
                    }))
                    .on_hover(cx.listener(|chart, is_over: &bool, _, cx| {
                        if !is_over {
                            chart.point_at(None, cx);
                        }
                    }))
                    .child(chart.size_full()),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(text::SMALL)
                    .text_color(palette.muted.hsla())
                    .font_features(figures())
                    .children(ends),
            )
    }
}

#[derive(Clone, Copy)]
struct Look {
    up: Hsla,
    down: Hsla,
    line: Hsla,
    over: Hsla,
}

fn paint(
    bars: &[(u64, u64)],
    over: Option<usize>,
    look: Look,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let highest = bars.iter().map(|(up, _)| *up).max().unwrap_or_default();
    let deepest = bars.iter().map(|(_, down)| *down).max().unwrap_or_default();
    let all = drawn(highest + deepest).max(1.0);
    let room = bounds.size.height - px(1.0);
    let base = bounds.top() + (room * (drawn(highest) / all)).round();
    let base = if highest == 0 && deepest == 0 {
        bounds.top() + room
    } else {
        base
    };
    let step = bounds.size.width / drawn(bars.len().max(1) as u64);
    let gap = if step > GAP * 2.0 { GAP } else { px(0.0) };
    let width = (step - gap).min(WIDEST);
    for (place, (up, down)) in bars.iter().enumerate() {
        let start = bounds.left() + step * drawn(place as u64);
        if over == Some(place) {
            let column = Bounds::new(point(start, bounds.top()), size(step, bounds.size.height));
            window.paint_quad(fill(column, look.over));
        }
        let left = start + (step - width) / 2.0;
        let round = ROUND.min(width / 2.0);
        let mut bar = |number: u64, color, goes_up: bool| {
            if number == 0 {
                return;
            }
            let height = (room * (drawn(number) / all)).max(LEAST);
            let top = if goes_up {
                base - height
            } else {
                base + px(1.0)
            };
            let bar = Bounds::new(point(left, top), size(width, height));
            let mut corners = Corners::default();
            if goes_up {
                (corners.top_left, corners.top_right) = (round, round);
            } else {
                (corners.bottom_left, corners.bottom_right) = (round, round);
            }
            window.paint_quad(fill(bar, color).corner_radii(corners));
        };
        bar(*up, look.up, true);
        bar(*down, look.down, false);
    }
    let line = Bounds::new(point(bounds.left(), base), size(bounds.size.width, px(1.0)));
    window.paint_quad(fill(line, look.line));
}
