//! [`Message`]: why somebody made a commit.

/// The message of a commit. It is never empty, since git would refuse that.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message(String);

impl Message {
    /// Takes what the user typed. `None` if there is nothing in it.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        // Git ends a message at such a character.
        let text = text.replace('\0', "");
        let text = text.trim();
        (!text.is_empty()).then(|| Self(text.to_owned()))
    }

    /// The text for git.
    pub(super) fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_says_something() {
        for nothing in ["", " \n\t", "\0"] {
            assert_eq!(Message::parse(nothing), None);
        }
        let message = Message::parse("\n Why\n\n# not a comment\n").unwrap();
        assert_eq!(message.as_bytes(), b"Why\n\n# not a comment");
    }
}
