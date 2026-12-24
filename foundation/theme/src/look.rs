//! [`Look`]: everything a theme choice decides, ready to be drawn.

use std::sync::Arc;

use crate::{Appearance, CategoryIcons, Palette};

/// The colours and icons of the app. Cheap to clone.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The colours.
    pub palette: Arc<Palette>,
    /// The icons of files and folders.
    pub icons: Arc<CategoryIcons>,
}

impl Look {
    /// The look of Onyx itself: Strata with our own icons.
    #[must_use]
    pub fn strata(appearance: Appearance) -> Self {
        Self::from(Palette::strata(appearance).clone())
    }
}

impl From<Palette> for Look {
    /// The palette with our own icons.
    fn from(palette: Palette) -> Self {
        Self {
            palette: Arc::new(palette),
            icons: Arc::default(),
        }
    }
}
