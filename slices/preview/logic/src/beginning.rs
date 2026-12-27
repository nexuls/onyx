//! [`Beginning`]: the first lines of a text, to recognise it by.
//!
//! Only bytes are turned into letters here, which no file can misuse. So this needs no
//! helper.

use std::io::{self, Read};

/// Far more than has room beside the files.
const BYTES: u64 = 16 << 10;
const LINES: usize = 100;
/// Files that machines wrote may have everything in one line.
const LETTERS: usize = 200;

/// Documents that may be written in letters only, and are not meant to be read so.
const DOCUMENTS: [&[u8]; 3] = [b"%PDF-", b"%!PS", b"{\\rtf"];

/// The first lines of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beginning {
    /// With one line break between two lines. Long lines are cut.
    pub text: String,
}

impl Beginning {
    /// `None` if this is no text. A text that starts with nothing but empty lines is one.
    pub(crate) fn read(file: impl Read) -> io::Result<Option<Self>> {
        let mut bytes = Vec::new();
        file.take(BYTES).read_to_end(&mut bytes)?;
        Ok(Self::parse(&bytes))
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        if DOCUMENTS.iter().any(|mark| bytes.starts_with(mark)) {
            return None;
        }
        let text = decode(bytes);
        if has_strange_letters(&text) {
            return None;
        }
        let lines = text.lines().take(LINES).map(|line| {
            let line = line.replace('\t', "    ");
            let shown = line.chars().filter(|letter| !letter.is_control());
            shown.take(LETTERS).collect::<String>()
        });
        let text = lines.collect::<Vec<_>>().join("\n");
        Some(Self { text })
    }
}

/// Whether nothing speaks against a text in these first bytes.
pub(crate) fn is_text(start: &[u8]) -> bool {
    !has_strange_letters(&decode(start))
}

/// Tabs, new pages, and the colours in the output of programs are fine.
fn has_strange_letters(text: &str) -> bool {
    text.contains(|letter| matches!(letter, '\0'..='\x08' | '\x0e'..='\x1a' | '\x1c'..='\x1f'))
}

/// UTF-16 only with the mark that belongs in front of it. What is not UTF-8 is most likely
/// an old text of Western Europe, and is good enough to look at when it is another one.
pub(crate) fn decode(bytes: &[u8]) -> String {
    for (mark, unit) in [
        (b"\xff\xfe", u16::from_le_bytes as fn([u8; 2]) -> u16),
        (b"\xfe\xff", u16::from_be_bytes),
    ] {
        if let Some(rest) = bytes.strip_prefix(mark) {
            let units: Vec<_> = rest.as_chunks().0.iter().map(|pair| unit(*pair)).collect();
            return String::from_utf16_lossy(&units);
        }
    }
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        // The last letter was cut in the middle.
        Err(error) if error.error_len().is_none() => {
            String::from_utf8_lossy(&bytes[..error.valid_up_to()]).into_owned()
        }
        Err(_) => bytes.iter().copied().map(char::from).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(bytes: &[u8]) -> Option<String> {
        let found = Beginning::read(bytes).unwrap();
        found.map(|beginning| beginning.text)
    }

    #[test]
    fn texts_are_read_in_their_encoding() {
        for (bytes, wanted) in [
            (&b"a\r\n\tb"[..], "a\n    b"),
            (b"", ""),
            (b"\xef\xbb\xbfa", "a"),
            (b"\xff\xfea\0b\0", "ab"),
            (b"\xfe\xff\0a\0b", "ab"),
            (b"caf\xe9 au", "café au"),
            (b"caf\xc3", "caf"),
            (b"\x1b[31mred", "[31mred"),
        ] {
            assert_eq!(text(bytes).as_deref(), Some(wanted));
        }
    }

    #[test]
    fn other_files_are_no_text() {
        for bytes in [
            &b"PK\x03\x04"[..],
            b"%PDF-1.7 letters",
            b"\x7fELF\x02",
            b"a\0b",
        ] {
            assert_eq!(text(bytes), None);
        }
    }

    #[test]
    fn a_text_without_end_is_cut() {
        let endless = io::repeat(b'a');
        let found = Beginning::read(endless).unwrap().unwrap();
        assert_eq!(found.text.len(), LETTERS);
        let lines = text("ä\n".repeat(9000).as_bytes()).unwrap();
        assert_eq!(lines.lines().count(), LINES);
    }
}
