//! What the charts of git share: a title, and at its end what is below the pointer.
//!
//! Numbers stand in that line and not in a bubble, which would cover what is beside it.

use gpui_kit::prelude::*;
use gpui_kit::{App, Bounds, Div, FontWeight, Pixels, Point, SharedString, div};
use onyx_ui::tokens::{space, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, figures};

use crate::numbers::colored;

mod bars;
mod grid;

pub(crate) use bars::{Bar, Bars};
pub(crate) use grid::{Cell, Grid, Room};

/// The line above a chart. `said` is about what is below the pointer, or about all.
fn above(title: SharedString, said: SharedString, cx: &App) -> Div {
    let palette = cx.strata().palette();
    div()
        .flex()
        .items_baseline()
        .justify_between()
        .gap(space::MEDIUM)
        .child(
            div()
                .flex_none()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child(title),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(text::SMALL)
                .text_color(palette.muted.hsla())
                .font_features(figures())
                .child(colored(said, palette.sheet, cx)),
        )
}

/// Which of `count` equal parts from left to right a point is in.
fn part_at(bounds: Bounds<Pixels>, at: Point<Pixels>, count: usize) -> Option<usize> {
    let across = at.x - bounds.left();
    if count == 0 || across < Pixels::ZERO || across >= bounds.size.width {
        return None;
    }
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "positive, and a chart has few parts"
    )]
    let part = (across / bounds.size.width * count as f32) as usize;
    Some(part.min(count - 1))
}

/// As a number for drawing, where a pixel more or less is nothing.
#[expect(clippy::cast_precision_loss, reason = "it is only drawn")]
pub(crate) const fn drawn(number: u64) -> f32 {
    number as f32
}
