//! The themes that come with Onyx, available on every system.
//!
//! To add one, add a variant and a few colours: [`Palette::derive`] does the
//! rest. One that must match its original exactly is a file beside `strata.rs`. Names are stored in the settings file, so do not change them.

use crate::{Appearance, Color, Palette, SystemColors};

/// A theme that is part of Onyx. Each comes in light and in dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltIn {
    /// The look of Onyx.
    Strata,
    /// The colours of GitHub.
    GitHub,
    /// Cool, and blue in the dark. Its light side is Marble.
    Basalt,
    /// Black and white, for the best readability.
    Contrast,
}

impl BuiltIn {
    /// Every built-in theme, in the order offered to users.
    pub const ALL: [Self; 4] = [Self::Strata, Self::GitHub, Self::Basalt, Self::Contrast];

    /// The name in the settings file.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Strata => "strata",
            Self::GitHub => "github",
            Self::Basalt => "basalt",
            Self::Contrast => "contrast",
        }
    }

    /// Finds a theme by its name in the settings file.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            // Each side was a theme of its own once.
            "strata-dark" | "strata-light" => Some(Self::Strata),
            "github-dark" | "github-light" => Some(Self::GitHub),
            "marble" => Some(Self::Basalt),
            _ => Self::ALL.into_iter().find(|theme| theme.key() == key),
        }
    }

    /// The name shown to people.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Strata => "Strata",
            Self::GitHub => "GitHub",
            Self::Basalt => "Basalt",
            Self::Contrast => "High Contrast",
        }
    }

    /// The colours for light or for dark.
    #[must_use]
    pub fn palette(self, appearance: Appearance) -> Palette {
        let of = |window, view, text, accent| {
            Palette::derive(&SystemColors {
                window: Color::hex(window),
                view: Color::hex(view),
                text: Color::hex(text),
                accent: Some(Color::hex(accent)),
                danger: None,
            })
        };
        match (self, appearance) {
            (Self::Strata, _) => Palette::strata(appearance).clone(),
            (Self::GitHub, _) => Palette::github(appearance).clone(),
            (Self::Basalt, Appearance::Dark) => of(0x12_161C, 0x19_1E26, 0xE3_E8EF, 0x6F_B1F0),
            (Self::Basalt, Appearance::Light) => of(0xE9_EDF1, 0xF9_FBFC, 0x18_1D23, 0x2B_5FA8),
            (Self::Contrast, Appearance::Dark) => of(0x00_0000, 0x00_0000, 0xFF_FFFF, 0xFF_D84A),
            (Self::Contrast, Appearance::Light) => of(0xFF_FFFF, 0xFF_FFFF, 0x00_0000, 0x00_3FA8),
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
    fn every_theme_is_as_light_or_dark_as_asked() {
        for theme in BuiltIn::ALL {
            for wanted in [Appearance::Light, Appearance::Dark] {
                assert_eq!(theme.palette(wanted).appearance, wanted, "{theme:?}");
            }
        }
    }

    #[test]
    fn keys_find_their_theme() {
        for theme in BuiltIn::ALL {
            assert_eq!(BuiltIn::from_key(theme.key()), Some(theme));
        }
        assert_eq!(BuiltIn::from_key("strata-dark"), Some(BuiltIn::Strata));
        assert_eq!(BuiltIn::from_key("marble"), Some(BuiltIn::Basalt));
        assert_eq!(BuiltIn::from_key("unknown"), None);
    }
}
