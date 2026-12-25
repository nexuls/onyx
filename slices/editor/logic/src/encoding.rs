//! [`Encoding`]: how characters are stored as bytes.
//!
//! Nothing in a text file names its encoding, so it is guessed. UTF-8 is almost
//! never found by accident, and UTF-16 is only taken with the mark that belongs
//! at its beginning. What is left is most likely an old file from Windows. Its
//! encoding gives a meaning to every byte, so nothing is lost even if the guess
//! is wrong: every byte becomes one character, and the same byte again.

/// The encodings that can be read and written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// Nearly every file of today.
    Utf8,
    /// The same with a mark in front, as some programs on Windows write it.
    Utf8Marked,
    /// Two bytes for most characters, the lower one first.
    Utf16Little,
    /// Two bytes for most characters, the higher one first.
    Utf16Big,
    /// One byte for each character of Western European languages.
    Windows1252,
}

const UTF8_MARK: &[u8] = b"\xef\xbb\xbf";
const LITTLE_MARK: &[u8] = b"\xff\xfe";
const BIG_MARK: &[u8] = b"\xfe\xff";

/// The characters of Windows-1252 from 0x80 to 0x9F. All others have the number
/// of their byte. Five bytes are not in use and stand for themselves.
const WINDOWS: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

impl Encoding {
    /// How it is usually called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Marked => "UTF-8 with BOM",
            Self::Utf16Little => "UTF-16 LE",
            Self::Utf16Big => "UTF-16 BE",
            Self::Windows1252 => "Windows-1252",
        }
    }

    /// The encoding of a file and its text, or `None` if the bytes do not fit
    /// the mark in front of them.
    pub(crate) fn decode(bytes: &[u8]) -> Option<(Self, String)> {
        if let Some(rest) = bytes.strip_prefix(UTF8_MARK) {
            let text = std::str::from_utf8(rest).ok()?;
            return Some((Self::Utf8Marked, text.to_owned()));
        }
        for (mark, encoding) in [(LITTLE_MARK, Self::Utf16Little), (BIG_MARK, Self::Utf16Big)] {
            if let Some(rest) = bytes.strip_prefix(mark) {
                return Some((encoding, encoding.decode_pairs(rest)?));
            }
        }
        if let Ok(text) = std::str::from_utf8(bytes) {
            return Some((Self::Utf8, text.to_owned()));
        }
        let text = bytes.iter().map(|byte| match byte {
            0x80..=0x9f => WINDOWS[usize::from(byte - 0x80)],
            _ => char::from(*byte),
        });
        Some((Self::Windows1252, text.collect()))
    }

    fn decode_pairs(self, bytes: &[u8]) -> Option<String> {
        let (pairs, rest) = bytes.as_chunks::<2>();
        let units = pairs.iter().map(|pair| match self {
            Self::Utf16Big => u16::from_be_bytes(*pair),
            Self::Utf8 | Self::Utf8Marked | Self::Utf16Little | Self::Windows1252 => {
                u16::from_le_bytes(*pair)
            }
        });
        let text = char::decode_utf16(units).collect::<Result<_, _>>().ok()?;
        rest.is_empty().then_some(text)
    }

    /// The bytes for a text.
    ///
    /// # Errors
    ///
    /// Returns the first character that this encoding does not have.
    pub(crate) fn encode(self, text: &str) -> Result<Vec<u8>, char> {
        let marked = |mark: &[u8]| {
            let mut bytes = Vec::with_capacity(mark.len() + text.len() * 2);
            bytes.extend_from_slice(mark);
            bytes
        };
        match self {
            Self::Utf8 => Ok(text.as_bytes().to_vec()),
            Self::Utf8Marked => {
                let mut bytes = marked(UTF8_MARK);
                bytes.extend_from_slice(text.as_bytes());
                Ok(bytes)
            }
            Self::Utf16Little => {
                let mut bytes = marked(LITTLE_MARK);
                bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
                Ok(bytes)
            }
            Self::Utf16Big => {
                let mut bytes = marked(BIG_MARK);
                bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
                Ok(bytes)
            }
            Self::Windows1252 => text
                .chars()
                .map(|char| to_windows(char).ok_or(char))
                .collect(),
        }
    }
}

fn to_windows(char: char) -> Option<u8> {
    if let Ok(byte @ (0..=0x7f | 0xa0..)) = u8::try_from(char) {
        return Some(byte);
    }
    let position = WINDOWS.iter().position(|known| *known == char)?;
    Some(0x80 + u8::try_from(position).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_has_a_character_and_goes_back() {
        let bytes: Vec<_> = (0..=255).collect();
        let (encoding, text) = Encoding::decode(&bytes).unwrap();
        assert_eq!(encoding, Encoding::Windows1252);
        assert_eq!(encoding.encode(&text).unwrap(), bytes);
        assert_eq!(encoding.encode("5 € → 6"), Err('→'));
    }

    #[test]
    fn marks_decide() {
        for (bytes, encoding) in [
            (b"\xef\xbb\xbf\xc3\xa4".as_slice(), Encoding::Utf8Marked),
            (b"\xc3\xa4", Encoding::Utf8),
            (b"\xff\xfe\xe4\x00", Encoding::Utf16Little),
            (b"\xfe\xff\x00\xe4", Encoding::Utf16Big),
            (b"\xe4", Encoding::Windows1252),
        ] {
            assert_eq!(Encoding::decode(bytes), Some((encoding, "ä".to_owned())));
            assert_eq!(encoding.encode("ä").unwrap(), bytes);
        }
        // Half a character, and half of a pair.
        assert_eq!(Encoding::decode(b"\xff\xfe\xe4"), None);
        assert_eq!(Encoding::decode(b"\xff\xfe\x00\xd8"), None);
        assert_eq!(Encoding::decode(b"\xef\xbb\xbf\xff"), None);
    }
}
