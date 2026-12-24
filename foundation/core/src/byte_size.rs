//! [`ByteSize`]: a number of bytes that prints the way people read sizes.
//!
//! Units are decimal (1 KB is 1000 bytes), as drives are labelled and as GNOME,
//! KDE and macOS show them. The arithmetic uses integers only, so a size never
//! shows a rounding artefact such as "1000.0 KB".

use std::fmt;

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
}

impl fmt::Display for ByteSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const UNITS: [&str; 6] = ["KB", "MB", "GB", "TB", "PB", "EB"];

        match self.0 {
            1 => return f.write_str("1 byte"),
            bytes @ 0..1000 => return write!(f, "{bytes} bytes"),
            _ => {}
        }
        // Count in tenths of a unit. Moving up as soon as the rounded value
        // reaches 1000.0 is what keeps "1000.0 KB" from appearing. `u128`
        // leaves room for rounding at the very top of `u64`.
        let bytes = u128::from(self.0);
        let mut unit: u128 = 1000;
        let mut index = 0;
        let tenths = loop {
            let tenths = (bytes * 10 + unit / 2) / unit;
            if tenths < 10_000 || index == UNITS.len() - 1 {
                break tenths;
            }
            unit *= 1000;
            index += 1;
        };
        write!(f, "{}.{} {}", tenths / 10, tenths % 10, UNITS[index])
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

    proptest! {
        #[test]
        fn the_number_never_needs_four_digits(bytes: u64) {
            let text = shown(bytes);
            let number: f64 = text.split(' ').next().unwrap().parse().unwrap();
            prop_assert!(number < 1000.0, "{}", text);
        }
    }
}
