//! [`CommitId`]: the full id of a commit.
//!
//! Ids go into the arguments of git, where text such as `--output=file` would be an
//! option. Only the digits of a complete id are accepted, so an id can never be
//! anything else, wherever it was kept in the meantime.

use std::fmt;

/// The id of a commit, in full. The commit may no longer exist.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommitId(String);

/// The value was not a complete id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not the full id of a commit")]
pub struct CommitIdError;

/// Digits of a SHA-1 and of a SHA-256. A repository uses one of them.
const LENGTHS: [usize; 2] = [40, 64];

/// So many digits are shown to people.
const SHORT: usize = 7;

impl CommitId {
    /// Parses the id as git writes it, in lower case.
    ///
    /// # Errors
    ///
    /// Fails for shortened ids, names of branches and everything else.
    pub fn parse(text: impl AsRef<[u8]>) -> Result<Self, CommitIdError> {
        let text = text.as_ref();
        let is_digit = |byte: &u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        if !LENGTHS.contains(&text.len()) || !text.iter().all(is_digit) {
            return Err(CommitIdError);
        }
        Ok(Self(text.iter().copied().map(char::from).collect()))
    }

    /// All digits, for git and for files of ours.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The first digits, for the screen. Two commits can share them.
    #[must_use]
    pub fn short(&self) -> &str {
        &self.0[..SHORT]
    }
}

impl fmt::Debug for CommitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CommitId({})", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_ids_are_accepted() {
        for length in LENGTHS {
            let text = "0a1b2c3d".repeat(length / 8);
            let id = CommitId::parse(&text).unwrap();
            assert_eq!(id.as_str(), text);
            assert_eq!(id.short(), "0a1b2c3");
        }
    }

    #[test]
    fn everything_else_is_refused() {
        let options = format!("--{}", "a".repeat(38));
        let upper = "A".repeat(40);
        let line = format!("{}\n", "a".repeat(40));
        let wide = "é".repeat(20);
        for text in ["", "HEAD", "0a1b2c3", &options, &upper, &line, &wide] {
            assert_eq!(CommitId::parse(text), Err(CommitIdError), "{text:?}");
        }
    }
}
