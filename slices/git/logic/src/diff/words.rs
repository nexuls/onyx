//! Which words differ between two lines.

use std::ops::Range;

/// The least share of a line that has to stay the same. Below it both lines are about
/// something else, and marking words would be noise.
const ALIKE: f32 = 0.5;
/// Words are compared each with each, up to this many pairs. That is enough for lines
/// that somebody wrote.
const MOST_PAIRS: usize = 40_000;

/// The parts that differ, in the old line and in the new one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Differences {
    pub(super) old: Vec<Range<usize>>,
    pub(super) new: Vec<Range<usize>>,
}

/// Compares two versions of a line. `None` if they have too little in common.
pub(super) fn differences(old: &str, new: &str) -> Option<Differences> {
    let (old_ink, new_ink) = (ink(old), ink(new));
    let both = old_ink + new_ink;
    // Even if the shorter one is all in the longer one.
    if both == 0 || share(old_ink.min(new_ink), both) < ALIKE {
        return None;
    }
    let (old_words, new_words) = (words(old), words(new));
    let common = common(old, &old_words, new, &new_words);
    let same: usize = common
        .iter()
        .map(|&(at, _)| ink(&old[old_words[at].clone()]))
        .sum();
    if share(same, both) < ALIKE {
        return None;
    }
    Some(Differences {
        old: between(old, &old_words, common.iter().map(|&(at, _)| at)),
        new: between(new, &new_words, common.iter().map(|&(_, at)| at)),
    })
}

/// How much there is to see.
fn ink(text: &str) -> usize {
    text.bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .count()
}

#[expect(
    clippy::cast_precision_loss,
    reason = "lines are cut before that matters"
)]
fn share(same: usize, both: usize) -> f32 {
    2.0 * same as f32 / both as f32
}

#[derive(PartialEq, Eq)]
enum Kind {
    Word,
    Space,
    /// Each other sign is a word of its own.
    Sign,
}

fn kind(sign: char) -> Kind {
    if sign.is_alphanumeric() || sign == '_' {
        Kind::Word
    } else if sign.is_whitespace() {
        Kind::Space
    } else {
        Kind::Sign
    }
}

fn words(text: &str) -> Vec<Range<usize>> {
    let mut words: Vec<Range<usize>> = Vec::new();
    let mut last = Kind::Sign;
    for (at, sign) in text.char_indices() {
        let kind = kind(sign);
        let end = at + sign.len_utf8();
        match words.last_mut() {
            Some(word) if kind == last && kind != Kind::Sign => word.end = end,
            _ => words.push(at..end),
        }
        last = kind;
    }
    words
}

/// The longest list of words that both lines have in the same order, as places in
/// both lists.
fn common(
    old: &str,
    old_words: &[Range<usize>],
    new: &str,
    new_words: &[Range<usize>],
) -> Vec<(usize, usize)> {
    let same = |a: usize, b: usize| old[old_words[a].clone()] == new[new_words[b].clone()];
    let shorter = old_words.len().min(new_words.len());
    // Most lines differ only in the middle.
    let start = (0..shorter).take_while(|&at| same(at, at)).count();
    let end = (1..=shorter - start)
        .take_while(|back| same(old_words.len() - back, new_words.len() - back))
        .count();
    let (rows, columns) = (old_words.len() - start - end, new_words.len() - start - end);
    let mut common: Vec<_> = (0..start).map(|at| (at, at)).collect();
    if rows * columns <= MOST_PAIRS {
        // `best[row][column]` is the length of the list for what follows both.
        let width = columns + 1;
        let mut best = vec![0_u16; (rows + 1) * width];
        for row in (0..rows).rev() {
            for column in (0..columns).rev() {
                let at = row * width + column;
                best[at] = if same(start + row, start + column) {
                    best[at + width + 1] + 1
                } else {
                    best[at + width].max(best[at + 1])
                };
            }
        }
        let (mut row, mut column) = (0, 0);
        while row < rows && column < columns {
            let at = row * width + column;
            if same(start + row, start + column) {
                common.push((start + row, start + column));
                row += 1;
                column += 1;
            } else if best[at + width] >= best[at + 1] {
                row += 1;
            } else {
                column += 1;
            }
        }
    }
    let ends = (1..=end).rev();
    common.extend(ends.map(|back| (old_words.len() - back, new_words.len() - back)));
    common
}

/// Everything except for the common words. A space between two different words belongs
/// to them, so that a changed sentence is one mark.
fn between(
    text: &str,
    words: &[Range<usize>],
    common: impl Iterator<Item = usize>,
) -> Vec<Range<usize>> {
    let mut parts: Vec<Range<usize>> = Vec::new();
    let mut add = |part: Range<usize>| match parts.last_mut() {
        _ if part.is_empty() => {}
        Some(last) if text[last.end..part.start].trim().is_empty() => last.end = part.end,
        _ => parts.push(part),
    };
    let mut from = 0;
    for word in common.map(|at| &words[at]) {
        add(from..word.start);
        from = word.end;
    }
    add(from..text.len());
    parts
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// The line with its differences in brackets.
    fn marked(text: &str, parts: &[Range<usize>]) -> String {
        let mut marked = text.to_owned();
        for part in parts.iter().rev() {
            marked.insert(part.end, ']');
            marked.insert(part.start, '[');
        }
        marked
    }

    fn compare(old: &str, new: &str) -> Option<(String, String)> {
        let found = differences(old, new)?;
        Some((marked(old, &found.old), marked(new, &found.new)))
    }

    #[test]
    fn whole_words_are_marked() {
        for (old, new, old_marked, new_marked) in [
            ("let a = 1;", "let a = 12;", "let a = [1];", "let a = [12];"),
            ("f(a, b)", "f(a, c, b)", "f(a, b)", "f(a, [c, ]b)"),
            (
                "the old name of it is here",
                "the new word of it is here",
                "the [old name] of it is here",
                "the [new word] of it is here",
            ),
            (
                "  indented",
                "    indented",
                "[  ]indented",
                "[    ]indented",
            ),
            ("naïve = ü;", "naïve = ö;", "naïve = [ü];", "naïve = [ö];"),
        ] {
            let wanted = (old_marked.to_owned(), new_marked.to_owned());
            assert_eq!(compare(old, new), Some(wanted));
        }
    }

    #[test]
    fn different_lines_are_not_compared() {
        assert_eq!(compare("return 0;", "let list = Vec::new();"), None);
        assert_eq!(compare("}", "a much longer line }"), None);
        assert_eq!(compare("", ""), None);
        assert_eq!(compare("  ", " "), None);
    }

    proptest! {
        #[test]
        fn without_the_marks_both_lines_are_the_same(old in "[ab ü.]{0,12}", new in "[ab ü.]{0,12}") {
            if let Some(found) = differences(&old, &new) {
                let without = |text: &str, parts: &[Range<usize>]| {
                    let mut rest = text.to_owned();
                    for part in parts.iter().rev() {
                        rest.replace_range(part.clone(), "");
                    }
                    rest.replace(' ', "")
                };
                prop_assert_eq!(without(&old, &found.old), without(&new, &found.new));
            }
        }
    }
}
