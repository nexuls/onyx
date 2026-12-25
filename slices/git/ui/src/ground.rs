//! [`Ground`]: what a view lies on.
//!
//! The views draw no background of their own, because it would cover the round corners
//! of whatever they lie on. What fades out, or is hollow, has to know its color though.

use gpui_kit::Hsla;
use onyx_ui::tokens::{Color, Palette};
use onyx_ui::{ToHsla as _, hover_on_base};

/// What a view lies on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ground {
    /// A pane with tabs.
    #[default]
    Sheet,
    /// The window itself, as in the sidebar.
    Base,
}

impl Ground {
    pub(crate) const fn color(self, palette: &Palette) -> Color {
        match self {
            Self::Sheet => palette.sheet,
            Self::Base => palette.base,
        }
    }

    /// The color of a row below the pointer.
    pub(crate) fn hover(self, palette: &Palette) -> Hsla {
        match self {
            Self::Sheet => palette.hover.hsla(),
            Self::Base => hover_on_base(palette),
        }
    }
}
