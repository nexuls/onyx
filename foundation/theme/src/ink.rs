//! Veins as the colour of text: in code, and in a terminal.
//!
//! A vein is made to be seen as a band, which needs less contrast than reading
//! does. So text takes a colour that is as close to the vein as possible.

use crate::derive::{TEXT_CONTRAST, legible, strongest_ink};
use crate::{Color, Palette, Vein};

impl Palette {
    /// The colour of a vein for text on the sheet.
    #[must_use]
    pub fn ink(&self, vein: Vein) -> Color {
        self.readable(self.vein(vein))
    }

    /// Any colour, moved until it can be read as text on the sheet.
    #[must_use]
    pub fn readable(&self, color: Color) -> Color {
        let ink = strongest_ink(self.sheet);
        legible(color, &[self.sheet], TEXT_CONTRAST, ink)
    }

    /// Black or white, whichever is easier to read on this colour.
    #[must_use]
    pub fn ink_on(&self, back: Color) -> Color {
        strongest_ink(back)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Appearance, BuiltIn, Palette, Vein};

    #[test]
    fn every_vein_can_be_read_in_every_theme() {
        for theme in BuiltIn::ALL {
            for system in [Appearance::Light, Appearance::Dark] {
                let palette = theme.palette(system);
                for vein in Vein::ALL {
                    let contrast = palette.ink(vein).contrast(palette.sheet);
                    assert!(contrast >= 4.5, "{theme:?} {vein:?}: {contrast}");
                }
            }
        }
    }

    #[test]
    fn a_vein_that_can_be_read_stays_as_it_is() {
        let palette = Palette::strata(Appearance::Dark);
        assert_eq!(palette.ink(Vein::Azure), palette.vein(Vein::Azure));
    }
}
