//! Small texts, with only what each test needs.

use std::io::{Seek as _, Write as _};

use super::*;
use crate::office::tests::package;

mod docx;
mod odt;

/// What becomes of an archive with these files.
fn written(files: &[(&str, &str)]) -> Result<Written, Unreadable> {
    let files: Vec<_> = files
        .iter()
        .map(|(name, text)| (*name, text.as_bytes()))
        .collect();
    read(file_of(&package(&files)))
}

fn file_of(content: &[u8]) -> File {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(content).unwrap();
    file.rewind().unwrap();
    file
}

/// Writes signs as numbers, as in the text itself.
fn signs(words: &str) -> String {
    let mut line = String::new();
    let words = block::Piece::Words(words.into(), block::Look::default());
    inline::write_line(&[words], inline::Rows::Many, &mut line);
    line
}

#[test]
fn nothing_in_a_text_is_taken_for_a_sign() {
    for (words, wanted) in [
        ("# a", "&#35; a"),
        ("1. a", "1&#46; a"),
        ("<b> &amp;", "&#60;b&#62; &#38;amp;"),
        ("  a  b", "&nbsp;&nbsp;a &nbsp;b"),
        ("a\tb\u{7}", "a&emsp;b"),
        ("Größe 漢字", "Größe 漢字"),
    ] {
        assert_eq!(signs(words), wanted);
    }
}

#[test]
fn others_are_no_texts() {
    let reason = |files| written(files).err();
    assert_eq!(reason(&[("a", "b")]), Some(Unreadable::Unknown));
    assert_eq!(reason(&[(word::MAIN, "<a>")]), Some(Unreadable::Broken));
    assert_eq!(
        reason(&[("encrypted-package", "")]),
        Some(Unreadable::Locked)
    );
    let archive = read(file_of(b"PK\x03\x04 and no more"));
    assert_eq!(archive.err(), Some(Unreadable::Broken));
}

#[test]
fn a_helper_that_was_taken_over_cannot_name_places_outside() {
    let checked = |start, end| {
        let written = Written {
            text: "aä".into(),
            places: vec![("a".into(), start, end)],
            ..Written::default()
        };
        Prose::checked(written, mpsc::channel().0)
    };
    assert_eq!(checked(1, 3).unwrap().place("a"), Some(1..3));
    for (start, end) in [(0, 2), (0, 9), (3, 1)] {
        assert!(checked(start, end).is_none());
    }
}

#[test]
fn a_text_stops_where_nobody_reads_on() {
    let paragraph = format!("<p><r><t>{}</t></r></p>", "stone ".repeat(2000));
    let body = format!("<d><body>{}</body></d>", paragraph.repeat(800));
    let text = written(&[(word::MAIN, &body)]).unwrap();
    assert!(text.is_cut);
    assert!((8 << 20..9 << 20).contains(&text.text.len()));
}
