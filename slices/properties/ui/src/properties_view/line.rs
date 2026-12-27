//! One line of a page: what it is about at the left, and what is known beside it.

use gpui_kit::prelude::*;
use gpui_kit::{Div, Pixels, SharedString, div, px};
use onyx_ui::ToHsla as _;
use onyx_ui::tokens::{Palette, space, text};

/// The labels end here, so that the eye finds what belongs to them.
pub(super) const LABELS: Pixels = px(104.0);

/// The beginning of a line. The rest is up to the page.
pub(super) fn line(label: &'static str, palette: &Palette) -> Div {
    let label = div()
        .flex_none()
        .w(LABELS)
        .text_right()
        .text_color(palette.muted.hsla())
        .child(label);
    div()
        .min_h(px(28.0))
        .py(space::TIGHT)
        .flex()
        .items_start()
        .gap(space::MEDIUM)
        .text_sm()
        .child(label)
}

pub(super) fn value(text: impl Into<SharedString>) -> Div {
    div().flex_1().min_w_0().child(text.into())
}

/// A remark that stands back.
pub(super) fn quiet(text: String, palette: &Palette) -> Div {
    let text = div().child(text);
    text.text_size(text::SMALL).text_color(palette.muted.hsla())
}
