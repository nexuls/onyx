//! Builds a full palette from the few colours another theme gives us.
//!
//! Foreign themes were not made for our layout. Some have low contrast, some mix
//! a dark window with light lists, and some are simply broken. Whatever comes
//! in, the result keeps the contrast promised in the design system. Colours are
//! changed only as far as that needs, so a well-made theme keeps its own.
//!
//! How the promise is kept: every background is moved until black or white (the
//! "ink") has a contrast of at least [`BACKGROUND_CONTRAST`] on it. Every
//! foreground is then moved towards that ink until it passes. The ink itself
//! always passes, so the search always ends.

use crate::{Appearance, Color, Palette};

/// Higher than the 4.5 that text needs, so that text keeps some of its colour
/// and does not have to become pure black or white.
const BACKGROUND_CONTRAST: f32 = 7.0;
pub(crate) const TEXT_CONTRAST: f32 = 4.5;
const ICON_CONTRAST: f32 = 3.0;

/// The colours most desktops let a theme choose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemColors {
    /// Behind toolbars and sidebars.
    pub window: Color,
    /// Behind lists and documents.
    pub view: Color,
    /// Main text.
    pub text: Color,
    /// Selection and main buttons.
    pub accent: Option<Color>,
    /// Errors.
    pub danger: Option<Color>,
}

impl Palette {
    /// Builds a readable palette from the colours of another theme.
    #[must_use]
    pub fn derive(colors: &SystemColors) -> Self {
        // The theme's own text says whether it is meant to be dark or light.
        let (appearance, ink) = if colors.text.luminance() > colors.view.luminance() {
            (Appearance::Dark, Color::WHITE)
        } else {
            (Appearance::Light, Color::BLACK)
        };
        let strata = Self::strata(appearance);
        let back = |color| background(color, ink);

        let base = back(colors.window);
        let sheet = back(colors.view);
        let (raised, float) = match appearance {
            Appearance::Light => (sheet.mix(Color::WHITE, 0.6), sheet.mix(Color::WHITE, 0.9)),
            Appearance::Dark => (
                back(sheet.mix(Color::WHITE, 0.05)),
                back(sheet.mix(Color::WHITE, 0.09)),
            ),
        };
        let accent = colors.accent.unwrap_or(strata.accent);
        let hover = back(sheet.mix(ink, 0.05));
        let selection = back(sheet.mix(accent, 0.26));

        let layers = [base, sheet, raised, float];
        let rows = [base, sheet, raised, float, hover, selection];
        let text = legible(colors.text, &rows, TEXT_CONTRAST, ink);
        let accent = legible(accent, &layers, TEXT_CONTRAST, ink);
        let icon = |color| legible(color, &[base, sheet, selection], ICON_CONTRAST, ink);

        Self {
            appearance,
            base,
            sheet,
            raised,
            float,
            text,
            muted: legible(text.mix(sheet, 0.35), &rows, TEXT_CONTRAST, ink),
            hairline: sheet.mix(ink, 0.14),
            hover,
            selection,
            accent,
            on_accent: strongest_ink(accent),
            danger: legible(
                colors.danger.unwrap_or(strata.danger),
                &layers,
                TEXT_CONTRAST,
                ink,
            ),
            veins: strata.veins.map(icon),
            categories: strata.categories.map(icon),
            marks: strata
                .marks
                .map(|color| legible(color, &rows, TEXT_CONTRAST, ink)),
        }
    }
}

impl Palette {
    /// The same palette with another accent, changed as far as it takes to read it.
    #[must_use]
    pub fn with_accent(self, accent: Color) -> Self {
        let ink = match self.appearance {
            Appearance::Light => Color::BLACK,
            Appearance::Dark => Color::WHITE,
        };
        let selection = background(self.sheet.mix(accent, 0.26), ink);
        let layers = [self.base, self.sheet, self.raised, self.float];
        let rows = [
            self.base,
            self.sheet,
            self.raised,
            self.float,
            self.hover,
            selection,
        ];
        let accent = legible(accent, &layers, TEXT_CONTRAST, ink);
        // What lies on chosen rows has another colour behind it now.
        let readable = |color| legible(color, &rows, TEXT_CONTRAST, ink);
        let icon = |color| legible(color, &[selection], ICON_CONTRAST, ink);
        Self {
            accent,
            on_accent: strongest_ink(accent),
            selection,
            text: readable(self.text),
            muted: readable(self.muted),
            marks: self.marks.map(readable),
            veins: self.veins.map(icon),
            categories: self.categories.map(icon),
            ..self
        }
    }
}

/// Moves a background away from the ink until the ink is easy to read on it.
fn background(color: Color, ink: Color) -> Color {
    let away = if ink == Color::WHITE {
        Color::BLACK
    } else {
        Color::WHITE
    };
    first_step(color, away, |color| {
        color.contrast(ink) >= BACKGROUND_CONTRAST
    })
}

/// Moves a foreground towards the ink until it is readable on every background.
pub(crate) fn legible(color: Color, backs: &[Color], minimum: f32, ink: Color) -> Color {
    first_step(color, ink, |color| {
        backs.iter().all(|&back| color.contrast(back) >= minimum)
    })
}

/// The first colour on the way from one to the other that is good enough.
pub(crate) fn first_step(from: Color, to: Color, good: impl Fn(Color) -> bool) -> Color {
    const STEPS: u8 = 25;
    (0..STEPS)
        .map(|step| from.mix(to, f32::from(step) / f32::from(STEPS)))
        .find(|&color| good(color))
        .unwrap_or(to)
}

/// Black or white, whichever is easier to read. One of them always reaches 4.5.
pub(crate) fn strongest_ink(back: Color) -> Color {
    if back.contrast(Color::WHITE) > back.contrast(Color::BLACK) {
        Color::WHITE
    } else {
        Color::BLACK
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::palette::tests::unreadable_pairs;

    fn colors(window: u32, view: u32, text: u32, accent: u32) -> SystemColors {
        SystemColors {
            window: Color::hex(window),
            view: Color::hex(view),
            text: Color::hex(text),
            accent: Some(Color::hex(accent)),
            danger: None,
        }
    }

    #[test]
    fn a_well_made_theme_keeps_its_colours() {
        let nord = Palette::derive(&colors(0x2E_3440, 0x24_2933, 0xEC_EFF4, 0x88_C0D0));
        assert_eq!(nord.appearance, Appearance::Dark);
        assert_eq!(nord.base, Color::hex(0x2E_3440));
        assert_eq!(nord.sheet, Color::hex(0x24_2933));
        assert_eq!(nord.text, Color::hex(0xEC_EFF4));
        assert_eq!(nord.accent, Color::hex(0x88_C0D0));
    }

    #[test]
    fn any_accent_stays_readable() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            for accent in [0xFF_FFFF, 0x00_0000, 0xFF_FF00, 0x00_00FF, 0xE9_1E63] {
                for palette in [Palette::strata(appearance), Palette::github(appearance)] {
                    let palette = palette.clone().with_accent(Color::hex(accent));
                    assert_eq!(
                        unreadable_pairs(&palette),
                        Vec::<String>::new(),
                        "{accent:x}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_dark_window_around_a_light_view_becomes_one_theme() {
        let palette = Palette::derive(&colors(0x20_2020, 0xFF_FFFF, 0x10_1010, 0x33_66CC));
        assert_eq!(palette.appearance, Appearance::Light);
        assert_eq!(unreadable_pairs(&palette), Vec::<String>::new());
    }

    proptest! {
        #[test]
        fn any_theme_becomes_readable(
            window in 0..=0xFF_FFFFu32,
            view in 0..=0xFF_FFFFu32,
            text in 0..=0xFF_FFFFu32,
            accent in 0..=0xFF_FFFFu32,
        ) {
            let palette = Palette::derive(&colors(window, view, text, accent));
            prop_assert_eq!(unreadable_pairs(&palette), Vec::<String>::new());
        }
    }
}
