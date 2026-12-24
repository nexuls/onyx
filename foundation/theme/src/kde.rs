//! KDE colour schemes: `*.colors` files, and `kdeglobals`, which has the same
//! sections once Plasma has applied a scheme.

use crate::ini::Ini;
use crate::{Color, SystemColors};

/// Reads the colours, or returns `None` when the main ones are missing.
#[must_use]
pub fn parse(text: &str) -> Option<SystemColors> {
    let ini = Ini::new(text);
    let color = |section, key| ini.get(section, key).and_then(parse_color);
    Some(SystemColors {
        window: color("Colors:Window", "BackgroundNormal")?,
        view: color("Colors:View", "BackgroundNormal")?,
        text: color("Colors:View", "ForegroundNormal")?,
        // An accent the user picked wins over the one in the scheme.
        accent: color("General", "AccentColor")
            .or_else(|| color("Colors:Selection", "BackgroundNormal")),
        danger: color("Colors:View", "ForegroundNegative"),
    })
}

/// The name of the applied scheme in `kdeglobals`. Some tools write only this.
#[must_use]
pub fn applied_scheme(kdeglobals: &str) -> Option<&str> {
    let ini = Ini::new(kdeglobals);
    ini.get("General", "ColorScheme")
        .or_else(|| ini.get("UiSettings", "ColorScheme"))
}

/// The name of the icon theme in `kdeglobals`.
#[must_use]
pub fn icon_theme(kdeglobals: &str) -> Option<&str> {
    Ini::new(kdeglobals).get("Icons", "Theme")
}

/// The name a scheme shows to people.
#[must_use]
pub fn title(text: &str) -> Option<&str> {
    Ini::new(text).get("General", "Name")
}

/// KDE writes `r,g,b`, `r,g,b,a` or `#rrggbb`.
fn parse_color(text: &str) -> Option<Color> {
    if text.starts_with('#') {
        return Color::parse_hex(text);
    }
    let mut parts = text.split(',').map(|part| part.trim().parse::<u8>().ok());
    Some(Color::rgb(parts.next()??, parts.next()??, parts.next()??))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEME: &str = "\
[General]
Name=Dusk
[Colors:Header][Inactive]
BackgroundNormal=1,1,1
[Colors:Selection]
BackgroundNormal=142,207,242
[Colors:View]
BackgroundNormal=15,20,23
ForegroundNormal=223,227,231
ForegroundNegative=#ffb4ab
[Colors:Window]
BackgroundNormal=27,32,35
";

    #[test]
    fn a_scheme_gives_all_colours() {
        let colors = parse(SCHEME).unwrap();
        assert_eq!(colors.window, Color::rgb(27, 32, 35));
        assert_eq!(colors.view, Color::rgb(15, 20, 23));
        assert_eq!(colors.accent, Some(Color::rgb(142, 207, 242)));
        assert_eq!(colors.danger, Some(Color::hex(0xFF_B4AB)));
        assert_eq!(title(SCHEME), Some("Dusk"));
    }

    #[test]
    fn a_chosen_accent_wins() {
        let text = SCHEME.replace("Name=Dusk", "AccentColor=1,2,3");
        assert_eq!(parse(&text).unwrap().accent, Some(Color::rgb(1, 2, 3)));
    }

    #[test]
    fn incomplete_schemes_are_refused() {
        assert_eq!(parse("[Icons]\nTheme=breeze\n"), None);
        assert_eq!(parse(&SCHEME.replace("15,20,23", "15,20")), None);
        assert_eq!(parse(&SCHEME.replace("15,20,23", "15,20,999")), None);
    }
}
