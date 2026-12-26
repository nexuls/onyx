//! The letter behind a changed file, also behind one that is gone.

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, FontWeight, Hsla, div};
use onyx_core::Mark;
use onyx_ui::components::MarkLetter;
use onyx_ui::tokens::{Color, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _};

/// The letter, and the colour that the name of the file has as well. `ground` is what
/// both stand on.
pub(crate) fn letter(mark: Option<Mark>, ground: Color, cx: &App) -> (Hsla, AnyElement) {
    if let Some(mark) = mark {
        let letter = MarkLetter::new(mark).into_any_element();
        return (MarkLetter::color(mark, cx), letter);
    }
    // Not a mark of its own, since a list of files never shows what is gone.
    let palette = cx.strata().palette();
    let color = palette.readable_on(palette.danger, ground).hsla();
    let letter = div()
        .flex_none()
        .w(MarkLetter::WIDTH)
        .text_size(text::SMALL)
        .text_center()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child("D");
    (color, letter.into_any_element())
}
