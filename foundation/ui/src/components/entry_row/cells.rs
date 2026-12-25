//! What a row shows, placed by hand in one element.
//!
//! A row used to be nine nested boxes, and laying them out took most of a frame
//! while a pane or the sidebar moved. Yet only one thing in a row depends on its
//! width: the room for the name.

use std::sync::{Arc, LazyLock};

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, FontFeatures, FontWeight, Hsla, Pixels, ShapedLine,
    SharedString, TextAlign, TextStyle, TransformationMatrix, TruncateFrom, Window, canvas, div,
    point, px, size,
};

use crate::components::{FileIcon, MarkLetter};
use crate::tokens::{RowSizes as _, space};
use crate::{ActiveStrata as _, ToHsla as _};

/// Figures of equal width keep the columns straight.
static FIGURES: LazyLock<FontFeatures> =
    LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));

/// The texts and the icon of a row.
pub(super) struct Cells {
    pub(super) icon: FileIcon,
    pub(super) name: SharedString,
    /// The width of the column and its text.
    pub(super) size: Option<(Pixels, SharedString)>,
    pub(super) modified: Option<(Pixels, SharedString)>,
    /// A letter between the name and the columns.
    pub(super) mark: Option<onyx_core::Mark>,
}

/// Where everything goes, and what it looks like.
struct Placed {
    icon: Mark,
    lines: Vec<(Pixels, ShapedLine)>,
    line_height: Pixels,
}

enum Mark {
    /// One of our outlines, which is cheap to draw directly.
    Outline(Bounds<Pixels>, SharedString, Hsla),
    /// A picture of an icon pack, which may still be loading.
    Picture(AnyElement),
}

impl Cells {
    /// Fills the row.
    pub(super) fn draw(self) -> impl IntoElement {
        canvas(
            move |bounds, window, cx| self.place(bounds, window, cx),
            |bounds, placed, window, cx| placed.paint(bounds, window, cx),
        )
        .size_full()
    }

    fn place(self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Placed {
        let style = window.text_style();
        let mut lines = Vec::with_capacity(4);

        // The columns take their room from the right, and the name gets the rest.
        let mut end = bounds.right();
        let muted = cx.strata().palette().muted.hsla();
        for (width, text) in [self.modified, self.size].into_iter().flatten() {
            let mut style = style.clone();
            style.color = muted;
            style.font_features = FIGURES.clone();
            let line = fitted(text, width, TruncateFrom::End, &style, window, cx);
            lines.push((end - line.width(), line));
            end -= width + space::SMALL;
        }
        if let Some(mark) = self.mark {
            let mut style = style.clone();
            style.color = MarkLetter::color(mark, cx);
            style.font_weight = FontWeight::MEDIUM;
            let line = shape(MarkLetter::text(mark).into(), &style, window);
            // In the middle of its place, so that letters of any width are in line.
            let left = end - (MarkLetter::WIDTH + line.width()) / 2.0;
            lines.push((left, line));
            end -= MarkLetter::WIDTH + space::SMALL;
        }

        let icon = cx.strata().density.icon_size();
        let start = bounds.left() + icon + space::SMALL;
        // The end of a name holds the extension, so its middle is left out.
        let name = one_line(&self.name);
        let from = TruncateFrom::Middle;
        let mut style = style;
        if let Some(mark) = self.mark {
            style.color = MarkLetter::color(mark, cx);
        }
        let line = fitted(name, end - start, from, &style, window, cx);
        lines.push((start, line));

        let top = bounds.top() + (bounds.size.height - icon) / 2.0;
        let square = Bounds::new(point(bounds.left(), top), size(icon, icon));
        Placed {
            icon: mark(self.icon, square, window, cx),
            lines,
            line_height: style.line_height_in_pixels(window.rem_size()),
        }
    }
}

impl Placed {
    fn paint(self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        match self.icon {
            Mark::Outline(square, path, color) => {
                let upright = TransformationMatrix::default();
                if let Err(error) = window.paint_svg(square, path, None, upright, color, cx) {
                    log::debug!("could not draw an icon: {error:#}");
                }
            }
            Mark::Picture(mut picture) => picture.paint(window, cx),
        }
        let top = bounds.top() + (bounds.size.height - self.line_height) / 2.0;
        for (left, line) in self.lines {
            let origin = point(left, top);
            let painted = line.paint(origin, self.line_height, TextAlign::Left, None, window, cx);
            if let Err(error) = painted {
                log::debug!("could not draw a text: {error:#}");
            }
        }
    }
}

fn mark(icon: FileIcon, square: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Mark {
    if let Some((path, color)) = icon.outline(cx) {
        return Mark::Outline(square, path, color);
    }
    let mut picture = div()
        .size(square.size.width)
        .flex()
        .child(icon)
        .into_any_element();
    let room = square.size.map(AvailableSpace::Definite);
    picture.prepaint_as_root(square.origin, room, window, cx);
    Mark::Picture(picture)
}

/// Shortens a text that is too long for its place.
fn fitted(
    text: SharedString,
    room: Pixels,
    from: TruncateFrom,
    style: &TextStyle,
    window: &Window,
    cx: &App,
) -> ShapedLine {
    let whole = shape(text.clone(), style, window);
    if whole.width() <= room {
        return whole;
    }
    let size = style.font_size.to_pixels(window.rem_size());
    let mut wrapper = cx.text_system().line_wrapper(style.font(), size);
    let room = room.max(px(0.0));
    let (short, _) = wrapper.truncate_line(text, room, "…", &[], from);
    shape(short, style, window)
}

/// File names may contain line breaks, but a line of text must not.
fn one_line(name: &SharedString) -> SharedString {
    if name.contains(['\n', '\r']) {
        name.replace(['\n', '\r'], "↵").into()
    } else {
        name.clone()
    }
}

/// GPUI remembers shaped lines from one frame to the next, so this is cheap for
/// a text that was there before.
fn shape(text: SharedString, style: &TextStyle, window: &Window) -> ShapedLine {
    let run = style.to_run(text.len());
    let size = style.font_size.to_pixels(window.rem_size());
    window.text_system().shape_line(text, size, &[run], None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_with_line_breaks_stays_on_one_line() {
        assert_eq!(one_line(&"two\nlines\r".into()), "two↵lines↵");
        assert_eq!(one_line(&"plain.txt".into()), "plain.txt");
    }
}
