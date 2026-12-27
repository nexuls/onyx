//! Type-to-find: letters typed into the list jump to a name (BRW-09).

use std::time::{Duration, Instant};

use gpui_kit::Keystroke;

/// After this pause a letter starts a new search.
const PAUSE: Duration = Duration::from_secs(1);

/// The letters typed so far.
#[derive(Debug, Default)]
pub(crate) struct Typing {
    text: String,
    last: Option<Instant>,
}

/// What to look for, and where.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Find<'a> {
    /// A longer text: the current row may still match.
    Here(&'a str),
    /// The first letter, or the same one again: go on to the next match.
    Next(&'a str),
}

impl Typing {
    /// Whether the next key would add to what was typed.
    pub(crate) fn goes_on(&self, now: Instant) -> bool {
        self.last
            .is_some_and(|last| now.duration_since(last) <= PAUSE)
    }

    /// Takes in a key. Returns `None` for keys that are not text.
    pub(crate) fn press(&mut self, key: &Keystroke, now: Instant) -> Option<Find<'_>> {
        let held = key.modifiers;
        if held.control || held.alt || held.platform || held.function {
            return None;
        }
        let typed = key.key_char.as_deref()?;
        let paused = !self.goes_on(now);
        if typed.is_empty()
            || typed.chars().any(char::is_control)
            // A space begins no search, since it shows the preview.
            || (paused && typed == " ")
        {
            return None;
        }
        if paused {
            self.text.clear();
        }
        self.last = Some(now);
        // "aaa" walks through everything that starts with "a".
        if self.text.is_empty() || self.text == typed {
            typed.clone_into(&mut self.text);
            return Some(Find::Next(&self.text));
        }
        self.text.push_str(typed);
        Some(Find::Here(&self.text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Keystroke {
        Keystroke {
            key_char: Some(text.into()),
            ..Keystroke::default()
        }
    }

    #[test]
    fn letters_add_up_until_a_pause() {
        let mut typing = Typing::default();
        let start = Instant::now();
        assert_eq!(typing.press(&key("d"), start), Some(Find::Next("d")));
        assert_eq!(typing.press(&key("o"), start), Some(Find::Here("do")));
        assert_eq!(typing.press(&key(" "), start), Some(Find::Here("do ")));
        let later = start + PAUSE * 2;
        assert_eq!(typing.press(&key(" "), later), None);
        assert_eq!(typing.press(&key("x"), later), Some(Find::Next("x")));
        assert_eq!(typing.press(&key("x"), later), Some(Find::Next("x")));
    }

    #[test]
    fn shortcuts_are_not_text() {
        let mut shortcut = key("c");
        shortcut.modifiers.control = true;
        assert_eq!(Typing::default().press(&shortcut, Instant::now()), None);
        assert_eq!(Typing::default().press(&key("\u{8}"), Instant::now()), None);
    }
}
