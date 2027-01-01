//! [`Settings`]: the choices of this slice, and their JSON form.

use std::str::FromStr;

use onyx_fs::{Field as _, Fields, Stored};
use onyx_theme::{Appearance, Color, Density, Fonts, Panes};
use serde_json::{Value, json};

use crate::{Brightness, IconChoice, ThemeChoice};

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// What the user chose. The default is the look of Onyx itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Light or dark.
    pub brightness: Brightness,
    /// Where the colours come from.
    pub theme: ThemeChoice,
    /// A colour for buttons and marks in place of that of the theme.
    pub accent: Option<Color>,
    /// Where the icons come from.
    pub icons: IconChoice,
    /// How tightly rows are packed.
    pub density: Density,
    /// How the parts of the window lie beside each other.
    pub panes: Panes,
    /// The letters.
    pub fonts: Fonts,
}

impl Settings {
    /// Goes from light to dark, or back. `system` is what the desktop wants.
    pub const fn switch_brightness(&mut self, system: Appearance) {
        self.brightness = match self.brightness.given(system) {
            Appearance::Light => Brightness::Dark,
            Appearance::Dark => Brightness::Light,
        };
    }
}

impl Stored for Settings {
    const FILE_NAME: &'static str = "appearance.json";
    const TITLE: &'static str = "The appearance settings";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let mut understood = json["version"] == VERSION;
        let usual = Self::default();
        let mut brightness = usual.brightness;
        let theme = if json.get("theme").is_some() {
            brightness = side_of(&json["theme"]).unwrap_or(brightness);
            read(&json, "theme", &mut understood)
        } else {
            read_pair(&json, &mut understood)
        };
        let mut fields = Fields::parse(text);
        let accent = fields.read::<Option<String>>("accent", None);
        let color = accent.as_deref().and_then(Color::parse_hex);
        understood &= accent.is_some() == color.is_some();
        let settings = Self {
            brightness: match fields.read("brightness", usual.brightness) {
                Brightness::System => brightness,
                chosen @ (Brightness::Light | Brightness::Dark) => chosen,
            },
            theme,
            accent: color,
            icons: read(&json, "icons", &mut understood),
            density: read(&json, "rows", &mut understood),
            panes: read(&json, "panes", &mut understood),
            fonts: Fonts {
                interface: fields.read("font", usual.fonts.interface),
                interface_size: fields.read("font size", usual.fonts.interface_size),
                code: fields.read("code font", usual.fonts.code),
                code_size: fields.read("code font size", usual.fonts.code_size),
            },
        };
        (settings, understood && fields.understood())
    }

    fn to_text(&self) -> String {
        let mut json = json!({
            "version": VERSION,
            "brightness": self.brightness.write(),
            "accent": self.accent.map(Color::to_css),
            "icons": self.icons.to_string(),
            "rows": self.density.to_string(),
            "panes": self.panes.to_string(),
            "font": self.fonts.interface,
            "font size": self.fonts.interface_size.write(),
            "code font": self.fonts.code,
            "code font size": self.fonts.code_size.write(),
        });
        match &self.theme {
            ThemeChoice::InstalledPair { light, dark } => {
                json["light theme"] = light.to_string().into();
                json["dark theme"] = dark.to_string().into();
            }
            one @ (ThemeChoice::System | ThemeChoice::BuiltIn(_) | ThemeChoice::Installed(_)) => {
                json["theme"] = one.to_string().into();
            }
        }
        format!("{json:#}\n")
    }
}

/// A choice from the file. Leaving it out is a normal way to ask for the default.
fn read<T: FromStr + Default>(json: &Value, key: &str, understood: &mut bool) -> T {
    let Some(value) = json.get(key) else {
        return T::default();
    };
    let choice = value.as_str().and_then(|word| word.parse().ok());
    *understood &= choice.is_some();
    choice.unwrap_or_default()
}

/// Two installed themes. Of two others only the dark one is kept, as they have both sides
/// themselves.
fn read_pair(json: &Value, understood: &mut bool) -> ThemeChoice {
    let light = read(json, "light theme", understood);
    let dark = read(json, "dark theme", understood);
    match (light, dark) {
        (ThemeChoice::Installed(light), ThemeChoice::Installed(dark)) => {
            ThemeChoice::InstalledPair { light, dark }
        }
        (_, dark) => dark,
    }
}

/// Light and dark were themes of their own once. Who chose one goes on to see it.
fn side_of(theme: &Value) -> Option<Brightness> {
    match theme.as_str()? {
        "onyx:strata-light" | "onyx:github-light" | "onyx:marble" => Some(Brightness::Light),
        "onyx:github-dark" => Some(Brightness::Dark),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use onyx_core::Within;
    use onyx_theme::BuiltIn;

    use super::*;

    #[test]
    fn settings_survive_a_round_trip() {
        let installed = |id: &str| id.parse().unwrap();
        let pair = ThemeChoice::InstalledPair {
            light: installed("gtk:Sea"),
            dark: installed("gtk:Sea-dark"),
        };
        for theme in [ThemeChoice::BuiltIn(BuiltIn::Basalt), pair] {
            let settings = Settings {
                brightness: Brightness::Dark,
                theme,
                accent: Some(Color::hex(0x12_3456)),
                icons: "pack:Papirus".parse().unwrap(),
                density: Density::Compact,
                panes: Panes::Joined,
                fonts: Fonts {
                    interface: Some("Inter".into()),
                    interface_size: Within::nearest(18),
                    code: None,
                    code_size: Within::nearest(11),
                },
            };
            assert_eq!(Settings::parse(&settings.to_text()), (settings, true));
        }
    }

    #[test]
    fn light_and_dark_are_sides_of_every_theme() {
        let mut settings = Settings::default();
        settings.switch_brightness(Appearance::Dark);
        assert_eq!(settings.brightness, Brightness::Light);
        settings.switch_brightness(Appearance::Dark);
        assert_eq!(settings.brightness, Brightness::Dark);
        assert_eq!(settings.theme, ThemeChoice::default());
    }

    #[test]
    fn a_side_that_was_a_theme_once_stays_on_screen() {
        let read = |theme: &str| {
            let text = format!(r#"{{"version": 1, "theme": "{theme}"}}"#);
            let (settings, understood) = Settings::parse(&text);
            assert!(understood);
            (settings.theme, settings.brightness)
        };
        let basalt = ThemeChoice::BuiltIn(BuiltIn::Basalt);
        assert_eq!(read("onyx:marble"), (basalt.clone(), Brightness::Light));
        assert_eq!(read("onyx:basalt"), (basalt, Brightness::System));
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
