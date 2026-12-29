//! [`GuestName`]: what a guest wants to be called, or the host. The host reads it before letting anybody
//! in, so it must not look like something else.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// One to 40 letters in one line, without signs that nobody sees.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct GuestName(String);

/// Why a name is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum NameError {
    /// Nothing that can be seen is in it.
    #[error("the name is empty")]
    Empty,
    /// More than 40 letters.
    #[error("the name is too long")]
    TooLong,
}

impl GuestName {
    /// In letters.
    pub const LONGEST: usize = 40;

    /// Reads what was typed. Spaces at the ends and signs that nobody sees are left out.
    ///
    /// # Errors
    ///
    /// Tells if nothing is left, or too much.
    pub fn parse(typed: &str) -> Result<Self, NameError> {
        one_line(typed, Self::LONGEST).map(Self)
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The same with a number behind it, for the second one with this name.
    #[must_use]
    pub fn numbered(&self, number: usize) -> Self {
        let end = format!(" {number}");
        let room = Self::LONGEST.saturating_sub(end.len());
        let begin: String = self.0.chars().take(room).collect();
        Self(format!("{}{end}", begin.trim_end()))
    }

    /// Whether people would take one for the other.
    #[must_use]
    pub fn is_like(&self, other: &Self) -> bool {
        self.0.to_lowercase() == other.0.to_lowercase()
    }
}

/// What can be seen of a text, in one line, with at most so many letters.
pub(crate) fn one_line(typed: &str, longest: usize) -> Result<String, NameError> {
    let words = typed.split(|it: char| it.is_whitespace() || it.is_control());
    let words = words.map(|word| word.chars().filter(|it| !is_hidden(*it)).collect());
    let words: Vec<String> = words.filter(|word: &String| !word.is_empty()).collect();
    let line = words.join(" ");
    match line.chars().count() {
        0 => Err(NameError::Empty),
        letters if letters <= longest => Ok(line),
        _ => Err(NameError::TooLong),
    }
}

/// Takes no room, or turns the direction of what follows. The joiners stay, since some
/// scripts need them.
const fn is_hidden(it: char) -> bool {
    matches!(it, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
        | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

impl fmt::Display for GuestName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for GuestName {
    type Error = NameError;

    fn try_from(typed: String) -> Result<Self, NameError> {
        Self::parse(&typed)
    }
}

impl From<GuestName> for String {
    fn from(name: GuestName) -> Self {
        name.0
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn only_what_can_be_seen_is_a_name() {
        let parse = |typed| GuestName::parse(typed).map(|it| it.to_string());
        assert_eq!(parse("  Asha \n Rao "), Ok("Asha Rao".into()));
        assert_eq!(parse("\u{202e}ahsA\u{0}"), Ok("ahsA".into()));
        for empty in ["", " \t", "\u{200b}\u{feff}"] {
            assert_eq!(parse(empty), Err(NameError::Empty));
        }
        assert_eq!(parse(&"क".repeat(41)), Err(NameError::TooLong));
    }

    #[test]
    fn a_second_one_gets_a_number() {
        let long = GuestName::parse(&"a".repeat(40)).unwrap();
        let second = long.numbered(2);
        assert_eq!(second.as_str(), format!("{} 2", "a".repeat(38)));
        assert!(
            GuestName::parse("ASHA")
                .unwrap()
                .is_like(&GuestName::parse("Asha").unwrap())
        );
    }

    proptest! {
        #[test]
        fn a_name_stays_what_it_is(typed in any::<String>()) {
            if let Ok(name) = GuestName::parse(&typed) {
                prop_assert_eq!(GuestName::parse(name.as_str()), Ok(name));
            }
        }
    }
}
