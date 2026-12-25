//! The themes that come with Onyx, available on every system.
//!
//! To add one, add a variant and a few colours: [`Palette::derive`] does the
//! rest. One that must match its original exactly is a file beside `strata.rs`. Names are stored in the settings file, so do not change them.

use crate::{Appearance, Color, Palette, SystemColors};

/// A theme that is part of Onyx.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltIn {
    /// The look of Onyx, which is dark like its logo.
    Strata,
    /// The same look on paper.
    StrataLight,
    /// The dark colours of GitHub.
    GitHubDark,
    /// The light colours of GitHub.
    GitHubLight,
    /// Cool, dark and blue.
    Basalt,
    /// Cool, bright and quiet.
    Marble,
    /// Black and white, for the best readability.
    Contrast,
}

impl BuiltIn {
    /// Every built-in theme, in the order offered to users.
    pub const ALL: [Self; 7] = [
        Self::Strata,
        Self::StrataLight,
        Self::GitHubDark,
        Self::GitHubLight,
        Self::Basalt,
        Self::Marble,
        Self::Contrast,
    ];

    /// The name in the settings file.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Strata => "strata",
            Self::StrataLight => "strata-light",
            Self::GitHubDark => "github-dark",
            Self::GitHubLight => "github-light",
            Self::Basalt => "basalt",
            Self::Marble => "marble",
            Self::Contrast => "contrast",
        }
    }

    /// Finds a theme by its name in the settings file.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        // Its name while plain "strata" still followed the system.
        if key == "strata-dark" {
            return Some(Self::Strata);
        }
        Self::ALL.into_iter().find(|theme| theme.key() == key)
    }

    /// The name shown to people.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Strata => "Strata",
            Self::StrataLight => "Strata Light",
            Self::GitHubDark => "GitHub Dark",
            Self::GitHubLight => "GitHub Light",
            Self::Basalt => "Basalt",
            Self::Marble => "Marble",
            Self::Contrast => "High Contrast",
        }
    }

    /// The colours. `system` matters only to themes that follow it.
    #[must_use]
    pub fn palette(self, system: Appearance) -> Palette {
        let of = |window, view, text, accent| {
            Palette::derive(&SystemColors {
                window: Color::hex(window),
                view: Color::hex(view),
                text: Color::hex(text),
                accent: Some(Color::hex(accent)),
                danger: None,
            })
        };
        match self {
            Self::Strata => Palette::strata(Appearance::Dark).clone(),
            Self::StrataLight => Palette::strata(Appearance::Light).clone(),
            Self::GitHubDark => Palette::github(Appearance::Dark).clone(),
            Self::GitHubLight => Palette::github(Appearance::Light).clone(),
            Self::Basalt => of(0x12_161C, 0x19_1E26, 0xE3_E8EF, 0x6F_B1F0),
            Self::Marble => of(0xE9_EDF1, 0xF9_FBFC, 0x18_1D23, 0x2B_5FA8),
            Self::Contrast => match system {
                Appearance::Dark => of(0x00_0000, 0x00_0000, 0xFF_FFFF, 0xFF_D84A),
                Appearance::Light => of(0xFF_FFFF, 0xFF_FFFF, 0x00_0000, 0x00_3FA8),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::tests::unreadable_pairs;

    #[test]
    fn every_theme_is_readable_in_light_and_dark() {
        for theme in BuiltIn::ALL {
            for system in [Appearance::Light, Appearance::Dark] {
                let pairs = unreadable_pairs(&theme.palette(system));
                assert_eq!(pairs, Vec::<String>::new(), "{theme:?}");
            }
        }
    }

    #[test]
    fn keys_find_their_theme() {
        for theme in BuiltIn::ALL {
            assert_eq!(BuiltIn::from_key(theme.key()), Some(theme));
        }
        assert_eq!(BuiltIn::from_key("strata-dark"), Some(BuiltIn::Strata));
        assert_eq!(BuiltIn::from_key("unknown"), None);
    }

    #[test]
    fn strata_is_dark_whatever_the_system_prefers() {
        for system in [Appearance::Light, Appearance::Dark] {
            assert_eq!(BuiltIn::Strata.palette(system).appearance, Appearance::Dark);
        }
    }
}
