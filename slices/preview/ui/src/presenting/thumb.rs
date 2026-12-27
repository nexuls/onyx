//! A small slide, as it is in the grid and in the strip.

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{Div, Pixels, Role, SharedString, black, div, px, white};
use onyx_preview::{Document, Marks, PageSize};
use onyx_ui::ToHsla as _;
use onyx_ui::tokens::{Palette, text};

use super::drawing::{Painted, drawing};
use crate::sheets::{Sheets, rounded_picture};

/// Between a slide and the line that marks it.
const GAP: Pixels = px(3.0);
const LINE: Pixels = px(2.0);
const CORNER: Pixels = px(5.0);
/// What the frame needs on both sides together.
pub(super) const FRAME: f32 = 10.0;

/// How a slide differs from the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mood {
    Usual,
    Chosen,
}

/// The height of small slides for each pixel of width. It is that of most slides, so that
/// one page in another format does not spoil all lines.
pub(super) fn ratio(document: &Document) -> f32 {
    let mut ratios: Vec<_> = document
        .contents()
        .pages
        .iter()
        .map(|page| page.height / page.width)
        .collect();
    ratios.sort_by(f32::total_cmp);
    let middle = ratios.get(ratios.len() / 2);
    middle.map_or(1.0, |ratio| ratio.clamp(0.4, 1.5))
}

/// The largest scale at which a slide fits.
pub(super) fn scale(size: PageSize, width: f32, height: f32) -> f32 {
    (width / size.width).min(height / size.height)
}

/// Where the pictures are taken from.
pub(super) struct Shelf<'a> {
    pub(super) sheets: &'a Sheets,
    pub(super) painted: &'a Painted,
    pub(super) density: f32,
}

/// A slide with what was drawn on it.
pub(super) fn paper(shelf: &Shelf, marks: &Marks, slide: usize, size: PageSize, scale: f32) -> Div {
    let drawn = shelf.sheets.drawn(slide);
    div()
        .relative()
        .w(px(size.width * scale))
        .h(px(size.height * scale))
        .rounded(CORNER)
        .overflow_hidden()
        .bg(white())
        .child(rounded_picture(drawn, scale, shelf.density, CORNER))
        .when(!marks.is_empty(), |paper| {
            paper.child(drawing(marks, slide, shelf.painted, scale))
        })
        // White slides have an edge on a white ground as well.
        .child(
            div()
                .absolute()
                .size_full()
                .rounded(CORNER)
                .border_1()
                .border_color(black().opacity(0.12)),
        )
}

/// A button around a slide.
pub(super) fn framed(
    id: &'static str,
    slide: usize,
    paper: Div,
    mood: Mood,
    palette: &Palette,
) -> impl StatefulInteractiveElement + IntoElement + use<> {
    let ring = match mood {
        Mood::Chosen => palette.accent.hsla(),
        Mood::Usual => black().opacity(0.0),
    };
    let hover = palette.muted.hsla().opacity(0.45);
    div()
        .id((id, slide))
        .role(Role::Button)
        .aria_label(SharedString::from(format!("Go to slide {}", slide + 1)))
        .test_support()
        .flex_none()
        .p(GAP)
        .border(LINE)
        .border_color(ring)
        .rounded(CORNER + GAP + LINE)
        .cursor_pointer()
        .when(mood == Mood::Usual, |frame| {
            frame.hover(|it| it.border_color(hover))
        })
        .child(paper)
}

/// The number of a slide. The one that is on has a coloured ground.
pub(super) fn number(slide: usize, is_current: bool, palette: &Palette) -> Div {
    let number = SharedString::from((slide + 1).to_string());
    div()
        .flex_none()
        .min_w(px(22.0))
        .px(px(6.0))
        .rounded_full()
        .text_center()
        .text_size(text::SMALL)
        .map(|it| {
            if is_current {
                it.bg(palette.accent.hsla())
                    .text_color(palette.on_accent.hsla())
            } else {
                it.text_color(palette.muted.hsla())
            }
        })
        .child(number)
}
