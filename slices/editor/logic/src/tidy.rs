//! What is put in order before a text is saved, if the user wants that.

use std::ops::Range;

/// What to put in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tidy {
    /// Takes away spaces and tabs at the ends of lines.
    pub trims: bool,
    /// Ends the last line with a line break.
    pub ends_last_line: bool,
}

/// The one place to replace, and what comes there. `None` if the text is in order. One
/// place, so that one step back undoes all of it.
#[must_use]
pub fn tidied(text: &str, tidy: Tidy) -> Option<(Range<usize>, String)> {
    let mut wanted = String::with_capacity(text.len() + 1);
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            wanted.push('\n');
        }
        wanted.push_str(if tidy.trims {
            line.trim_end_matches([' ', '\t'])
        } else {
            line
        });
    }
    if tidy.ends_last_line && !wanted.is_empty() && !wanted.ends_with('\n') {
        wanted.push('\n');
    }
    if wanted == text {
        return None;
    }
    let same = |(a, b): &(char, char)| a == b;
    let before = text.chars().zip(wanted.chars()).take_while(same);
    let start: usize = before.map(|(letter, _)| letter.len_utf8()).sum();
    let ends = text[start..].chars().rev();
    let after = ends.zip(wanted[start..].chars().rev()).take_while(same);
    let end: usize = after.map(|(letter, _)| letter.len_utf8()).sum();
    let new = wanted[start..wanted.len() - end].to_owned();
    Some((start..text.len() - end, new))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(text: &str, trims: bool, ends_last_line: bool) -> String {
        let tidy = Tidy {
            trims,
            ends_last_line,
        };
        let mut text = text.to_owned();
        if let Some((place, new)) = tidied(&text, tidy) {
            text.replace_range(place, &new);
        }
        text
    }

    #[test]
    fn only_the_ends_of_lines_change() {
        assert_eq!(after("ü  \n\t b \t\n\n c", true, false), "ü\n\t b\n\n c");
        assert_eq!(after("a ", true, true), "a\n");
        assert_eq!(after("a ", false, true), "a \n");
        assert_eq!(after("a \n\n", false, false), "a \n\n");
        assert_eq!(after("", true, true), "");
        let place = tidied(
            "one\ntwo  \nthree",
            Tidy {
                trims: true,
                ends_last_line: false,
            },
        );
        assert_eq!(place, Some((7..9, String::new())));
    }
}
