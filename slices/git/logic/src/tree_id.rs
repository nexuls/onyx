//! [`TreeId`]: the id of a state of all files, which may belong to no commit.
//!
//! A type of its own, since one can only be compared, and never be checked out or shown.

use crate::{CommitId, CommitIdError};

/// The id of a tree, in full.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeId(CommitId);

impl TreeId {
    /// Parses the id as git writes it. It looks like that of a commit.
    ///
    /// # Errors
    ///
    /// Fails for everything but a complete id.
    pub fn parse(text: impl AsRef<[u8]>) -> Result<Self, CommitIdError> {
        CommitId::parse(text).map(Self)
    }

    /// All digits, for git.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}
