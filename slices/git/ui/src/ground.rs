//! [`Ground`]: what a view lies on.
//!
//! The views draw no background of their own, because it would cover the round corners
//! of whatever they lie on. What fades out, or is hollow, has to know its color though.
//! The sidebar is narrow as well, so everything is smaller there.

use gpui_kit::{App, Hsla, Pixels, Styled, px};
use onyx_ui::tokens::{Color, Palette, RowSizes as _, text};
use onyx_ui::{ActiveStrata as _, ToHsla as _, hover_on_base};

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

    /// The height of a file in a list.
    pub(crate) fn row(self, cx: &App) -> Pixels {
        match self {
            Self::Sheet => cx.strata().density.row_height(),
            Self::Base => px(24.0),
        }
    }

    /// The height of a commit: two lines in a tab, and one in the sidebar.
    pub(crate) fn commit(self, cx: &App) -> Pixels {
        match self {
            Self::Sheet => cx.strata().density.row_height() + px(18.0),
            Self::Base => px(24.0),
        }
    }

    /// The size of the text in lists.
    pub(crate) fn text<E: Styled>(self, element: E) -> E {
        match self {
            Self::Sheet => element.text_sm(),
            Self::Base => element.text_size(text::SMALL),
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
