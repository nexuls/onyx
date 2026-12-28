//! [`ByteSize`]: a number of bytes that prints the way people read sizes.
//!
//! Units are decimal (1 KB is 1000 bytes), as drives are labelled and as GNOME,
//! KDE and macOS show them, unless the user wants them to be binary. The arithmetic uses
//! integers only, so a size never shows a rounding artefact such as "1000.0 KB".

use std::fmt;

use crate::{Units, Wording};

/// A size in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ByteSize(u64);

impl ByteSize {
    /// Wraps a number of bytes. Every value is meaningful.
    #[must_use]
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    /// The exact number of bytes.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        self.0
    }

    /// The size in words, with these units.
    fn write(self, units: Units, f: &mut impl fmt::Write) -> fmt::Result {
        let (step, names) = match units {
            Units::Decimal => (1000, ["KB", "MB", "GB", "TB", "PB", "EB"]),
            Units::Binary => (1024, ["KiB", "MiB", "GiB", "TiB", "PiB", "EiB"]),
        };
        let bytes = u128::from(self.0);
        if bytes == 1 {
            return f.write_str("1 byte");
        }
        if bytes < step {
            return write!(f, "{bytes} bytes");
        }
        // Count in tenths of a unit. Moving up as soon as the rounded value reaches the
        // next one is what keeps "1000.0 KB" from appearing. `u128` leaves room for
        // rounding at the very top of `u64`.
        let (mut unit, mut index) = (step, 0);
        let tenths = loop {
            let tenths = (bytes * 10 + unit / 2) / unit;
            if tenths < step * 10 || index == names.len() - 1 {
                break tenths;
            }
            unit *= step;
            index += 1;
        };
        write!(f, "{}.{} {}", tenths / 10, tenths % 10, names[index])
    }
}

impl fmt::Display for ByteSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(Wording::in_use().units, f)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn shown(bytes: u64) -> String {
        ByteSize::new(bytes).to_string()
    }

    #[test]
    fn sizes_read_naturally() {
        assert_eq!(shown(0), "0 bytes");
        assert_eq!(shown(1), "1 byte");
        assert_eq!(shown(999), "999 bytes");
        assert_eq!(shown(1000), "1.0 KB");
        assert_eq!(shown(2_149), "2.1 KB");
        assert_eq!(shown(u64::MAX), "18.4 EB");
    }

    #[test]
    fn rounding_up_moves_to_the_next_unit() {
        assert_eq!(shown(999_949), "999.9 KB");
        assert_eq!(shown(999_950), "1.0 MB");
    }

    #[test]
    fn binary_units_have_their_own_names() {
        let shown = |bytes| {
            let mut text = String::new();
            ByteSize::new(bytes)
                .write(Units::Binary, &mut text)
                .unwrap();
            text
        };
        assert_eq!(shown(1000), "1000 bytes");
        assert_eq!(shown(1536), "1.5 KiB");
        assert_eq!(shown(1024 * 1024 - 1), "1.0 MiB");
        assert_eq!(shown(u64::MAX), "16.0 EiB");
    }

    proptest! {
        #[test]
        fn the_number_never_needs_four_digits(bytes: u64) {
            let text = shown(bytes);
            let number: f64 = text.split(' ').next().unwrap().parse().unwrap();
            prop_assert!(number < 1000.0, "{}", text);
        }
    }
}
