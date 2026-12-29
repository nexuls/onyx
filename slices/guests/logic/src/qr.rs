//! [`QrCode`]: the link as a picture that a phone reads.

use qrcode::{Color, EcLevel};

/// A square of dark and light fields, without the light edge that it needs around it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QrCode {
    side: usize,
    dark: Vec<bool>,
}

impl QrCode {
    /// Light fields that have to be around it, or phones do not find it.
    pub const EDGE: usize = 4;

    /// Draws a text. `None` if it is too long.
    #[must_use]
    pub fn of(text: &str) -> Option<Self> {
        let code = qrcode::QrCode::with_error_correction_level(text, EcLevel::M).ok()?;
        let dark = code.to_colors().into_iter().map(|it| it == Color::Dark);
        Some(Self {
            side: code.width(),
            dark: dark.collect(),
        })
    }

    /// Fields along each side.
    #[must_use]
    pub const fn side(&self) -> usize {
        self.side
    }

    /// The dark ones, as column and row.
    pub fn dark(&self) -> impl Iterator<Item = (usize, usize)> {
        let all = self.dark.iter().enumerate();
        all.filter_map(|(at, dark)| dark.then_some((at % self.side, at / self.side)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_corners_have_the_mark_that_phones_look_for() {
        let code = QrCode::of("https://talk.example.workers.dev/#7K4MQ2XP9TRD").unwrap();
        let last = code.side() - 1;
        let dark: Vec<_> = code.dark().collect();
        for corner in [(0, 0), (last, 0), (0, last)] {
            assert!(dark.contains(&corner));
        }
        assert!(!dark.contains(&(1, 1)) && dark.contains(&(3, 3)));
        assert_eq!(QrCode::of(&"a".repeat(5000)), None);
    }
}
