//! What the user can choose, and how each choice is written down.
//!
//! In the settings file a choice is one word: `system`, `onyx:basalt`,
//! `gtk:Adwaita`, `pack:Papirus`. Only an installed theme for light and one for dark take two,
//! see [`crate::Settings`]. People edit such files by hand, so the words
//! are meant to be guessed.

use std::fmt;
use std::str::FromStr;

use onyx_theme::{Appearance, BuiltIn, PackName, ThemeId};

/// Where the colours come from. Which side of a theme is on screen, the light or the dark one,
/// is up to [`Brightness`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    /// The colours the desktop uses, now and after it changes.
    System,
    /// A theme that comes with Onyx.
    BuiltIn(BuiltIn),
    /// A theme installed for another toolkit, which is only light or only dark.
    Installed(ThemeId),
    /// Two installed themes that are the sides of one.
    InstalledPair {
        /// While it is light.
        light: ThemeId,
        /// While it is dark.
        dark: ThemeId,
    },
}

impl Default for ThemeChoice {
    /// The look of Onyx itself.
    fn default() -> Self {
        Self::BuiltIn(BuiltIn::Strata)
    }
}

impl ThemeChoice {
    /// Whether light and dark look different. Many installed themes are only one of them.
    #[must_use]
    pub const fn has_both(&self) -> bool {
        match self {
            Self::Installed(_) => false,
            Self::System | Self::BuiltIn(_) | Self::InstalledPair { .. } => true,
        }
    }

    /// Whether this is the card for `chosen`. A single theme from a file belongs to its pair.
    #[must_use]
    pub fn stands_for(&self, chosen: &Self) -> bool {
        match (self, chosen) {
            (Self::InstalledPair { light, dark }, Self::Installed(one)) => {
                light == one || dark == one
            }
            _ => self == chosen,
        }
    }
}

/// Light or dark, for all themes that come in both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Brightness {
    /// As the desktop wants it, now and after it changes.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

onyx_fs::words!(Brightness {
    Brightness::System => "system",
    Brightness::Light => "light",
    Brightness::Dark => "dark",
});

impl Brightness {
    /// What to show while the desktop wants `system`.
    #[must_use]
    pub const fn given(self, system: Appearance) -> Appearance {
        match self {
            Self::System => system,
            Self::Light => Appearance::Light,
            Self::Dark => Appearance::Dark,
        }
    }
}

/// Where the icons of files and folders come from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum IconChoice {
    /// The icon pack the desktop uses, now and after it changes.
    System,
    /// The icons that come with Onyx.
    #[default]
    BuiltIn,
    /// An installed icon pack.
    Pack(PackName),
}

/// The text is not a choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a known choice")]
pub struct ChoiceError;

/// A pair is only for people, and not read again.
impl fmt::Display for ThemeChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::System => f.write_str("system"),
            Self::BuiltIn(theme) => write!(f, "onyx:{}", theme.key()),
            Self::Installed(id) => id.fmt(f),
            Self::InstalledPair { light, dark } => write!(f, "{light} and {dark}"),
        }
    }
}

impl FromStr for ThemeChoice {
    type Err = ChoiceError;

    fn from_str(text: &str) -> Result<Self, ChoiceError> {
        if text == "system" {
            return Ok(Self::System);
        }
        match text.strip_prefix("onyx:") {
            Some(key) => BuiltIn::from_key(key).map(Self::BuiltIn).ok_or(ChoiceError),
            None => text.parse().map(Self::Installed).map_err(|_| ChoiceError),
        }
    }
}

impl fmt::Display for IconChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::System => f.write_str("system"),
            Self::BuiltIn => f.write_str("onyx"),
            Self::Pack(name) => write!(f, "pack:{}", name.as_str()),
        }
    }
}

impl FromStr for IconChoice {
    type Err = ChoiceError;

    fn from_str(text: &str) -> Result<Self, ChoiceError> {
        match text {
            "system" => Ok(Self::System),
            "onyx" => Ok(Self::BuiltIn),
            _ => {
                let name = text.strip_prefix("pack:").ok_or(ChoiceError)?;
                name.parse().map(Self::Pack).map_err(|_| ChoiceError)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_a_round_trip() {
        for text in ["system", "onyx:basalt", "gtk:adw-gtk3", "kde:Breeze Dark"] {
            assert_eq!(text.parse::<ThemeChoice>().unwrap().to_string(), text);
        }
        for text in ["system", "onyx", "pack:Papirus"] {
            assert_eq!(text.parse::<IconChoice>().unwrap().to_string(), text);
        }
    }

    #[test]
    fn nonsense_is_refused() {
        for text in ["", "onyx:", "onyx:nope", "gtk:../x", "Papirus"] {
            assert_eq!(text.parse::<ThemeChoice>(), Err(ChoiceError), "{text:?}");
        }
        for text in ["", "pack:", "pack:/etc", "Papirus"] {
            assert_eq!(text.parse::<IconChoice>(), Err(ChoiceError), "{text:?}");
        }
    }
}
