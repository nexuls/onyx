//! Sizes: how much room things take.

use gpui_kit::{Pixels, px};
use onyx_theme::{Density, Panes};

/// What a density means in pixels.
pub trait RowSizes {
    /// The height of a row in lists.
    fn row_height(self) -> Pixels;

    /// The size of an icon inside a row.
    fn icon_size(self) -> Pixels;
}

impl RowSizes for Density {
    fn row_height(self) -> Pixels {
        px(match self {
            Self::Compact => 24.0,
            Self::Regular => 28.0,
            Self::Comfortable => 36.0,
        })
    }

    fn icon_size(self) -> Pixels {
        px(match self {
            Self::Compact => 14.0,
            Self::Regular => 16.0,
            Self::Comfortable => 18.0,
        })
    }
}

/// What the layout of the panes means in pixels.
pub trait PaneSizes {
    /// From the edges of the window to the panes and to what is in the sidebar.
    fn around(self) -> Pixels;

    /// From one pane to the next.
    fn between(self) -> Pixels;

    /// The corners of a pane.
    fn corner(self) -> Pixels;

    /// Free space at the right edge of the sidebar. Cards have their gap there already.
    fn beside_sidebar(self) -> Pixels;
}

impl PaneSizes for Panes {
    fn around(self) -> Pixels {
        match self {
            Self::Cards => space::GAP,
            Self::Joined => px(0.0),
        }
    }

    fn between(self) -> Pixels {
        match self {
            Self::Cards => space::GAP,
            // Filled by a line.
            Self::Joined => px(1.0),
        }
    }

    fn corner(self) -> Pixels {
        match self {
            Self::Cards => radius::CARD,
            Self::Joined => px(0.0),
        }
    }

    fn beside_sidebar(self) -> Pixels {
        match self {
            Self::Cards => px(0.0),
            Self::Joined => space::GAP,
        }
    }
}

/// The sizes of words.
pub mod text {
    use gpui_kit::{Pixels, Rems, px, rems};

    /// Everything that is sized by the letters follows this one. The words in lists and
    /// on buttons, `text_sm`, are an eighth smaller.
    pub const BASE: Pixels = px(15.0);
    /// What stands back, and everything in narrow places: 12 pixels.
    pub const SMALL: Rems = rems(0.8);
}

/// Gaps and padding, on a grid of 4 pixels.
pub mod space {
    use gpui_kit::{Pixels, px};

    /// Between an icon and its label.
    pub const TIGHT: Pixels = px(4.0);
    /// Inside controls and rows.
    pub const SMALL: Pixels = px(8.0);
    /// Between groups.
    pub const MEDIUM: Pixels = px(16.0);
    /// Around whole areas.
    pub const LARGE: Pixels = px(24.0);
    /// Between the cards that make up the window, and around them.
    pub const GAP: Pixels = px(8.0);
}

/// Heights of the rows that frame an area.
pub mod bar {
    use gpui_kit::{Pixels, px};

    /// Tabs, and the head of the sidebar beside them.
    pub const HEADER: Pixels = px(36.0);
    /// Quiet information at the bottom.
    pub const FOOTER: Pixels = px(36.0);
}

/// Heights of buttons. Each leaves space around its icon or words.
pub mod button {
    use gpui_kit::{Pixels, px};

    /// In a row of a list, a tab or a status bar.
    pub const ROW: Pixels = px(24.0);
    /// In a toolbar, a header or a card.
    pub const BAR: Pixels = px(28.0);
    /// On its own, or at the end of a dialog.
    pub const OPEN: Pixels = px(32.0);
}

/// The rows of menus.
pub mod menu {
    use gpui_kit::{Pixels, px};

    /// Shorter labels do not make a menu narrower.
    pub const NARROWEST: Pixels = px(220.0);
    /// The height of a row.
    pub const ROW: Pixels = px(26.0);
    /// The size of an icon.
    pub const ICON: Pixels = px(16.0);
    /// Between the icon and the words.
    pub const AFTER_ICON: Pixels = px(10.0);
}

/// Corner radii. A nested corner is smaller than the one around it.
pub mod radius {
    use gpui_kit::{Pixels, px};

    /// Buttons, inputs and rows.
    pub const CONTROL: Pixels = px(8.0);
    /// Small cards inside an area.
    pub const PANEL: Pixels = px(10.0);
    /// The large cards that make up the window.
    pub const CARD: Pixels = px(14.0);
    /// Menus and dialogs.
    pub const FLOATING: Pixels = px(14.0);
}
