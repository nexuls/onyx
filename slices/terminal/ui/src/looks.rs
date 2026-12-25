//! The sixteen colours of a terminal, made from a palette.

use onyx_terminal::Colors;
use onyx_theme::{Appearance, Color, Palette, Vein};

/// Programs choose from these by number and expect their names to be true. They
/// mostly write with them, so what matters is that each can be read.
pub(crate) fn colors(palette: &Palette) -> Colors {
    let ink = |vein| palette.ink(vein);
    let (red, green, yellow) = (ink(Vein::Coral), ink(Vein::Jade), ink(Vein::Amber));
    let (blue, magenta) = (ink(Vein::Azure), ink(Vein::Orchid));
    let cyan = palette.readable(green.mix(blue, 0.5));
    let bright = |color: Color| color.mix(palette.text, 0.25);
    let (black, white) = match palette.appearance {
        Appearance::Dark => (
            palette.sheet.mix(palette.text, 0.2),
            palette.text.mix(palette.muted, 0.3),
        ),
        // On a light ground white would vanish, although it is meant to stand
        // out. So it is a gray.
        Appearance::Light => (palette.text, palette.muted),
    };
    Colors {
        ansi: [
            black,
            red,
            green,
            yellow,
            blue,
            magenta,
            cyan,
            white,
            palette.muted,
            bright(red),
            bright(green),
            bright(yellow),
            bright(blue),
            bright(magenta),
            bright(cyan),
            palette.text,
        ],
        text: palette.text,
        ground: palette.sheet,
        cursor: palette.accent,
    }
}

#[cfg(test)]
mod tests {
    use onyx_theme::Look;

    use super::*;

    #[test]
    fn what_programs_write_can_be_read() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let look = Look::strata(appearance);
            let colors = colors(&look.palette);
            // Black is only ever a ground on a dark theme.
            for (number, color) in colors.ansi.iter().enumerate().skip(1) {
                let contrast = color.contrast(colors.ground);
                assert!(contrast >= 4.0, "{appearance:?} {number}: {contrast}");
            }
        }
    }
}
