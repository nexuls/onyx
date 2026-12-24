//! The colours of Adwaita, the theme built into GTK.
//!
//! Adwaita has no files to read, yet it is what most GNOME users see. Its
//! colours are written out here as a style sheet, which other sheets can be
//! appended to. The values come from the libadwaita documentation.

use crate::Appearance;

/// Adwaita as a style sheet, with one of GNOME's named accents.
#[must_use]
pub fn adwaita(appearance: Appearance, accent: Option<&str>) -> String {
    let (window, view, text, danger) = match appearance {
        Appearance::Light => ("#fafafb", "#ffffff", "#333338", "#c30000"),
        Appearance::Dark => ("#222226", "#1d1d20", "#ffffff", "#ff938c"),
    };
    let accent = match accent.unwrap_or_default() {
        "teal" => "#2190a4",
        "green" => "#3a944a",
        "yellow" => "#c88800",
        "orange" => "#ed5b00",
        "red" => "#e62d42",
        "pink" => "#d56199",
        "purple" => "#9141ac",
        "slate" => "#6f8396",
        // Blue is the default, and what an accent we do not know becomes.
        _ => "#3584e4",
    };
    format!(
        "@define-color window_bg_color {window};
@define-color view_bg_color {view};
@define-color view_fg_color {text};
@define-color error_color {danger};
@define-color accent_bg_color {accent};
"
    )
}

#[cfg(test)]
mod tests {
    use super::adwaita;
    use crate::{Appearance, Color, gtk};

    #[test]
    fn both_variants_are_complete() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let colors = gtk::parse(&adwaita(appearance, Some("green"))).unwrap();
            assert_eq!(colors.accent, Some(Color::hex(0x3A_944A)));
            assert_eq!(crate::Palette::derive(&colors).appearance, appearance);
        }
    }
}
