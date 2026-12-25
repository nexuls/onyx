//! Sizes in a diff, all from the font of code.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, Font, Pixels, Window, font, px};
use onyx_ui::tokens::space;

/// The height of a line for text of a height of one.
const LINE: f32 = 1.55;

/// How high things are. Whole pixels, so that lines meet, and that the place of a line
/// is exact even after a million others.
#[derive(Clone, Copy, Debug)]
pub(super) struct Heights {
    /// The name of a file.
    pub(super) heading: Pixels,
    /// A line of code, or the start of a hunk.
    pub(super) row: Pixels,
    /// What is said in place of lines.
    pub(super) note: Pixels,
    /// Below the lines of a file.
    pub(super) gap: Pixels,
}

impl Heights {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            heading: px(36.0),
            row: (cx.theme().mono_font_size * LINE).round(),
            note: px(40.0),
            gap: space::MEDIUM,
        }
    }
}

/// Where the parts of a line are, from left to right: numbers, a sign, and code.
#[derive(Clone, Debug)]
pub(super) struct Widths {
    pub(super) font: Font,
    pub(super) font_size: Pixels,
    /// One letter of code.
    pub(super) letter: Pixels,
    /// A number with the space around it.
    pub(super) number: Pixels,
}

impl Widths {
    /// `digits` is the length of the highest number.
    #[expect(clippy::cast_precision_loss, reason = "numbers have few digits")]
    pub(super) fn new(digits: usize, window: &Window, cx: &App) -> Self {
        let font = font(cx.theme().mono_font_family.clone());
        let font_size = cx.theme().mono_font_size;
        let text = window.text_system();
        let letter = text.ch_advance(text.resolve_font(&font), font_size);
        let letter = letter.unwrap_or(font_size * 0.6);
        Self {
            font,
            font_size,
            letter,
            number: letter * digits.max(3) as f32 + space::MEDIUM,
        }
    }

    /// The sign with the space around it.
    pub(super) fn sign(&self) -> Pixels {
        self.letter + space::SMALL
    }

    /// Everything before the code, beside so many numbers.
    pub(super) fn before_code(&self, numbers: f32) -> Pixels {
        self.number * numbers + self.sign()
    }
}
