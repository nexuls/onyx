//! The colours of GitHub, dark and light.
//!
//! They come from Primer, GitHub's design system, and take the place they have
//! there: the page around a file list is the base, the list itself the sheet.
//! They are written out and not derived, because the lines and rows of GitHub are
//! as much a part of its look as the blue. Where a colour of Primer would be too
//! hard to read in our use of it, the next lighter or darker step stands in.

use super::Palette;
use crate::{Appearance, Color};

pub(super) static DARK: Palette = Palette {
    appearance: Appearance::Dark,
    base: Color::hex(0x01_0409),
    sheet: Color::hex(0x0D_1117),
    raised: Color::hex(0x15_1B23),
    float: Color::hex(0x1C_2128),
    text: Color::hex(0xF0_F6FC),
    muted: Color::hex(0x91_98A1),
    hairline: Color::hex(0x30_363D),
    hover: Color::hex(0x16_1B22),
    selection: Color::hex(0x14_2C50),
    accent: Color::hex(0x44_93F8),
    on_accent: Color::hex(0x01_0409),
    danger: Color::hex(0xF8_5149),
    veins: [
        Color::hex(0x3F_B950), // jade
        Color::hex(0xD2_9922), // amber
        Color::hex(0xF8_5149), // coral
        Color::hex(0x58_A6FF), // azure
        Color::hex(0xBC_8CFF), // orchid
    ],
    categories: [
        Color::hex(0x91_98A1), // folder
        Color::hex(0xE3_B341), // image
        Color::hex(0xF7_78BA), // audio
        Color::hex(0xFF_A198), // video
        Color::hex(0x79_C0FF), // document
        Color::hex(0x7E_E787), // code
        Color::hex(0xD2_A8FF), // archive
        Color::hex(0x84_8D97), // other
    ],
    marks: [
        Color::hex(0xD2_9922), // changed
        Color::hex(0x3F_B950), // added
        Color::hex(0x58_A6FF), // renamed
        Color::hex(0xFF_7B72), // conflict
    ],
};

pub(super) static LIGHT: Palette = Palette {
    appearance: Appearance::Light,
    base: Color::hex(0xF6_F8FA),
    sheet: Color::hex(0xFF_FFFF),
    raised: Color::hex(0xF6_F8FA),
    float: Color::hex(0xFF_FFFF),
    text: Color::hex(0x1F_2328),
    muted: Color::hex(0x59_636E),
    hairline: Color::hex(0xD1_D9E0),
    hover: Color::hex(0xF3_F5F7),
    selection: Color::hex(0xDD_F4FF),
    accent: Color::hex(0x09_69DA),
    on_accent: Color::hex(0xFF_FFFF),
    danger: Color::hex(0xCF_222E),
    veins: [
        Color::hex(0x1A_7F37), // jade
        Color::hex(0x9A_6700), // amber
        Color::hex(0xCF_222E), // coral
        Color::hex(0x09_69DA), // azure
        Color::hex(0x82_50DF), // orchid
    ],
    categories: [
        Color::hex(0x1F_84F5), // folder
        Color::hex(0x9A_6700), // image
        Color::hex(0xBF_3989), // audio
        Color::hex(0xBC_4C00), // video
        Color::hex(0x09_69DA), // document
        Color::hex(0x1A_7F37), // code
        Color::hex(0x82_50DF), // archive
        Color::hex(0x6E_7781), // other
    ],
    marks: [
        Color::hex(0x7D_4E00), // changed
        Color::hex(0x11_6329), // added
        Color::hex(0x09_69DA), // renamed
        Color::hex(0xCF_222E), // conflict
    ],
};
