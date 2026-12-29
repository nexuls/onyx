//! [`Signal`]: what a guest can tell the speaker with one press (TLK-08).
//!
//! The speaker chooses the words beforehand, and a guest only names them. A signal is
//! something to look at: nothing in it can name a program, so a code in the wrong hands
//! opens nothing.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::GuestName;
use crate::guest_name::one_line;

/// One to 30 letters in one line, without signs that nobody sees.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SignalWords(String);

impl SignalWords {
    /// In letters.
    pub const LONGEST: usize = 30;

    /// Reads what was typed. `None` if nothing is left, or too much.
    #[must_use]
    pub fn parse(typed: &str) -> Option<Self> {
        one_line(typed, Self::LONGEST).ok().map(Self)
    }

    /// The words.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SignalWords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for SignalWords {
    type Error = &'static str;

    fn try_from(typed: String) -> Result<Self, Self::Error> {
        Self::parse(&typed).ok_or("these are no words for a signal")
    }
}

impl From<SignalWords> for String {
    fn from(words: SignalWords) -> Self {
        words.0
    }
}

/// The picture beside the words. One that a newer Onyx has is shown as a bell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum Symbol {
    Clock,
    Loud,
    Question,
    Hand,
    Pause,
    Slow,
    Good,
    #[serde(other)]
    Bell,
}

impl Symbol {
    /// Every one, in the order offered to users.
    pub const ALL: [Self; 8] = [
        Self::Clock,
        Self::Loud,
        Self::Question,
        Self::Hand,
        Self::Pause,
        Self::Slow,
        Self::Good,
        Self::Bell,
    ];
}

/// The colour. Each side has its own shade of it, which fits its theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs, reason = "the names are the documentation")]
pub enum Hue {
    Yellow,
    Red,
    Green,
    Violet,
    #[serde(other)]
    Blue,
}

impl Hue {
    /// Every one, in the order offered to users.
    pub const ALL: [Self; 5] = [
        Self::Yellow,
        Self::Red,
        Self::Green,
        Self::Blue,
        Self::Violet,
    ];
}

/// A button for the guests, and what appears when one presses it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Signal {
    /// What it says.
    pub words: SignalWords,
    /// What stands beside that.
    pub symbol: Symbol,
    /// How it stands out.
    pub hue: Hue,
}

/// The buttons that guests have, which are at most eight.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Signal>", into = "Vec<Signal>")]
pub struct Signals(Vec<Signal>);

impl Signals {
    /// More would leave no room for the notes.
    pub const MOST: usize = 8;

    /// `None` if there are too many.
    #[must_use]
    pub fn new(all: Vec<Signal>) -> Option<Self> {
        if all.len() > Self::MOST {
            return None;
        }
        Some(Self(all))
    }

    /// In their order.
    #[must_use]
    pub fn all(&self) -> &[Signal] {
        &self.0
    }

    /// The first one that says this.
    #[must_use]
    pub fn find(&self, words: &SignalWords) -> Option<&Signal> {
        self.0.iter().find(|it| it.words == *words)
    }
}

impl TryFrom<Vec<Signal>> for Signals {
    type Error = &'static str;

    fn try_from(all: Vec<Signal>) -> Result<Self, Self::Error> {
        Self::new(all).ok_or("there are too many signals")
    }
}

impl From<Signals> for Vec<Signal> {
    fn from(signals: Signals) -> Self {
        signals.0
    }
}

/// A signal that everybody in the talk sees now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sent {
    /// By name, since they may have left.
    pub who: GuestName,
    /// What they have pressed.
    pub signal: Signal,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_newer_onyx_has_is_still_shown() {
        let text = r#"{"words":" Break\n please ","symbol":"coffee","hue":"pink"}"#;
        let signal: Signal = serde_json::from_str(text).unwrap();
        assert_eq!(signal.words.as_str(), "Break please");
        assert_eq!((signal.symbol, signal.hue), (Symbol::Bell, Hue::Blue));
        let hues = Hue::ALL.map(|hue| serde_json::to_string(&hue).unwrap());
        assert_eq!(hues[1], r#""red""#);
        for symbol in Symbol::ALL {
            let text = serde_json::to_string(&symbol).unwrap();
            assert_eq!(serde_json::from_str::<Symbol>(&text).unwrap(), symbol);
        }
    }

    #[test]
    fn there_are_few_and_short_ones() {
        assert_eq!(SignalWords::parse(" \u{200b}"), None);
        assert_eq!(SignalWords::parse(&"a".repeat(31)), None);
        let one = Signal {
            words: SignalWords::parse("Question").unwrap(),
            symbol: Symbol::Question,
            hue: Hue::Blue,
        };
        assert!(Signals::new(vec![one.clone(); 9]).is_none());
        let all = Signals::new(vec![one.clone(); 8]).unwrap();
        assert_eq!(all.find(&one.words), Some(&one));
        assert_eq!(all.find(&SignalWords::parse("Louder").unwrap()), None);
    }
}
