//! [`Note`]: what the speaker wrote below a slide, short enough for one message.

use serde::{Deserialize, Serialize};

/// In bytes. A message has room for it, also when ends of lines take twice as much.
const LONGEST: usize = 20_000;

/// The text of a note. What is too long is cut off, since nobody reads that during a talk.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Note(String);

impl Note {
    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for Note {
    fn from(text: String) -> Self {
        let is_text = |it: &char| !it.is_control() || matches!(it, '\n' | '\t');
        let mut text: String = text.chars().filter(is_text).collect();
        text.truncate(text.floor_char_boundary(LONGEST));
        Self(text)
    }
}

impl From<Note> for String {
    fn from(note: Note) -> Self {
        note.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_note_is_cut_between_letters() {
        let note = Note::from(format!("a\u{7}\n{}", "ß".repeat(LONGEST)));
        assert_eq!(note.as_str().len(), LONGEST);
        assert!(note.as_str().starts_with("a\nß"));
    }
}
