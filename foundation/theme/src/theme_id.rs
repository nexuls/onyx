//! [`ThemeId`] and [`PackName`]: which installed theme or icon pack is meant.
//!
//! Both are stored in the settings file and later used to find files, so a
//! name is parsed as a single path component. An edited settings file cannot
//! make Onyx read `../../elsewhere`.

use std::fmt;
use std::str::FromStr;

use onyx_core::EntryName;

/// The toolkit an installed theme was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ThemeKind {
    /// A GTK 3 or GTK 4 theme.
    Gtk,
    /// A KDE colour scheme.
    Kde,
    /// A colour scheme for qt5ct or qt6ct.
    Qt,
}

impl ThemeKind {
    const ALL: [Self; 3] = [Self::Gtk, Self::Kde, Self::Qt];

    const fn key(self) -> &'static str {
        match self {
            Self::Gtk => "gtk",
            Self::Kde => "kde",
            Self::Qt => "qt",
        }
    }

    /// The name shown to people.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Gtk => "GTK",
            Self::Kde => "KDE",
            Self::Qt => "Qt",
        }
    }
}

/// The toolkit and name of an installed theme, written as `gtk:Name`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThemeId {
    kind: ThemeKind,
    name: String,
}

/// The name of an icon pack: the name of its folder, one path component.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackName(String);

impl PackName {
    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for PackName {
    type Err = ThemeIdError;

    fn from_str(name: &str) -> Result<Self, ThemeIdError> {
        EntryName::parse(name).map_err(|_| ThemeIdError)?;
        Ok(Self(name.to_owned()))
    }
}

/// The text does not name a theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a theme name")]
pub struct ThemeIdError;

impl ThemeId {
    /// Builds an id from the file or folder name of a theme.
    ///
    /// # Errors
    ///
    /// Fails when the name is not a single path component.
    pub fn new(kind: ThemeKind, name: &str) -> Result<Self, ThemeIdError> {
        EntryName::parse(name).map_err(|_| ThemeIdError)?;
        Ok(Self {
            kind,
            name: name.to_owned(),
        })
    }

    /// The toolkit the theme was made for.
    #[must_use]
    pub fn kind(&self) -> ThemeKind {
        self.kind
    }

    /// The name of its file or folder, always a single path component.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Display for ThemeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.kind.key(), self.name)
    }
}

impl FromStr for ThemeId {
    type Err = ThemeIdError;

    fn from_str(text: &str) -> Result<Self, ThemeIdError> {
        let (kind, name) = text.split_once(':').ok_or(ThemeIdError)?;
        let kind = ThemeKind::ALL.into_iter().find(|known| known.key() == kind);
        Self::new(kind.ok_or(ThemeIdError)?, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_survive_a_round_trip() {
        let mut texts = vec!["gtk:adw-gtk3-dark", "kde:Breeze Dark"];
        // Windows has no files with a colon in the name, so no theme can have one either.
        if !cfg!(windows) {
            texts.push("qt:a:b");
        }
        for text in texts {
            assert_eq!(text.parse::<ThemeId>().unwrap().to_string(), text);
        }
    }

    #[test]
    fn ids_cannot_point_outside_the_theme_folders() {
        for text in [
            "",
            "gtk",
            "gtk:",
            "tk:x",
            "gtk:..",
            "gtk:../x",
            "gtk:/etc/passwd",
        ] {
            assert_eq!(text.parse::<ThemeId>(), Err(ThemeIdError), "{text:?}");
        }
        assert_eq!("..".parse::<PackName>(), Err(ThemeIdError));
    }
}
