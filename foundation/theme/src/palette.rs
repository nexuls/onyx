//! [`Palette`]: every colour of one theme, and the two Strata palettes.
//!
//! Change the look of Onyx here.
//!
//! Layers follow the stone: each one that rises is lighter in the dark theme and
//! whiter in the light theme. Greys lean slightly warm. Saturated colour is kept
//! for veins, which mark a place or a state, and category colours are calmer so
//! that a full folder does not shout.
//!
//! The tests hold every pairing to the contrast promised in the design system,
//! so a new value that is hard to read fails to pass.

use onyx_core::Category;

use crate::Color;

/// Light or dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    /// Dark text on light layers.
    Light,
    /// Light text on dark layers.
    Dark,
}

/// The colour of a place, shown as a thin band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum Vein {
    Jade,
    Amber,
    Coral,
    Azure,
    Orchid,
}

impl Vein {
    /// Every vein, in the order offered to users.
    pub const ALL: [Self; 5] = [
        Self::Jade,
        Self::Amber,
        Self::Coral,
        Self::Azure,
        Self::Orchid,
    ];
}

/// Every colour in one theme.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    /// Whether this is a light or a dark theme.
    pub appearance: Appearance,
    /// Window and sidebar.
    pub base: Color,
    /// The file area and the preview.
    pub sheet: Color,
    /// Cards and toolbars.
    pub raised: Color,
    /// Menus and dialogs.
    pub float: Color,
    /// Main text.
    pub text: Color,
    /// Secondary text, still readable on every layer.
    pub muted: Color,
    /// Lines between areas.
    pub hairline: Color,
    /// Background of a row under the pointer.
    pub hover: Color,
    /// Background of selected items.
    pub selection: Color,
    /// Main buttons, focus rings and links.
    pub accent: Color,
    /// Text on top of `accent`.
    pub on_accent: Color,
    /// Errors, and actions that destroy something.
    pub danger: Color,
    pub(crate) veins: [Color; 5],
    pub(crate) categories: [Color; 8],
}

impl Palette {
    /// The Strata palette, the default look of Onyx.
    #[must_use]
    pub const fn strata(appearance: Appearance) -> &'static Self {
        match appearance {
            Appearance::Light => &LIGHT,
            Appearance::Dark => &DARK,
        }
    }

    /// The colour of a vein.
    #[must_use]
    pub const fn vein(&self, vein: Vein) -> Color {
        // Fieldless enums convert to their position, and the array has one entry
        // for each, so the index is always in range.
        self.veins[vein as usize]
    }

    /// The icon colour of a file category.
    #[must_use]
    pub const fn category(&self, category: Category) -> Color {
        self.categories[category as usize]
    }
}

static DARK: Palette = Palette {
    appearance: Appearance::Dark,
    base: Color::hex(0x14_1312),
    sheet: Color::hex(0x1B_1A18),
    raised: Color::hex(0x24_2220),
    float: Color::hex(0x2C_2A27),
    text: Color::hex(0xF2_EEE6),
    muted: Color::hex(0xAA_A398),
    hairline: Color::hex(0x35_322E),
    hover: Color::hex(0x24_2220),
    selection: Color::hex(0x23_3B32),
    accent: Color::hex(0x5F_C9A2),
    on_accent: Color::hex(0x0B_2019),
    danger: Color::hex(0xF2_8B7D),
    veins: [
        Color::hex(0x5F_C9A2),
        Color::hex(0xE8_A93D),
        Color::hex(0xF0_7A63),
        Color::hex(0x62_AEEB),
        Color::hex(0xCF_8BDB),
    ],
    categories: [
        Color::hex(0x8F_B8A8), // folder
        Color::hex(0xC9_A66B), // image
        Color::hex(0xC9_8FA8), // audio
        Color::hex(0xD0_8D78), // video
        Color::hex(0x8C_AFCB), // document
        Color::hex(0xA6_B27C), // code
        Color::hex(0xB0_9CC4), // archive
        Color::hex(0x9A_948A), // other
    ],
};

static LIGHT: Palette = Palette {
    appearance: Appearance::Light,
    base: Color::hex(0xEE_ECE9),
    sheet: Color::hex(0xFA_F9F7),
    raised: Color::hex(0xFF_FFFF),
    float: Color::hex(0xFF_FFFF),
    text: Color::hex(0x1F_1D1A),
    muted: Color::hex(0x66_6158),
    hairline: Color::hex(0xDA_D6CF),
    hover: Color::hex(0xF0_EEEA),
    selection: Color::hex(0xCF_E8DD),
    accent: Color::hex(0x0F_7355),
    on_accent: Color::hex(0xFF_FFFF),
    danger: Color::hex(0xB3_3A29),
    veins: [
        Color::hex(0x12_8563),
        Color::hex(0xA8_6A00),
        Color::hex(0xCC_4A32),
        Color::hex(0x1F_73B7),
        Color::hex(0x9A_47AB),
    ],
    categories: [
        Color::hex(0x46_7D69), // folder
        Color::hex(0x8E_6A24), // image
        Color::hex(0x98_5474), // audio
        Color::hex(0xA3_553D), // video
        Color::hex(0x44_7396), // document
        Color::hex(0x68_7535), // code
        Color::hex(0x78_5C94), // archive
        Color::hex(0x77_7167), // other
    ],
};

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn layers(palette: &Palette) -> [Color; 4] {
        [palette.base, palette.sheet, palette.raised, palette.float]
    }

    /// The promise every palette makes, whatever it was built from.
    pub(crate) fn unreadable_pairs(palette: &Palette) -> Vec<String> {
        let mut pairs = Vec::new();
        let mut need = |what: String, front: Color, back: Color, minimum: f32| {
            let contrast = front.contrast(back);
            if contrast < minimum {
                pairs.push(format!(
                    "{what} {front:?} on {back:?}: {contrast:.2} < {minimum}"
                ));
            }
        };
        for back in layers(palette) {
            need("danger".into(), palette.danger, back, 4.5);
            need("accent".into(), palette.accent, back, 4.5);
        }
        for back in layers(palette)
            .into_iter()
            .chain([palette.hover, palette.selection])
        {
            need("text".into(), palette.text, back, 4.5);
            need("muted".into(), palette.muted, back, 4.5);
        }
        need("button".into(), palette.on_accent, palette.accent, 4.5);
        for back in [palette.base, palette.sheet, palette.selection] {
            for category in Category::ALL {
                need(
                    format!("{category:?}"),
                    palette.category(category),
                    back,
                    3.0,
                );
            }
            for vein in Vein::ALL {
                need(format!("{vein:?}"), palette.vein(vein), back, 3.0);
            }
        }
        pairs
    }

    #[test]
    fn strata_is_readable() {
        for palette in [&LIGHT, &DARK] {
            assert_eq!(unreadable_pairs(palette), Vec::<String>::new());
        }
    }

    #[test]
    fn dark_layers_get_lighter_as_they_rise() {
        let rise = layers(&DARK).map(Color::luminance);
        assert!(rise.is_sorted_by(|lower, upper| lower < upper), "{rise:?}");
    }
}
