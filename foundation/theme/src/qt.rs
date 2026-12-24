//! Colour schemes of qt5ct and qt6ct, the tools that theme Qt apps outside KDE.
//!
//! The file lists colours in the order of Qt's `QPalette::ColorRole`, without
//! names, so the positions below are part of the format.

use crate::ini::Ini;
use crate::{Color, SystemColors};

const TEXT: usize = 6;
const BASE: usize = 9;
const WINDOW: usize = 10;
const HIGHLIGHT: usize = 12;

/// Reads the colours, or returns `None` when the list is missing or broken.
#[must_use]
pub fn parse(text: &str) -> Option<SystemColors> {
    let list = Ini::new(text).get("ColorScheme", "active_colors")?;
    let roles: Vec<_> = list
        .split(',')
        .map(|color| parse_color(color.trim()))
        .collect();
    let role = |index: usize| roles.get(index).copied().flatten();
    Some(SystemColors {
        window: role(WINDOW)?,
        view: role(BASE)?,
        text: role(TEXT)?,
        accent: role(HIGHLIGHT),
        danger: None,
    })
}

/// Qt puts alpha first: `#aarrggbb`. CSS puts it last.
fn parse_color(text: &str) -> Option<Color> {
    match text.strip_prefix('#')?.get(2..) {
        Some(rgb) if text.len() == 9 => Color::parse_hex(&format!("#{rgb}")),
        _ => Color::parse_hex(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLORS: [&str; 13] = [
        "#000000",
        "#000000",
        "#000000",
        "#000000",
        "#000000",
        "#000000",
        "#dfe3e7",
        "#000000",
        "#000000",
        "#0f1417",
        "#ff1b2023",
        "#000000",
        "#8ecff2",
    ];

    #[test]
    fn roles_are_found_by_position() {
        let text = format!("[ColorScheme]\nactive_colors={}\n", COLORS.join(", "));
        let colors = parse(&text).unwrap();
        assert_eq!(colors.text, Color::hex(0xDF_E3E7));
        assert_eq!(colors.view, Color::hex(0x0F_1417));
        assert_eq!(colors.window, Color::hex(0x1B_2023));
        assert_eq!(colors.accent, Some(Color::hex(0x8E_CFF2)));
    }

    #[test]
    fn short_lists_are_refused() {
        assert_eq!(
            parse("[ColorScheme]\nactive_colors=#000000, #ffffff\n"),
            None
        );
        assert_eq!(parse(""), None);
    }
}
