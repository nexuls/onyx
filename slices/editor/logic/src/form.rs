//! [`Form`]: how a text is stored, apart from what it says.
//!
//! The promise of this module: a text that was read and not changed is written
//! as the very same bytes. It is kept by trying it out on every file.

use crate::{Encoding, LineEnding};

/// The form of a text file. Only reading one gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Form {
    encoding: Encoding,
    endings: LineEnding,
}

/// The bytes are no text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("this is not a text file")]
pub struct NotText;

/// The encoding of the file lacks a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("“{character}” does not exist in {}", encoding.name())]
pub struct Unwritable {
    /// The first of them.
    pub character: char,
    /// The encoding that lacks it.
    pub encoding: Encoding,
}

impl Form {
    /// Reads a text. It has one character at the end of each line, unless the
    /// file mixes both kinds.
    ///
    /// # Errors
    ///
    /// Fails when the bytes are no text, or would not come back the same.
    pub fn read(bytes: &[u8]) -> Result<(Self, String), NotText> {
        let (encoding, text) = Encoding::decode(bytes).ok_or(NotText)?;
        if !looks_like_text(&text) {
            return Err(NotText);
        }
        let endings = LineEnding::of(&text);
        let form = Self { encoding, endings };
        let edited = endings.remove(text);
        if form.write(&edited).is_ok_and(|written| written == bytes) {
            return Ok((form, edited));
        }
        // Rare: a stray character before the ending of a line. Left alone, it
        // cannot be mistaken for a part of it.
        let (encoding, text) = Encoding::decode(bytes).ok_or(NotText)?;
        let form = Self {
            encoding,
            endings: LineEnding::Mixed,
        };
        let same = form.write(&text).is_ok_and(|written| written == bytes);
        same.then_some((form, text)).ok_or(NotText)
    }

    /// The bytes for a text in this form.
    ///
    /// # Errors
    ///
    /// Fails when the encoding lacks a character of the text.
    pub fn write(self, text: &str) -> Result<Vec<u8>, Unwritable> {
        let encoding = self.encoding;
        encoding
            .encode(&self.endings.insert(text))
            .map_err(|character| Unwritable {
                character,
                encoding,
            })
    }

    /// The same with an encoding that has every character.
    #[must_use]
    pub const fn in_utf8(self) -> Self {
        Self {
            encoding: Encoding::Utf8,
            endings: self.endings,
        }
    }

    /// How characters are stored.
    #[must_use]
    pub const fn encoding(self) -> Encoding {
        self.encoding
    }

    /// How lines end.
    #[must_use]
    pub const fn endings(self) -> LineEnding {
        self.endings
    }
}

/// Programs, pictures and archives are full of characters that no text has.
fn looks_like_text(text: &str) -> bool {
    !text.chars().any(|char| {
        // Tabs, new pages, and the colours in the output of programs are fine.
        matches!(char, '\0'..='\x08' | '\x0e'..='\x1a' | '\x1c'..='\x1f')
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn lines_are_edited_with_one_character_at_their_end() {
        let (form, text) = Form::read(b"a\r\nb\r\n").unwrap();
        assert_eq!(
            (form.endings(), text.as_str()),
            (LineEnding::CrLf, "a\nb\n")
        );
        // Pasted from somewhere else.
        assert_eq!(form.write("a\nb\r\nc").unwrap(), b"a\r\nb\r\nc");
        let (form, text) = Form::read(b"a\nb").unwrap();
        assert_eq!((form.endings(), text.as_str()), (LineEnding::Lf, "a\nb"));
        assert_eq!(form.write("a\r\n").unwrap(), b"a\n");
        let (form, text) = Form::read(b"a\nb\r\n").unwrap();
        assert_eq!(form.endings(), LineEnding::Mixed);
        assert_eq!(text, "a\nb\r\n");
    }

    #[test]
    fn other_files_are_no_text() {
        for bytes in [
            b"\x7fELF\x02\x01\x00".as_slice(),
            b"\x89PNG\r\n\x1a\n\0",
            b"a\0b",
        ] {
            assert_eq!(Form::read(bytes), Err(NotText));
        }
        assert!(Form::read(b"").is_ok());
        assert!(Form::read(b"\x1b[31mred\x1b[0m\tand a tab\x0c").is_ok());
    }

    #[test]
    fn a_missing_character_is_named() {
        let (form, _) = Form::read(b"caf\xe9").unwrap();
        let error = form.write("café → bar").unwrap_err();
        assert_eq!(error.to_string(), "“→” does not exist in Windows-1252");
        assert_eq!(form.in_utf8().write("→").unwrap(), "→".as_bytes());
    }

    proptest! {
        #[test]
        fn whatever_is_opened_can_be_saved_unchanged(
            mark in prop::sample::select(vec![&b""[..], b"\xef\xbb\xbf", b"\xff\xfe", b"\xfe\xff"]),
            rest in prop::collection::vec(prop::sample::select(b"a\r\n\t\xe4\xc3\x80\x20".to_vec()), 0..24),
        ) {
            let bytes = [mark, &rest].concat();
            if let Ok((form, text)) = Form::read(&bytes) {
                prop_assert_eq!(form.write(&text).unwrap(), bytes);
            }
        }
    }
}
