//! [`Color`]: an opaque colour that knows how readable it is.
//!
//! Tokens are plain sRGB numbers, not GPUI's `Hsla`. They can then be constants,
//! be read from theme files, and have their contrast tested without a window.

/// An opaque sRGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color([u8; 3]);

impl Color {
    /// Pure white.
    pub const WHITE: Self = Self([255; 3]);
    /// Pure black.
    pub const BLACK: Self = Self([0; 3]);

    /// Creates a colour from `0xRRGGBB`.
    ///
    /// # Panics
    ///
    /// Panics for a larger number. In constants this is a compile error.
    #[must_use]
    pub const fn hex(value: u32) -> Self {
        assert!(value <= 0xFF_FFFF, "a colour has six hexadecimal digits");
        let [_, r, g, b] = value.to_be_bytes();
        Self([r, g, b])
    }

    /// Creates a colour from its red, green and blue parts.
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self([r, g, b])
    }

    /// The colour as `0xRRGGBB`.
    #[must_use]
    pub const fn to_hex(self) -> u32 {
        let [r, g, b] = self.0;
        u32::from_be_bytes([0, r, g, b])
    }

    /// The colour as `#rrggbb`.
    #[must_use]
    pub fn to_css(self) -> String {
        format!("#{:06x}", self.to_hex())
    }

    /// Parses `#rgb`, `#rrggbb`, or `#rrggbbaa` with the alpha ignored.
    #[must_use]
    pub fn parse_hex(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let value = |range| u8::from_str_radix(&digits[range], 16).ok();
        match digits.len() {
            3 | 4 => Some(Self([
                value(0..1)? * 17,
                value(1..2)? * 17,
                value(2..3)? * 17,
            ])),
            6 | 8 => Some(Self([value(0..2)?, value(2..4)?, value(4..6)?])),
            _ => None,
        }
    }

    /// Moves towards another colour: 0 keeps this one, 1 gives the other.
    #[must_use]
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        let mut mixed = [0; 3];
        for (out, (from, to)) in mixed.iter_mut().zip(self.0.into_iter().zip(other.0)) {
            *out = channel(f32::from(from) + (f32::from(to) - f32::from(from)) * amount);
        }
        Self(mixed)
    }

    /// The contrast ratio between two colours, from 1 (same) to 21, as defined
    /// by WCAG 2.
    #[must_use]
    pub fn contrast(self, other: Self) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// How bright the colour looks, from 0 to 1.
    #[must_use]
    pub fn luminance(self) -> f32 {
        let [r, g, b] = self.0.map(|channel| {
            let channel = f32::from(channel) / 255.0;
            if channel <= 0.040_45 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is clamped to the range of u8 first"
)]
fn channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn contrast_matches_the_published_extremes() {
        assert!((Color::BLACK.contrast(Color::WHITE) - 21.0).abs() < 0.01);
        assert!((Color::WHITE.contrast(Color::WHITE) - 1.0).abs() < 0.01);
        // The well-known lightest grey that passes 4.5 on white.
        assert!((Color::hex(0x76_7676).contrast(Color::WHITE) - 4.54).abs() < 0.01);
    }

    #[test]
    fn hexadecimal_survives_a_round_trip() {
        assert_eq!(Color::hex(0x00_0A0B).to_css(), "#000a0b");
        assert_eq!(Color::parse_hex("#000a0b"), Some(Color::hex(0x00_0A0B)));
        assert_eq!(Color::parse_hex("#fa0"), Some(Color::hex(0xFF_AA00)));
        assert_eq!(Color::parse_hex("#11223380"), Some(Color::hex(0x11_2233)));
    }

    #[test]
    fn malformed_colours_are_refused() {
        for text in [
            "", "#", "112233", "#12", "#12345", "#gggggg", "#+12345", "#日本",
        ] {
            assert_eq!(Color::parse_hex(text), None, "{text:?}");
        }
    }

    #[test]
    fn mixing_moves_from_one_colour_to_the_other() {
        assert_eq!(Color::BLACK.mix(Color::WHITE, 0.0), Color::BLACK);
        assert_eq!(Color::BLACK.mix(Color::WHITE, 0.5), Color::hex(0x80_8080));
        assert_eq!(Color::BLACK.mix(Color::WHITE, 9.0), Color::WHITE);
    }
}
