//! What a row shows, placed by hand in one element.
//!
//! A row used to be nine nested boxes, and laying them out took most of a frame
//! while a pane or the sidebar moved. Yet only one thing in a row depends on its
//! width: the room for the name.

use std::sync::Arc;

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Corners, Edges, FontWeight, Hsla, Pixels, RenderImage,
    ShapedLine, SharedString, TextAlign, TransformationMatrix, TruncateFrom, Window, canvas, div,
    point, size,
};
use onyx_core::SeenPart;

use crate::components::file_icon::{ROUNDING, fitted};
use crate::components::{EntryRow, FileIcon, MarkLetter, seen_bar};
use crate::tokens::{RowSizes as _, space};
use crate::{ActiveStrata as _, ToHsla as _, figures, fitted_line, shaped_line};

/// The texts and the icon of a row.
pub(super) struct Cells {
    pub(super) icon: FileIcon,
    pub(super) name: SharedString,
    /// The width of the column and its text.
    pub(super) kind: Option<(Pixels, SharedString)>,
    pub(super) size: Option<(Pixels, SharedString)>,
    pub(super) modified: Option<(Pixels, SharedString)>,
    /// A letter between the name and the columns.
    pub(super) mark: Option<onyx_core::Mark>,
    /// A bar on the icon.
    pub(super) seen: Option<SeenPart>,
}

/// Where everything goes, and what it looks like.
struct Placed {
    icon: Mark,
    /// The bar, and the icon that it lies on.
    seen: Option<(Bounds<Pixels>, SeenPart)>,
    lines: Vec<(Pixels, ShapedLine)>,
    line_height: Pixels,
}

enum Mark {
    /// One of our outlines, which is cheap to draw directly.
    Outline(Bounds<Pixels>, SharedString, Hsla),
    /// The file itself, in small.
    File(Bounds<Pixels>, Arc<RenderImage>),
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
        let mut lines = Vec::with_capacity(5);

        // The columns take their room from the right, and the name gets the rest.
        let mut end = bounds.right();
        let muted = cx.strata().palette().muted.hsla();
        for (width, text) in [self.modified, self.size, self.kind].into_iter().flatten() {
            let mut style = style.clone();
            style.color = muted;
            style.font_features = figures();
            let line = fitted_line(text, width, TruncateFrom::End, &style, window, cx);
            lines.push((end - line.width(), line));
            end -= width + space::SMALL;
        }
        if let Some(mark) = self.mark {
            let mut style = style.clone();
            style.color = MarkLetter::color(mark, cx);
            style.font_weight = FontWeight::MEDIUM;
            let line = shaped_line(MarkLetter::text(mark).into(), &style, window);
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
        let line = fitted_line(name, end - start, from, &style, window, cx);
        lines.push((start, line));

        let top = bounds.top() + (bounds.size.height - icon) / 2.0;
        let square = Bounds::new(point(bounds.left(), top), size(icon, icon));
        Placed {
            icon: mark(self.icon, square, window, cx),
            seen: self.seen.map(|seen| (square, seen)),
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
            Mark::File(square, image) => {
                let round = Corners::all(square.size.width * ROUNDING);
                let place = Bounds::centered_at(square.center(), fitted(square.size.width, &image));
                let round = round.clamp_radii_for_quad_size(place.size);
                let painted = window.paint_image(place, place, round, image, 0, false);
                if let Err(error) = painted {
                    log::debug!("could not draw a picture: {error:#}");
                }
            }
            Mark::Picture(mut picture) => picture.paint(window, cx),
        }
        if let Some((square, seen)) = self.seen {
            seen_bar::paint(square, seen, window, cx);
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
    if let Some(image) = icon.as_picture() {
        let more = (EntryRow::picture_side(cx) - square.size.width) / 2.0;
        return Mark::File(square.extend(Edges::all(more)), Arc::clone(image));
    }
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

/// File names may contain line breaks, but a line of text must not.
fn one_line(name: &SharedString) -> SharedString {
    if name.contains(['\n', '\r']) {
        name.replace(['\n', '\r'], "↵").into()
    } else {
        name.clone()
    }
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
