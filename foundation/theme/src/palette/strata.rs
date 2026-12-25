//! Strata, the look of Onyx: zinc with a blue cast, and the jade of the logo.
//!
//! The greys are those of a cool metal, between plain zinc and the navy of GitHub.
//! Each layer that rises is a little lighter. Jade, the crystal in the logo, is
//! kept for what is chosen or can be pressed. Against the blue it is the tone
//! that no other theme has, so nothing else may use it but the vein of its name.
//!
//! The other hues only tell kinds apart. Folders are steel blue and stay close to
//! the greys, so that a full folder does not shout.

use super::Palette;
use crate::{Appearance, Color};

pub(super) static DARK: Palette = Palette {
    appearance: Appearance::Dark,
    base: Color::hex(0x0B_0C11),
    sheet: Color::hex(0x11_131A),
    raised: Color::hex(0x19_1C25),
    float: Color::hex(0x1F_232D),
    text: Color::hex(0xEC_EEF4),
    muted: Color::hex(0x95_9BAB),
    hairline: Color::hex(0x28_2C38),
    hover: Color::hex(0x1A_1D27),
    selection: Color::hex(0x1A_3438),
    accent: Color::hex(0x5F_C9A2),
    on_accent: Color::hex(0x06_140F),
    danger: Color::hex(0xF4_877F),
    veins: [
        Color::hex(0x5F_C9A2), // jade
        Color::hex(0xE2_B467), // amber
        Color::hex(0xF0_837A), // coral
        Color::hex(0x78_ABEE), // azure
        Color::hex(0xB7_9CF0), // orchid
    ],
    categories: [
        Color::hex(0x82_A7E3), // folder
        Color::hex(0xD9_B57C), // image
        Color::hex(0xD3_99BD), // audio
        Color::hex(0xE0_958A), // video
        Color::hex(0xA6_B1C6), // document
        Color::hex(0x86_C5BD), // code
        Color::hex(0xB3_A3E0), // archive
        Color::hex(0x8D_93A3), // other
    ],
    marks: [
        Color::hex(0xE2_B467), // changed
        Color::hex(0x8F_CB74), // added
        Color::hex(0x78_ABEE), // renamed
        Color::hex(0xF4_877F), // conflict
    ],
};

pub(super) static LIGHT: Palette = Palette {
    appearance: Appearance::Light,
    base: Color::hex(0xEF_F1F6),
    sheet: Color::hex(0xFA_FBFD),
    raised: Color::hex(0xFF_FFFF),
    float: Color::hex(0xFF_FFFF),
    text: Color::hex(0x15_181F),
    muted: Color::hex(0x59_6071),
    hairline: Color::hex(0xD7_DBE5),
    hover: Color::hex(0xF0_F2F7),
    selection: Color::hex(0xD0_E9E4),
    accent: Color::hex(0x0F_7355),
    on_accent: Color::hex(0xFF_FFFF),
    danger: Color::hex(0xB9_333A),
    veins: [
        Color::hex(0x0F_7F5E), // jade
        Color::hex(0x97_6500), // amber
        Color::hex(0xC4_3F3A), // coral
        Color::hex(0x24_68BD), // azure
        Color::hex(0x7A_4BC0), // orchid
    ],
    categories: [
        Color::hex(0x3A_69AE), // folder
        Color::hex(0x85_641F), // image
        Color::hex(0x9A_4B7E), // audio
        Color::hex(0xA8_4A3E), // video
        Color::hex(0x55_627A), // document
        Color::hex(0x1F_746C), // code
        Color::hex(0x6A_52A3), // archive
        Color::hex(0x6B_7282), // other
    ],
    marks: [
        Color::hex(0x85_5800), // changed
        Color::hex(0x3A_6A1C), // added
        Color::hex(0x1F_5FAF), // renamed
        Color::hex(0xB1_2F36), // conflict
    ],
};
