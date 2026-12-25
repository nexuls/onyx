//! Strata, the look of Onyx, in the colours of its logo.
//!
//! The logo has three: the black of its tile, the ivory of the stone and the jade
//! of the crystal. Black is the ground and every layer that rises from it is a
//! little lighter. Ivory is what is read. Jade is kept for what is chosen or can
//! be pressed, and for folders, so it stands out wherever it appears.
//!
//! The other hues only tell kinds apart. They are as light as the jade but
//! calmer, so that a full folder does not shout.
//!
//! The light palette takes the colours the logo has on paper.

use super::Palette;
use crate::{Appearance, Color};

pub(super) static DARK: Palette = Palette {
    appearance: Appearance::Dark,
    base: Color::hex(0x0C_0B0A),
    sheet: Color::hex(0x12_1110),
    raised: Color::hex(0x1A_1917),
    float: Color::hex(0x20_1F1C),
    text: Color::hex(0xF2_EEE6),
    muted: Color::hex(0xA1_9B91),
    hairline: Color::hex(0x2A_2825),
    hover: Color::hex(0x1C_1B19),
    selection: Color::hex(0x18_332A),
    accent: Color::hex(0x5F_C9A2),
    on_accent: Color::hex(0x07_150F),
    danger: Color::hex(0xF0_8A7C),
    veins: [
        Color::hex(0x5F_C9A2), // jade
        Color::hex(0xE3_B365), // amber
        Color::hex(0xEC_8573), // coral
        Color::hex(0x7F_B2E0), // azure
        Color::hex(0xC4_9BDC), // orchid
    ],
    categories: [
        Color::hex(0x5F_C9A2), // folder
        Color::hex(0xD3_B27C), // image
        Color::hex(0xCF_9DB4), // audio
        Color::hex(0xD9_9A86), // video
        Color::hex(0x9B_B8D0), // document
        Color::hex(0xAE_BF8C), // code
        Color::hex(0xB8_A7CF), // archive
        Color::hex(0x9A_948A), // other
    ],
};

pub(super) static LIGHT: Palette = Palette {
    appearance: Appearance::Light,
    base: Color::hex(0xF2_EEE6),
    sheet: Color::hex(0xFB_F9F5),
    raised: Color::hex(0xFF_FFFF),
    float: Color::hex(0xFF_FFFF),
    text: Color::hex(0x16_1412),
    muted: Color::hex(0x64_5E54),
    hairline: Color::hex(0xDD_D8CD),
    hover: Color::hex(0xF3_F0E9),
    selection: Color::hex(0xCD_E8DC),
    accent: Color::hex(0x0F_7355),
    on_accent: Color::hex(0xFF_FFFF),
    danger: Color::hex(0xB3_382A),
    veins: [
        Color::hex(0x0F_7F5E), // jade
        Color::hex(0x9C_6500), // amber
        Color::hex(0xC4_472F), // coral
        Color::hex(0x25_70AD), // azure
        Color::hex(0x8F_48A3), // orchid
    ],
    categories: [
        Color::hex(0x0F_7355), // folder
        Color::hex(0x86_6426), // image
        Color::hex(0x93_506F), // audio
        Color::hex(0x9C_523C), // video
        Color::hex(0x44_708F), // document
        Color::hex(0x61_6E33), // code
        Color::hex(0x72_588D), // archive
        Color::hex(0x73_6D63), // other
    ],
};
