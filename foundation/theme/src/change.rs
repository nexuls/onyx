//! The colours behind changed lines and words, and those of the text on them.

use onyx_core::Mark;

use crate::derive::{TEXT_CONTRAST, first_step, legible, strongest_ink};
use crate::{Color, Palette};

/// What happened to a line or a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[expect(missing_docs, reason = "the names say everything")]
pub enum Edited {
    Added,
    Removed,
}

impl Palette {
    /// The colour of what was added or removed, as text or as an icon on the sheet.
    #[must_use]
    pub const fn edited(&self, edited: Edited) -> Color {
        match edited {
            Edited::Added => self.mark(Mark::Added),
            Edited::Removed => self.danger,
        }
    }

    /// Behind a line that was added or removed. It covers whole screens, so it is
    /// only a hint of the colour.
    #[must_use]
    pub fn edited_line(&self, edited: Edited) -> Color {
        self.wash(edited, 0.13)
    }

    /// Behind the words that differ in such a line.
    #[must_use]
    pub fn edited_word(&self, edited: Edited) -> Color {
        self.wash(edited, 0.34)
    }

    /// Any colour, moved until it can be read as text on a certain background.
    #[must_use]
    pub fn readable_on(&self, color: Color, back: Color) -> Color {
        legible(color, &[back], TEXT_CONTRAST, strongest_ink(back))
    }

    /// The sheet with some of the colour, as long as plain text can be read on it.
    /// Other colours need [`readable_on`](Self::readable_on).
    fn wash(&self, edited: Edited, share: f32) -> Color {
        let wanted = self.sheet.mix(self.edited(edited), share);
        first_step(wanted, self.sheet, |back| {
            self.text.contrast(back) >= TEXT_CONTRAST
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Appearance, BuiltIn, Vein};

    #[test]
    fn changed_code_can_be_read_in_every_theme() {
        for theme in BuiltIn::ALL {
            for system in [Appearance::Light, Appearance::Dark] {
                let palette = theme.palette(system);
                for edited in [Edited::Added, Edited::Removed] {
                    let backs = [palette.edited_line(edited), palette.edited_word(edited)];
                    for back in backs {
                        let veins = Vein::ALL.map(|vein| palette.vein(vein));
                        let plain = [palette.text, palette.muted];
                        for color in veins.into_iter().chain(plain) {
                            let contrast = palette.readable_on(color, back).contrast(back);
                            assert!(contrast >= 4.5, "{theme:?} {edited:?}: {contrast}");
                        }
                        // Plain text is good without a correction.
                        assert_eq!(palette.readable_on(palette.text, back), palette.text);
                    }
                    let [line, word] = backs;
                    assert_ne!(line, palette.sheet, "{theme:?} {edited:?}");
                    assert_ne!(line, word, "{theme:?} {edited:?}");
                }
            }
        }
    }
}
