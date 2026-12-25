//! [`NameKey`]: natural order for names, so that `photo2` comes before
//! `photo10`.
//!
//! Sorting compares each name many times, so the work is done once per name.
//! The key is a byte string whose plain order is the natural one: letters are
//! folded to lower case, and a run of digits is written as its length followed
//! by the digits. A longer number is a larger one once leading zeros are gone.
//!
//! Different names can have equal keys (`A` and `a`, `01` and `1`). Callers must
//! compare the names themselves after the keys.

/// A name prepared for sorting.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NameKey(Box<[u8]>);

impl NameKey {
    /// Builds the key from a name in lower case.
    #[must_use]
    pub fn new(folded: &str) -> Self {
        let mut key = Vec::with_capacity(folded.len() + 4);
        let mut rest = folded.as_bytes();
        while let Some(&byte) = rest.first() {
            if !byte.is_ascii_digit() {
                key.push(byte);
                rest = &rest[1..];
                continue;
            }
            let run = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
            let (digits, after) = rest.split_at(run);
            let zeros = digits.iter().take_while(|&&digit| digit == b'0').count();
            let number = &digits[zeros..];
            // `0` keeps numbers where digits belong among other characters.
            key.push(b'0');
            // File names are far shorter than the 255 this can count.
            key.push(u8::try_from(number.len()).unwrap_or(u8::MAX));
            key.extend_from_slice(number);
            rest = after;
        }
        Self(key.into())
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::NameKey;

    fn sorted<const N: usize>(mut names: [&str; N]) -> [&str; N] {
        names.sort_by_key(|name| NameKey::new(&name.to_lowercase()));
        names
    }

    #[test]
    fn numbers_are_compared_by_value() {
        assert_eq!(
            sorted(["photo10", "photo2", "photo1"]),
            ["photo1", "photo2", "photo10"]
        );
        assert_eq!(sorted(["v1.10", "v1.9", "v1"]), ["v1", "v1.9", "v1.10"]);
        assert_eq!(sorted(["010", "9", "8"]), ["8", "9", "010"]);
        assert_eq!(sorted(["b", "1", "a0"]), ["1", "a0", "b"]);
    }

    #[test]
    fn case_does_not_matter() {
        assert_eq!(sorted(["b", "A", "C"]), ["A", "b", "C"]);
    }

    proptest! {
        #[test]
        fn any_two_numbers_are_in_order(a: u64, b: u64) {
            let key = |n: u64| NameKey::new(&format!("x{n}y"));
            prop_assert_eq!(key(a).cmp(&key(b)), a.cmp(&b));
        }
    }
}
