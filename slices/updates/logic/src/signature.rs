//! [`Key`]: tells our files from those of others.
//!
//! The checksums of a release lie beside its files, so whoever takes over the release could
//! change both. They are signed (Ed25519) with a key that only the project has, and the other
//! half of it is built into Onyx. The names of the files are among what is signed and contain
//! the version, so an old release cannot be passed off as a new one either.

use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};

use crate::Trouble;

/// What comes before the 32 bytes of the key in the file of OpenSSL.
const BEFORE: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];

/// The public half of the key for releases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(pub(crate) [u8; 32]);

impl Key {
    /// The one that is built in. `None` before the project has made one.
    #[must_use]
    pub fn built_in() -> Option<Self> {
        Self::parse(include_bytes!("../key.der"))
    }

    /// Reads the form in which OpenSSL writes it with `-outform DER`.
    #[must_use]
    pub fn parse(file: &[u8]) -> Option<Self> {
        let key = file.strip_prefix(&BEFORE)?;
        Some(Self(key.try_into().ok()?))
    }

    /// The SHA-256 of one file, from a signed list.
    pub(crate) fn sum_of(
        self,
        name: &str,
        sums: &[u8],
        signature: &[u8],
    ) -> Result<[u8; 32], Trouble> {
        UnparsedPublicKey::new(&ED25519, self.0)
            .verify(sums, signature)
            .map_err(|_| Trouble::NotSigned)?;
        let sums = std::str::from_utf8(sums).map_err(|_| Trouble::NotSigned)?;
        // Two spaces, or a star for files that were read as they are.
        let mut lines = sums.lines().filter_map(|line| line.split_once(' '));
        let line = lines.find(|(_, file)| file.trim_start_matches([' ', '*']) == name);
        line.and_then(|(sum, _)| parse_sum(sum))
            .ok_or(Trouble::NotSigned)
    }
}

fn parse_sum(text: &str) -> Option<[u8; 32]> {
    let mut sum = [0; 32];
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    for (place, byte) in sum.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[place * 2..place * 2 + 2], 16).ok()?;
    }
    Some(sum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Signer;

    #[test]
    fn only_a_signed_list_counts() {
        let ours = Signer::new();
        let line = |digit: &str, name: &str| format!("{}  {name}\n", digit.repeat(64));
        let list = line("a", "one") + &line("b", "two");
        let (list, signature) = (list.as_bytes(), ours.sign(list.as_bytes()));
        let sum = |key: Key, name, list, signature: &[u8]| key.sum_of(name, list, signature);
        assert_eq!(
            sum(ours.key(), "two", list, &signature).unwrap(),
            [0xbb; 32]
        );

        let changed = line("c", "two");
        let not_ours = Signer::new();
        for result in [
            sum(ours.key(), "three", list, &signature),
            sum(ours.key(), "two", changed.as_bytes(), &signature),
            sum(ours.key(), "two", list, &not_ours.sign(list)),
            sum(ours.key(), "two", list, b""),
        ] {
            assert!(matches!(result, Err(Trouble::NotSigned)));
        }
    }

    #[test]
    fn a_key_of_openssl_can_be_read() {
        let file = [&BEFORE[..], &[7; 32]].concat();
        assert_eq!(Key::parse(&file), Some(Key([7; 32])));
        assert_eq!(Key::parse(&file[..43]), None);
        assert_eq!(Key::parse(b""), None);
        // It is empty, or a real one, but never something else.
        let built_in = include_bytes!("../key.der");
        assert!(built_in.is_empty() || Key::built_in().is_some());
    }
}
