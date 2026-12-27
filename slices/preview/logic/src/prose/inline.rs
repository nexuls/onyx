//! Writes the pieces of a line so that Markdown takes nothing in them for a sign of its own.
//!
//! Looks are written as HTML, which works inside of words too, where stars do not. Letters
//! that mean something are written as numbers, as in `&#42;`.

use std::fmt::Write as _;

use super::block::{Face, Look, Piece};

/// The letters that Markdown may read as something else, somewhere.
const SIGNS: &str = "\\`*_{}[]<>()#+-.!|&~:$=^@/\"'%";

/// What a link and a picture lead to is not read again, so these would end them.
const ENDS: &str = " \"'<>|`\\{}^\n\r\t";

/// Names a picture of the text, before its number.
pub(super) const PICTURE: &str = "picture:";

/// Names a note, before its number.
const NOTE: &str = "n";

/// Whether a line may have more than one row on screen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rows {
    Many,
    One,
}

pub(super) fn write_line(line: &[Piece], rows: Rows, out: &mut String) {
    let mut writer = Writer {
        out,
        after_space: true,
    };
    let mut rest = line;
    while let Some(first) = rest.first() {
        let target = target(first);
        let same = rest
            .iter()
            .take_while(|it| self::target(it) == target)
            .count();
        let (together, after) = rest.split_at(same);
        // One link stays one, however many looks its words have.
        if let Some(target) = target {
            let _ = write!(writer.out, "<a href=\"{}\">", address(target));
        }
        for piece in together {
            writer.piece(piece, rows);
        }
        if target.is_some() {
            writer.out.push_str("</a>");
        }
        rest = after;
    }
}

/// Its text stands at the end.
pub(super) fn write_note(number: usize, line: &[Piece], out: &mut String) {
    let _ = write!(out, "[^{NOTE}{number}]: ");
    write_line(line, Rows::Many, out);
}

fn target(piece: &Piece) -> Option<&str> {
    match piece {
        Piece::Words(_, look) => look.link.as_deref(),
        Piece::Break | Piece::Picture { .. } | Piece::Note(_) | Piece::Place(_) | Piece::Sheet => {
            None
        }
    }
}

struct Writer<'a> {
    out: &'a mut String,
    /// Markdown makes one space of many, and none of those at the beginning.
    after_space: bool,
}

impl Writer<'_> {
    fn piece(&mut self, piece: &Piece, rows: Rows) {
        match piece {
            Piece::Words(words, look) => self.words(words, look),
            Piece::Break if rows == Rows::Many => {
                self.out.push_str("<br>");
                self.after_space = true;
            }
            Piece::Break => self.escaped(" "),
            Piece::Picture {
                number,
                width,
                words,
            } => {
                let _ = write!(self.out, "<img src=\"{PICTURE}{number}\"");
                if let Some(width) = width {
                    let _ = write!(self.out, " width=\"{width}\"");
                }
                self.out.push_str(" alt=\"");
                self.escaped(words);
                self.out.push_str("\">");
                self.after_space = false;
            }
            Piece::Note(number) => {
                let _ = write!(self.out, "[^{NOTE}{number}]");
                self.after_space = false;
            }
            Piece::Place(_) | Piece::Sheet => {}
        }
    }

    fn words(&mut self, words: &str, look: &Look) {
        let tags = look.faces.iter().filter_map(|face| match face {
            Face::Bold => Some("strong"),
            Face::Italic => Some("em"),
            // Links have a line by themselves.
            Face::Underlined => look.link.is_none().then_some("u"),
            Face::Struck => Some("del"),
            Face::Raised => Some("sup"),
            Face::Lowered => Some("sub"),
            Face::Capitals | Face::Hidden => None,
        });
        let tags: Vec<_> = tags.collect();
        if let Some(marker) = look.marker {
            let _ = write!(self.out, "<mark color=\"{marker}\">");
        }
        for tag in &tags {
            let _ = write!(self.out, "<{tag}>");
        }
        self.escaped(words);
        for tag in tags.iter().rev() {
            let _ = write!(self.out, "</{tag}>");
        }
        if look.marker.is_some() {
            self.out.push_str("</mark>");
        }
    }

    fn escaped(&mut self, words: &str) {
        for letter in words.chars() {
            let is_space = matches!(letter, ' ' | '\n' | '\r');
            match letter {
                _ if is_space && self.after_space => self.out.push_str("&nbsp;"),
                _ if is_space => self.out.push(' '),
                '\t' => self.out.push_str("&emsp;"),
                '\u{a0}' => self.out.push_str("&nbsp;"),
                _ if letter.is_control() => {}
                _ if SIGNS.contains(letter) => {
                    let _ = write!(self.out, "&#{};", u32::from(letter));
                }
                _ => self.out.push(letter),
            }
            self.after_space = is_space;
        }
    }
}

fn address(link: &str) -> String {
    let mut address = String::new();
    for letter in link.chars() {
        if ENDS.contains(letter) || letter.is_control() {
            let mut bytes = [0; 4];
            for byte in letter.encode_utf8(&mut bytes).bytes() {
                let _ = write!(address, "%{byte:02X}");
            }
        } else {
            address.push(letter);
        }
    }
    address
}
