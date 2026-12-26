//! How a tab looks.
//!
//! The tab on screen is one surface with the content below it: it has the same
//! colour, covers the line under the strip, and flares out where it meets that
//! line. The other tabs are only words until the pointer comes near.

use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Div, Hsla, Pixels, SharedString, div, px};
use onyx_core::AbsPath;
use onyx_ui::tokens::{Palette, bar, radius, space};
use onyx_ui::{Symbol, ToHsla as _};

/// Of the tabs that are not on screen, and of a tab that is being dragged.
pub(crate) const TAB_HEIGHT: Pixels = px(26.0);
/// Above the tabs.
const ABOVE: Pixels = px(5.0);
/// How far the tab on screen flares out on each side.
pub(crate) const FLARE: Pixels = px(8.0);

/// What a tab says about its content.
#[derive(Clone, Debug, PartialEq)]
pub struct TabLabel {
    /// A few words, shortened when there is no room.
    pub title: SharedString,
    /// The kind of content.
    pub icon: Symbol,
    /// The folder on screen, which takes files that are dropped on the tab.
    pub folder: Option<AbsPath>,
    /// What would be lost with it.
    pub state: TabState,
}

/// Whether a tab can simply be closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabState {
    /// Nothing would be lost.
    #[default]
    Idle,
    /// Nothing would be lost, and the next content may take its place. Its title is
    /// slanted.
    Passing,
    /// It holds something that is not saved, and has a dot to say so.
    Unsaved,
    /// Something in it is still running.
    Running,
}

impl TabState {
    /// Whether closing the tab would lose something.
    #[must_use]
    pub const fn is_precious(self) -> bool {
        match self {
            Self::Idle | Self::Passing => false,
            Self::Unsaved | Self::Running => true,
        }
    }
}

/// Icon and title.
pub(crate) fn face(label: &TabLabel, icon: Hsla) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(space::SMALL)
        .child(
            Icon::new(label.icon)
                .with_size(px(14.0))
                .flex_none()
                .text_color(icon),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                // Not every font has slanted letters, so they are also paler.
                .when(label.state == TabState::Passing, |title| {
                    title.italic().opacity(0.6)
                })
                .child(label.title.clone()),
        )
}

/// The surface of the tab on screen, for the whole height of the strip.
pub(crate) fn surface(width: Pixels, palette: &Palette) -> Div {
    let line = palette.hairline.hsla();
    let sheet = palette.sheet.hsla();
    let height = bar::HEADER - ABOVE;
    // The outline goes straight down only as far as the flares, which carry it
    // on. Both overlap by the width of the line.
    let body = div()
        .absolute()
        .top_0()
        .left_0()
        .w(width)
        .h(height - FLARE)
        .rounded_t(radius::PANEL)
        .border_t_1()
        .border_l_1()
        .border_r_1()
        .border_color(line)
        .bg(sheet);
    let foot = div()
        .absolute()
        .bottom_0()
        .left_0()
        .w(width)
        .h(FLARE)
        .bg(sheet);
    // A flare is a square of the sheet, covered by a rounded corner of the
    // strip. The rounded piece is larger than what shows of it, because a corner
    // takes up at most half of its box.
    let flare = |left: Pixels| {
        let square = div().absolute().bottom_0().left(left).size(FLARE);
        let piece = div()
            .absolute()
            .bottom_0()
            .size(FLARE * 2.0)
            .bg(palette.base.hsla())
            .border_b_1()
            .border_color(line);
        (square.bg(sheet).overflow_hidden(), piece)
    };
    let (left, piece) = flare(px(1.0) - FLARE);
    let left = left.child(piece.right_0().rounded_br(FLARE).border_r_1());
    let (right, piece) = flare(width - px(1.0));
    let right = right.child(piece.left_0().rounded_bl(FLARE).border_l_1());
    div()
        .absolute()
        .top(ABOVE)
        .left_0()
        .w(width)
        .h(height)
        .child(body)
        .child(foot)
        .child(left)
        .child(right)
}

/// A tab in the hand of the user, above everything else.
pub(crate) fn lifted<E: Styled>(tab: E, palette: &Palette) -> E {
    tab.rounded(radius::PANEL)
        .bg(palette.float.hsla())
        .border_1()
        .border_color(palette.hairline.hsla())
        .shadow_md()
}

/// What the pointer lights up on the other tabs: all of the height, so that there
/// is as much below the words as above. It keeps away from the sides, since the tab
/// on screen flares out over the lower corner of its neighbours.
pub(crate) fn shade() -> Div {
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(4.0))
        .right(px(4.0))
        .rounded(radius::CONTROL)
}

/// Where the words of a tab go, and what reacts to the pointer.
pub(crate) fn hit_area(width: Pixels) -> Div {
    div().absolute().top(ABOVE).left_0().w(width).h(TAB_HEIGHT)
}
