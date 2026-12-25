//! Single lines of text for rows that place their content by hand.

use std::sync::{Arc, LazyLock};

use gpui_kit::{
    App, FontFeatures, Pixels, ShapedLine, SharedString, TextStyle, TruncateFrom, Window, px,
};

/// Figures of equal width, which keep columns of numbers and dates straight.
#[must_use]
pub fn figures() -> FontFeatures {
    static FIGURES: LazyLock<FontFeatures> =
        LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
    FIGURES.clone()
}

/// A line that is ready to be drawn. The text must not have a line break.
///
/// GPUI remembers it from one frame to the next, so this is cheap for a text that was
/// there before.
#[must_use]
pub fn shaped_line(text: SharedString, style: &TextStyle, window: &Window) -> ShapedLine {
    let run = style.to_run(text.len());
    let size = style.font_size.to_pixels(window.rem_size());
    window.text_system().shape_line(text, size, &[run], None)
}

/// As [`shaped_line`], but shortened if it is too long for its place.
#[must_use]
pub fn fitted_line(
    text: SharedString,
    room: Pixels,
    from: TruncateFrom,
    style: &TextStyle,
    window: &Window,
    cx: &App,
) -> ShapedLine {
    let whole = shaped_line(text.clone(), style, window);
    if whole.width() <= room {
        return whole;
    }
    let size = style.font_size.to_pixels(window.rem_size());
    let mut wrapper = cx.text_system().line_wrapper(style.font(), size);
    let room = room.max(px(0.0));
    let (short, _) = wrapper.truncate_line(text, room, "…", &[], from);
    shaped_line(short, style, window)
}
