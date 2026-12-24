//! [`Settings`]: the choices of this slice, and their JSON form.

use std::str::FromStr;

use onyx_fs::Stored;
use serde_json::{Value, json};

use crate::{IconChoice, ThemeChoice};
use onyx_theme::Density;

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// What the user chose. The default is the look of Onyx itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Where the colours come from.
    pub theme: ThemeChoice,
    /// Where the icons come from.
    pub icons: IconChoice,
    /// How tightly rows are packed.
    pub density: Density,
}

impl Stored for Settings {
    const FILE_NAME: &'static str = "appearance.json";
    const TITLE: &'static str = "The appearance settings";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let theme = read(&json, "theme");
        let icons = read(&json, "icons");
        let density = read(&json, "rows");
        let understood =
            json["version"] == VERSION && theme.is_some() && icons.is_some() && density.is_some();
        let settings = Self {
            theme: theme.unwrap_or_default(),
            icons: icons.unwrap_or_default(),
            density: density.unwrap_or_default(),
        };
        (settings, understood)
    }

    fn to_text(&self) -> String {
        let json = json!({
            "version": VERSION,
            "theme": self.theme.to_string(),
            "icons": self.icons.to_string(),
            "rows": self.density.to_string(),
        });
        format!("{json:#}\n")
    }
}

/// A choice from the file, or `None` if it is there but makes no sense.
fn read<T: FromStr + Default>(json: &Value, key: &str) -> Option<T> {
    match json.get(key) {
        // Leaving a key out is a normal way to ask for the default.
        None => Some(T::default()),
        Some(value) => value.as_str()?.parse().ok(),
    }
}

#[cfg(test)]
mod tests {
    use onyx_theme::BuiltIn;

    use super::*;

    #[test]
    fn settings_survive_a_round_trip() {
        let settings = Settings {
            theme: ThemeChoice::BuiltIn(BuiltIn::Marble),
            icons: "pack:Papirus".parse().unwrap(),
            density: Density::Compact,
        };
        assert_eq!(Settings::parse(&settings.to_text()), (settings, true));
    }

    #[test]
    fn a_first_start_shows_strata_with_our_icons() {
        let settings = Settings::default();
        assert_eq!(settings.theme, ThemeChoice::BuiltIn(BuiltIn::Strata));
        assert_eq!(settings.icons, IconChoice::BuiltIn);
    }

    #[test]
    fn a_missing_key_means_the_default() {
        assert_eq!(
            Settings::parse(r#"{"version": 1}"#),
            (Settings::default(), true)
        );
    }

    #[test]
    fn one_bad_value_does_not_lose_the_other() {
        let (settings, understood) =
            Settings::parse(r#"{"version": 1, "theme": 7, "icons": "onyx"}"#);
        assert!(!understood);
        assert_eq!(settings.icons, IconChoice::BuiltIn);
    }

    #[test]
    fn broken_and_newer_files_are_noticed() {
        for text in ["", "{", "[]", "{}", r#"{"version": 2}"#] {
            assert!(!Settings::parse(text).1, "{text:?}");
        }
    }
}
