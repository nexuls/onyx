//! [`GitError`]: why git gave no answer.

use std::io;

/// Why a question to git was not answered.
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    /// The program could not be started.
    #[error("git could not be started")]
    Start(#[source] io::Error),
    /// What it wrote could not be read.
    #[error("the answer of git could not be read")]
    Answer(#[source] io::Error),
    /// The job was cancelled.
    #[error("cancelled")]
    Cancelled,
    /// Git ended with a failure.
    #[error("git failed: {words}")]
    Failed {
        /// Its explanation, in the language of the user.
        words: String,
    },
    /// It is not certain that the repository is kept from running programs, so
    /// nothing was read.
    #[error("git did not take the settings that make reading safe")]
    Unprotected,
}
