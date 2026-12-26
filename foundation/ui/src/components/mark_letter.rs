//! The letter behind a file that is not as in the last commit.
//!
//! The letters are those that git and other programs use, so they need no legend.
//! A letter and not only a colour, for everyone who cannot tell the colours apart.

use gpui_kit::prelude::*;
use gpui_kit::{App, FontWeight, Hsla, Pixels, Window, div, px};
use onyx_core::Mark;

use crate::tokens::text;
use crate::{ActiveStrata as _, ToHsla as _};

/// A letter in a place of a fixed width, so that all of them are below each other.
#[derive(IntoElement)]
pub struct MarkLetter(Mark);

impl MarkLetter {
    /// The room for a letter.
    pub const WIDTH: Pixels = px(14.0);

    /// The letter for a mark.
    #[must_use]
    pub const fn new(mark: Mark) -> Self {
        Self(mark)
    }

    pub(super) const fn text(mark: Mark) -> &'static str {
        match mark {
            // No letter, since nothing happened to the folder itself.
            Mark::Inside => "•",
            Mark::Changed => "M",
            Mark::Renamed => "R",
            Mark::Added => "A",
            Mark::New => "U",
            Mark::Conflict => "!",
        }
    }

    /// Its colour, which the name of the file has as well.
    #[must_use]
    pub fn color(mark: Mark, cx: &App) -> Hsla {
        cx.strata().palette().mark(mark).hsla()
    }

    /// What it means, for screen readers.
    #[must_use]
    pub const fn words(mark: Mark) -> &'static str {
        match mark {
            Mark::Inside => "contains changes",
            Mark::Changed => "changed",
            Mark::Renamed => "renamed",
            Mark::Added => "added",
            Mark::New => "not under version control",
            Mark::Conflict => "in conflict",
        }
    }
}

impl RenderOnce for MarkLetter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .w(Self::WIDTH)
            .text_size(text::SMALL)
            .text_center()
            .font_weight(FontWeight::MEDIUM)
            .text_color(Self::color(self.0, cx))
            .child(Self::text(self.0))
    }
}
