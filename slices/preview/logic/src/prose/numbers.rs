//! Counts the points of lists and headings as office programs do: several levels, each with
//! a form of its own, as in `2.1 (c)`.

use super::block::Mark;

/// Word and Writer have 9 and 10.
pub(super) const LEVELS: usize = 10;

/// How the numbers of a level are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Digits {
    Usual,
    /// With a zero in front, as in `03`.
    Two,
    SmallLetters,
    Letters,
    SmallRoman,
    Roman,
    /// It has none.
    None,
}

/// What stands in front of the points of a level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Form {
    Dot,
    Counted {
        digits: Digits,
        start: u32,
        /// `%1` stands for the number of the first level, and so on.
        words: String,
    },
}

/// The levels of one list, and where each of them stands.
#[derive(Clone, Debug, Default)]
pub(super) struct Counter {
    forms: Vec<Form>,
    counts: [Option<u32>; LEVELS],
}

impl Counter {
    pub(super) const fn new(forms: Vec<Form>) -> Self {
        Self {
            forms,
            counts: [None; LEVELS],
        }
    }

    /// Goes on with this number the next time.
    pub(super) fn set(&mut self, level: usize, next: u32) {
        if let Some(count) = self.counts.get_mut(level) {
            *count = next.checked_sub(1);
            if next == 0 {
                // One below nothing cannot be noted, and hardly anybody begins there.
                *count = None;
            }
        }
    }

    /// The mark of the next point on this level.
    pub(super) fn next(&mut self, level: usize) -> Mark {
        let level = level.min(LEVELS - 1);
        let start = self.start(level);
        let count = self.counts[level].map_or(start, |count| count.saturating_add(1));
        self.counts[level] = Some(count);
        self.counts[level + 1..].fill(None);
        let Some(Form::Counted { digits, words, .. }) = self.forms.get(level) else {
            return Mark::Dot;
        };
        let own = format!("%{}", level + 1);
        let is_plain = words
            .strip_prefix(&own)
            .is_some_and(|it| matches!(it, "." | ")"));
        if *digits == Digits::Usual && is_plain {
            return Mark::Number(count);
        }
        let mut words = words.clone();
        // From the last, as `%1` is also the beginning of `%10`.
        for (number, form) in self.forms.iter().enumerate().take(LEVELS).rev() {
            let digits = match form {
                Form::Counted { digits, .. } => *digits,
                Form::Dot => Digits::None,
            };
            let count = self.counts[number].unwrap_or_else(|| self.start(number));
            words = words.replace(&format!("%{}", number + 1), &written(count, digits));
        }
        let words = words.trim();
        if words.is_empty() {
            Mark::None
        } else {
            Mark::Words(words.to_owned())
        }
    }

    fn start(&self, level: usize) -> u32 {
        match self.forms.get(level) {
            Some(Form::Counted { start, .. }) => *start,
            Some(Form::Dot) | None => 1,
        }
    }
}

/// In front of a heading, where every number is a word.
pub(super) fn in_words(mark: Mark) -> Option<String> {
    match mark {
        Mark::Number(number) => Some(format!("{number}. ")),
        Mark::Words(words) => Some(format!("{words} ")),
        Mark::Dot | Mark::None => None,
    }
}

fn written(count: u32, digits: Digits) -> String {
    match digits {
        Digits::Usual => count.to_string(),
        Digits::Two => format!("{count:02}"),
        Digits::Letters => letters(count),
        Digits::SmallLetters => letters(count).to_lowercase(),
        Digits::Roman => roman(count),
        Digits::SmallRoman => roman(count).to_lowercase(),
        Digits::None => String::new(),
    }
}

/// After Z comes AA, and then BB.
fn letters(count: u32) -> String {
    let Some(before) = count.checked_sub(1) else {
        return "0".into();
    };
    let letter = char::from_u32(u32::from('A') + before % 26).unwrap_or('A');
    let times = (before / 26 + 1).min(20);
    (0..times).map(|_| letter).collect()
}

fn roman(count: u32) -> String {
    const SIGNS: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    // The Romans had no zero, and no large numbers either.
    if !(1..4000).contains(&count) {
        return count.to_string();
    }
    let (mut rest, mut roman) = (count, String::new());
    for (value, sign) in SIGNS {
        while rest >= value {
            roman.push_str(sign);
            rest -= value;
        }
    }
    roman
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counted(digits: Digits, words: &str) -> Form {
        Form::Counted {
            digits,
            start: 1,
            words: words.into(),
        }
    }

    #[test]
    fn levels_count_by_themselves_and_know_those_above() {
        let mut counter = Counter::new(vec![
            counted(Digits::Usual, "%1."),
            counted(Digits::SmallLetters, "(%2)"),
            counted(Digits::Roman, "%1.%2.%3"),
            Form::Dot,
        ]);
        let words = |words: &str| Mark::Words(words.into());
        assert_eq!(counter.next(0), Mark::Number(1));
        assert_eq!(counter.next(1), words("(a)"));
        assert_eq!(counter.next(1), words("(b)"));
        assert_eq!(counter.next(2), words("1.b.I"));
        assert_eq!(counter.next(0), Mark::Number(2));
        assert_eq!(counter.next(1), words("(a)"));
        assert_eq!(counter.next(3), Mark::Dot);
        assert_eq!(counter.next(99), Mark::Dot);
        counter.set(0, 7);
        assert_eq!(counter.next(0), Mark::Number(7));
    }

    #[test]
    fn numbers_have_many_forms() {
        for (count, digits, wanted) in [
            (3, Digits::Two, "03"),
            (27, Digits::Letters, "AA"),
            (0, Digits::Letters, "0"),
            (1994, Digits::Roman, "MCMXCIV"),
            (4, Digits::SmallRoman, "iv"),
            (u32::MAX, Digits::Roman, "4294967295"),
        ] {
            assert_eq!(written(count, digits), wanted);
        }
    }
}
