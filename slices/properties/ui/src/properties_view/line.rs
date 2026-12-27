//! One line of a page: what it is about at the left, and what is known beside it.

use gpui_kit::prelude::*;
use gpui_kit::{Div, Pixels, SharedString, div, px};
use onyx_ui::ToHsla as _;
use onyx_ui::tokens::{Palette, space, text};

use super::Form;

/// The labels end here, so that the eye finds what belongs to them.
pub(super) const LABELS: Pixels = px(104.0);

/// In the sidebar they begin at the edge, as everything else there. The longest one of the
/// first page is "Size on disk".
const LABELS_BESIDE: Pixels = px(84.0);

/// The beginning of a line. The rest is up to the page.
pub(crate) fn line(label: &'static str, form: Form, palette: &Palette) -> Div {
    let place = match form {
        Form::Dialog => div().w(LABELS).text_right(),
        Form::Sidebar => div().w(LABELS_BESIDE),
    };
    let label = place
        .flex_none()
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

pub(crate) fn value(text: impl Into<SharedString>) -> Div {
    div().flex_1().min_w_0().child(text.into())
}

/// A remark that stands back.
pub(super) fn quiet(text: String, palette: &Palette) -> Div {
    let text = div().child(text);
    text.text_size(text::SMALL).text_color(palette.muted.hsla())
}
