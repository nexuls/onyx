//! [`Code`]: what the host tells the guests, so that they find the talk.

use std::fmt;

use thiserror::Error;

/// Without `0`, `O`, `1` and `I`, which are hard to tell apart when somebody reads them out.
const LETTERS: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const LENGTH: usize = 12;
/// In characters. An address with a code behind it is much shorter.
const LONGEST: usize = 500;

/// Twelve letters and digits, such as `7K4M-Q2XP-9TRD`. That is 60 bits, too many to guess.
///
/// Whoever has it can knock, so it is in no log.
#[derive(Clone, PartialEq, Eq)]
pub struct Code(String);

/// What was typed is not a code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("a code has twelve letters and digits, such as 7K4M-Q2XP-9TRD")]
pub struct NoCode;

impl Code {
    /// Makes one of bytes that nobody can guess.
    #[must_use]
    pub fn new(random: [u8; LENGTH]) -> Self {
        // 32 goes into 256 without a rest, so that no letter is more likely than another.
        let letters = random.map(|it| LETTERS[usize::from(it) % LETTERS.len()]);
        Self(letters.into_iter().map(char::from).collect())
    }

    /// Reads what was typed or pasted: the code in any spelling, or the whole link.
    ///
    /// # Errors
    ///
    /// Tells if there is no code in it.
    pub fn parse(typed: &str) -> Result<Self, NoCode> {
        if typed.len() > LONGEST {
            return Err(NoCode);
        }
        let code = typed.rsplit('#').next().unwrap_or(typed);
        let letters = code.chars().filter(|it| !it.is_whitespace() && *it != '-');
        let letters: String = letters.map(|it| it.to_ascii_uppercase()).collect();
        let is_code = letters.len() == LENGTH && letters.bytes().all(|it| LETTERS.contains(&it));
        is_code.then_some(Self(letters)).ok_or(NoCode)
    }

    /// The letters without anything between, as they stand in the link.
    #[must_use]
    pub fn letters(&self) -> &str {
        &self.0
    }
}

/// In groups of four, to be read out.
impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let all = self.letters();
        write!(f, "{}-{}-{}", &all[..4], &all[4..8], &all[8..])
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Code")
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn a_code_is_read_as_it_is_shown(random: [u8; LENGTH]) {
            let code = Code::new(random);
            prop_assert_eq!(Code::parse(&code.to_string()), Ok(code.clone()));
            let link = format!(" https://talk.example/#{}\n", code.letters());
            prop_assert_eq!(Code::parse(&link), Ok(code));
        }

        #[test]
        fn nothing_that_is_typed_breaks_it(typed: String) {
            let _ = Code::parse(&typed);
        }
    }

    #[test]
    fn how_it_is_spelled_does_not_matter() {
        let code = Code::parse("7K4M-Q2XP-9TRD").unwrap();
        assert_eq!(Code::parse("7k4m q2xp 9trd"), Ok(code.clone()));
        assert_eq!(Code::parse("7k4mq2xp9trd"), Ok(code));
    }

    #[test]
    fn what_is_no_code_is_refused() {
        for typed in [
            "",
            "7K4M-Q2XP",
            "7K4M-Q2XP-9TR0",
            "7K4M-Q2XP-9TRDD",
            "https://a.b/",
        ] {
            assert_eq!(Code::parse(typed), Err(NoCode), "{typed}");
        }
    }
}
