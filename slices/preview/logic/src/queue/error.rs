//! [`PreviewError`]: why a file cannot be looked at, in words for the user.

use std::io;

use onyx_fs::ChangeError;

use crate::picture::Unreadable;

/// Why there is no picture, or no document.
#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    /// The file is gone, may not be read, or is a pipe or a device.
    #[error(transparent)]
    NotOpened(#[from] ChangeError),
    /// The system does not let us start a helper. The file may be fine.
    #[error("files cannot be read safely now: {0}")]
    NoHelper(#[source] io::Error),
    /// The file is on another computer, and those are left out.
    #[error("the file is on another computer")]
    FarAway,
    /// The picture could not be brought here.
    #[error("the picture did not come: {0}")]
    NotFetched(#[source] io::Error),
    /// Only `LibreOffice` can make pages of it, and that is not installed.
    #[error("LibreOffice is needed for this file, and is not installed")]
    NoOffice,
    /// The system does not let `LibreOffice` work. The file may be fine.
    #[error("LibreOffice could not be used: {0}")]
    NotConverted(#[source] io::Error),
    /// `LibreOffice` made nothing of it, and does not say why.
    #[error("LibreOffice could not read the file. It may be damaged, or need a password")]
    Refused,
    /// The file is to blame.
    #[error(transparent)]
    Unreadable(#[from] Unreadable),
}
