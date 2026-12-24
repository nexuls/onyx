//! Sizes: how much room things take.

use gpui_kit::{Pixels, px};

/// How tightly rows are packed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Density {
    /// As many rows as possible.
    Compact,
    /// A balance that suits a mouse.
    #[default]
    Regular,
    /// Large targets, for touch or tired eyes.
    Comfortable,
}

impl Density {
    /// Every density, from tight to loose.
    pub const ALL: [Self; 3] = [Self::Compact, Self::Regular, Self::Comfortable];

    /// The height of a row in lists and the sidebar.
    #[must_use]
    pub const fn row_height(self) -> Pixels {
        px(match self {
            Self::Compact => 24.0,
            Self::Regular => 32.0,
            Self::Comfortable => 40.0,
        })
    }

    /// The size of an icon inside a row.
    #[must_use]
    pub const fn icon_size(self) -> Pixels {
        px(match self {
            Self::Compact => 14.0,
            Self::Regular => 16.0,
            Self::Comfortable => 20.0,
        })
    }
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
}

/// Corner radii. A nested corner is smaller than the one around it.
pub mod radius {
    use gpui_kit::{Pixels, px};

    /// Buttons, inputs and rows.
    pub const CONTROL: Pixels = px(6.0);
    /// Panels and cards.
    pub const PANEL: Pixels = px(10.0);
    /// Menus and dialogs.
    pub const FLOATING: Pixels = px(14.0);
}
