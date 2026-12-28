//! Turns the bytes of a line into text that can be drawn.
//!
//! What a diff shows is what somebody approves. So nothing in it is invisible: signs
//! that reorder or hide text are written out, which is how harmful code was once
//! smuggled through reviews.

use std::fmt::Write as _;

/// Tabs go on to the next multiple of this, unless the user wants something else.
pub(crate) const TAB: usize = 4;
/// Longer lines are cut, since nobody reads them and drawing them would take long.
const LONGEST: usize = 2_000;
const CUT: char = '…';

/// What to do with a carriage return at the end of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineEnds {
    /// All lines have one, so it says nothing.
    Alike,
    /// Only some have one, and that may be all that changed.
    Mixed,
}

/// The text of a line. Bytes that are no UTF-8 are replaced by a sign.
pub(crate) fn shown(bytes: &[u8], ends: LineEnds) -> String {
    shown_with(bytes, ends, TAB)
}

/// The same with tabs that go on to the next multiple of `tab`.
pub(crate) fn shown_with(bytes: &[u8], ends: LineEnds, tab: usize) -> String {
    let (bytes, end) = match bytes.strip_suffix(b"\r") {
        Some(bytes) => (bytes, ends == LineEnds::Mixed),
        None => (bytes, false),
    };
    // No sign has more than four bytes. Whatever is cut in the middle is not shown.
    let start = &bytes[..bytes.len().min(LONGEST * 4)];
    let mut text = String::with_capacity(start.len() + 4);
    let mut column = 0;
    for sign in String::from_utf8_lossy(start).chars() {
        if column >= LONGEST {
            text.push(CUT);
            return text;
        }
        match sign {
            '\t' => {
                let spaces = tab - column % tab;
                text.extend(std::iter::repeat_n(' ', spaces));
                column += spaces - 1;
            }
            '\0'..='\x1f' => text.push(picture(sign)),
            '\x7f' => text.push('␡'),
            _ if is_invisible(sign) => {
                // Writing to a string cannot fail.
                let _ = write!(text, "<U+{:04X}>", u32::from(sign));
            }
            _ => text.push(sign),
        }
        column += 1;
    }
    if end {
        text.push('␍');
    }
    text
}

/// Unicode has a picture for each control character, in the same order.
fn picture(control: char) -> char {
    char::from_u32(0x2400 + u32::from(control)).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// Whether a sign changes how others look without being seen itself.
const fn is_invisible(sign: char) -> bool {
    matches!(
        sign,
        '\u{80}'..='\u{9f}'
            | '\u{ad}'
            | '\u{61c}'
            | '\u{200b}'
            | '\u{200e}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_are_as_wide_as_wanted() {
        let shown = |tab| shown_with(b"a\tb", LineEnds::Alike, tab);
        assert_eq!([shown(1), shown(2), shown(8)], ["a b", "a b", "a       b"]);
    }

    #[test]
    fn everything_in_a_line_can_be_seen() {
        let read = |bytes: &[u8]| shown(bytes, LineEnds::Alike);
        assert_eq!(read(b"\ta\tb"), "    a   b");
        assert_eq!(read("ü👩‍💻".as_bytes()), "ü👩‍💻");
        assert_eq!(read(b"a\xffb\x1b[0m"), "a\u{fffd}b␛[0m");
        assert_eq!(read("a\u{202e}b".as_bytes()), "a<U+202E>b");
    }

    #[test]
    fn a_line_break_is_shown_if_lines_differ_in_it() {
        assert_eq!(shown(b"a\r", LineEnds::Alike), "a");
        assert_eq!(shown(b"a\r", LineEnds::Mixed), "a␍");
        assert_eq!(shown(b"a\rb", LineEnds::Alike), "a␍b");
    }

    #[test]
    fn very_long_lines_are_cut() {
        let text = shown(&b"a".repeat(LONGEST * 9), LineEnds::Mixed);
        assert_eq!(text.chars().count(), LONGEST + 1);
        assert!(text.ends_with(CUT));
        let fits = "ü".repeat(LONGEST);
        assert_eq!(shown(fits.as_bytes(), LineEnds::Mixed), fits);
    }
}
