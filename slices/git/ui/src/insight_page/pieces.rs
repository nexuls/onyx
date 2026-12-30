//! Small parts that several of the pages have.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Axis, Div, FontWeight, Hsla, Role, ScrollHandle, SharedString, Stateful, div,
    px, relative,
};
use onyx_git::{Insight, Language, Lines};
use onyx_ui::tokens::{Color, Edited, Palette, Vein, radius, space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, figures, scroll_fade};

use super::words;
use crate::chart::drawn;
use crate::numbers::{colored, edited_on};

/// Beside each other these can be told apart best, also by people who see fewer colors.
/// There is no sixth: what comes after them is gray, and has its name beside it.
const VEINS: [Vein; 5] = [
    Vein::Azure,
    Vein::Coral,
    Vein::Orchid,
    Vein::Amber,
    Vein::Jade,
];

/// The color of a language. It goes by how much of it is in the files now, so it is the same
/// for each person and each time.
pub(super) fn color(insight: &Insight, language: Language, palette: &Palette) -> Color {
    let code = insight.languages().iter().map(|one| one.language);
    let mut code = code.filter(|one| one.is_code());
    let place = code.position(|one| one == language);
    let vein = place.and_then(|place| VEINS.get(place));
    vein.map_or(palette.muted, |vein| palette.vein(*vein))
}

/// A part of a [`bar`].
pub(super) struct Share {
    pub(super) name: &'static str,
    pub(super) part: u64,
    pub(super) color: Color,
}

/// How much of all each part is. What each color means has to stand near it.
pub(super) fn bar(label: &'static str, shares: &[Share]) -> impl IntoElement + use<> {
    let all: u64 = shares.iter().map(|share| share.part).sum();
    let said = shares.iter().take(6).map(|share| {
        let percent = words::share(share.part, all);
        format!("{} {percent}", share.name)
    });
    let said = said.collect::<Vec<_>>().join(", ");
    let pieces = shares.iter().filter(|share| share.part > 0).map(|share| {
        let percent = words::share(share.part, all);
        let tip = SharedString::from(format!("{} {percent}", share.name));
        div()
            .id(share.name)
            .h_full()
            .min_w(px(3.0))
            .w(relative(drawn(share.part) / drawn(all.max(1))))
            .bg(share.color.hsla())
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
    });
    div()
        .id(label)
        .role(Role::Image)
        .aria_label(format!("{label}: {said}"))
        .test_support()
        .w_full()
        .h(px(10.0))
        .flex()
        .gap(px(2.0))
        .rounded_full()
        .overflow_hidden()
        .children(pieces.collect::<Vec<_>>())
}

/// A round mark in the color of a part.
pub(super) fn dot(color: Color) -> Div {
    div()
        .flex_none()
        .size(px(8.0))
        .rounded_full()
        .bg(color.hsla())
}

/// A large number and what it counts.
pub(super) fn figure(number: String, what: &'static str, cx: &App) -> impl IntoElement + use<> {
    let color = cx.strata().palette().text.hsla();
    figure_in(color, number, what, cx)
}

/// How many lines were added and removed, in their colours.
pub(super) fn line_figures(lines: Lines, cx: &App) -> [impl IntoElement + use<>; 2] {
    let ground = cx.strata().palette().sheet;
    [
        (lines.added, "lines added", Edited::Added),
        (lines.removed, "lines removed", Edited::Removed),
    ]
    .map(|(count, what, edited)| {
        let color = edited_on(ground, edited, cx);
        figure_in(color, words::number(count), what, cx)
    })
}

fn figure_in(
    color: Hsla,
    number: String,
    what: &'static str,
    cx: &App,
) -> impl IntoElement + use<> {
    div()
        .id(what)
        .role(Role::Status)
        .aria_label(format!("{number} {what}"))
        .test_support()
        .flex_none()
        .flex()
        .flex_col()
        .child(
            div()
                .text_xl()
                .text_color(color)
                .font_weight(FontWeight::MEDIUM)
                .font_features(figures())
                .child(number),
        )
        .child(
            div()
                .text_size(text::SMALL)
                .text_color(cx.strata().palette().muted.hsla())
                .child(what),
        )
}

pub(super) fn figures_row() -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap_x(px(40.0))
        .gap_y(space::MEDIUM)
}

/// The name of what follows.
pub(super) fn heading(title: &'static str) -> impl IntoElement {
    div()
        .id(title)
        .role(Role::Heading)
        .aria_label(title)
        .test_support()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(title)
}

/// A line that is said quietly.
pub(super) fn quiet(words: impl IntoElement, cx: &App) -> Div {
    div()
        .text_size(text::SMALL)
        .text_color(cx.strata().palette().muted.hsla())
        .font_features(figures())
        .child(words)
}

/// The same, in which counts of lines have their colours.
pub(super) fn quiet_counts(words: String, ground: Color, cx: &App) -> Div {
    quiet(colored(words.into(), ground, cx), cx)
}

/// A row that leads somewhere.
pub(super) fn row(id: impl Into<gpui_kit::ElementId>, label: String, cx: &App) -> Stateful<Div> {
    let palette = cx.strata().palette();
    let (hover, accent) = (palette.hover.hsla(), palette.accent.hsla());
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .px(space::SMALL)
        .mx(-space::SMALL)
        .py(px(5.0))
        .flex()
        .items_center()
        .gap(space::SMALL)
        .rounded(radius::CONTROL)
        .border_1()
        .border_color(gpui_kit::transparent_black())
        .text_sm()
        .hover(|row| row.bg(hover))
        .focus_visible(|row| row.border_color(accent))
        .cursor_pointer()
}

/// Something that scrolls, in a column that is not wider than one can read.
pub(super) fn sheet(
    id: &'static str,
    scroll: &ScrollHandle,
    parts: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    let surface = cx.strata().palette().sheet.hsla();
    let content = div()
        .w_full()
        .max_w(px(960.0))
        .mx_auto()
        .p(space::LARGE)
        .flex()
        .flex_col()
        .gap(px(32.0))
        .children(parts);
    div()
        .relative()
        .size_full()
        .child(
            div()
                .id(id)
                .size_full()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .child(content),
        )
        .child(scroll_fade(scroll, Axis::Vertical, surface))
        .vertical_scrollbar(scroll)
        .into_any_element()
}
