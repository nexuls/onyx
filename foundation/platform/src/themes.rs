//! Finds the themes and icon packs installed on this computer.
//!
//! Linux has several theme systems side by side, and all of them are read. On
//! Windows and macOS nothing is offered yet, so Onyx uses its built-in themes
//! there (see APP-15 in `.agents/product/features.md`).

use onyx_theme::{Appearance, CategoryIcons, PackName, SystemColors, ThemeId};

#[cfg(all(unix, not(target_os = "macos")))]
mod freedesktop;

/// A theme the user can choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledTheme {
    /// The name shown to people.
    pub title: String,
    /// What to pass to [`ThemeService::theme`].
    pub id: ThemeId,
    /// Its colours, which had to be read anyway to know that it has any.
    pub colors: SystemColors,
}

/// An icon pack the user can choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconPack {
    /// The name shown to people.
    pub title: String,
    /// The folder of the pack: what to pass to [`ThemeService::icons`].
    pub name: PackName,
    /// Its icons, for the same reason.
    pub icons: CategoryIcons,
}

/// Why a theme or icon pack could not be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ThemeError {
    /// It is not installed, or no longer.
    #[error("not installed")]
    NotFound,
    /// It exists, but holds nothing Onyx can use.
    #[error("installed, but without colours or icons that Onyx can read")]
    Unusable,
    /// Onyx does not read themes from this system.
    #[error("this system offers no themes that Onyx can read")]
    NotOffered,
}

/// Access to the themes of the system. All methods read files and may block.
pub trait ThemeService: Send + Sync {
    /// The themes that can be chosen, sorted by title.
    fn themes(&self) -> Vec<InstalledTheme>;

    /// The icon packs that can be chosen, sorted by title.
    fn icon_packs(&self) -> Vec<IconPack>;

    /// The colours of one theme.
    ///
    /// # Errors
    ///
    /// Fails when the theme is missing or has no colours.
    fn theme(&self, id: &ThemeId) -> Result<SystemColors, ThemeError>;

    /// The colours the desktop uses now.
    ///
    /// # Errors
    ///
    /// Fails when the desktop does not say.
    fn system_theme(&self, appearance: Appearance) -> Result<SystemColors, ThemeError>;

    /// The icons of one pack.
    ///
    /// # Errors
    ///
    /// Fails when the pack is missing or has no icons.
    fn icons(&self, pack: &PackName) -> Result<CategoryIcons, ThemeError>;

    /// The icons the desktop uses now.
    ///
    /// # Errors
    ///
    /// Fails when the desktop does not say.
    fn system_icons(&self) -> Result<CategoryIcons, ThemeError>;
}

/// The themes of the system Onyx runs on.
#[must_use]
pub fn service() -> Box<dyn ThemeService> {
    #[cfg(all(unix, not(target_os = "macos")))]
    return Box::new(freedesktop::Themes::from_env());
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    return Box::new(NoThemes);
}

/// The answer on systems whose themes Onyx cannot read, and in tests.
#[derive(Clone, Copy, Debug)]
pub struct NoThemes;

impl ThemeService for NoThemes {
    fn themes(&self) -> Vec<InstalledTheme> {
        Vec::new()
    }

    fn icon_packs(&self) -> Vec<IconPack> {
        Vec::new()
    }

    fn theme(&self, _: &ThemeId) -> Result<SystemColors, ThemeError> {
        Err(ThemeError::NotOffered)
    }

    fn system_theme(&self, _: Appearance) -> Result<SystemColors, ThemeError> {
        Err(ThemeError::NotOffered)
    }

    fn icons(&self, _: &PackName) -> Result<CategoryIcons, ThemeError> {
        Err(ThemeError::NotOffered)
    }

    fn system_icons(&self) -> Result<CategoryIcons, ThemeError> {
        Err(ThemeError::NotOffered)
    }
}
