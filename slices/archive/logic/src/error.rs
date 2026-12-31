//! Why an archive cannot be read.

use std::io;

use onyx_fs::ChangeError;
use onyx_platform::confined::AskError;
use serde::{Deserialize, Serialize};

/// What is wrong with an archive, as the helper sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
pub enum Trouble {
    /// It is no archive, or of a kind that Onyx cannot read.
    #[error("it is no archive that Onyx can read")]
    Unknown,
    /// It is damaged, or not all of it is there.
    #[error("the archive is damaged")]
    Broken,
    /// Nothing can be unpacked without the password, or not even the names be read.
    #[error("the archive is protected with a password")]
    Locked,
    /// The password does not fit.
    #[error("the password is wrong")]
    WrongPassword,
    /// It was packed in a way that Onyx does not know.
    #[error("the archive was packed in a way that Onyx does not know")]
    Unsupported,
    /// It is one of several files that belong together.
    #[error("the archive is only one part of several, which Onyx cannot put together")]
    InParts,
    /// It needs more memory than a helper may have, or has too many entries.
    #[error("the archive needs too much memory")]
    TooLarge,
}

/// Why reading an archive ended before its end.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// The file is gone, may not be read, or is a pipe or a device.
    #[error("the archive could not be opened: {0}")]
    NotOpened(#[from] ChangeError),
    /// The system does not let us start a helper. The archive may be fine.
    #[error("archives cannot be read safely now: {0}")]
    NoHelper(#[source] io::Error),
    /// Something is wrong with the archive.
    #[error(transparent)]
    Archive(#[from] Trouble),
    /// The archive broke the helper, or made it say what makes no sense.
    #[error("the archive could not be understood")]
    Harmful,
    /// Nothing came for a long time.
    #[error("reading the archive took too long")]
    TooSlow,
    /// Nobody wants to know any more.
    #[error("reading the archive was stopped")]
    Stopped,
}

impl From<AskError> for ReadError {
    fn from(error: AskError) -> Self {
        match error {
            AskError::NotStarted(error) => Self::NoHelper(error),
            AskError::Died => Self::Harmful,
            AskError::Late => Self::TooSlow,
            AskError::GivenUp => Self::Stopped,
        }
    }
}
