//! [`ChangeError`]: why a file was not changed.

use std::io::{self, ErrorKind};

/// Why a file could not be changed. Whatever was there before is intact.
#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    /// Something with this name is already there.
    #[error("there is already something with this name")]
    Exists,
    /// It was deleted or moved in the meantime.
    #[error("it is no longer there")]
    Missing,
    /// The user may not do this.
    #[error("permission was denied")]
    Denied,
    /// No room is left.
    #[error("the drive is full")]
    Full,
    /// Nothing can be written there.
    #[error("the drive is read-only")]
    ReadOnly,
    /// It would have to be copied, because it lies on another drive.
    #[error("it lies on another drive")]
    OtherVolume,
    /// A program wrote to the file while it was read.
    #[error("it changed in the meantime")]
    Changed,
    /// Sockets, pipes and devices have no content to copy.
    #[error("it is not an ordinary file")]
    Special,
    /// The drive has no trash, or the user may not use it.
    #[error("there is no trash that could take it")]
    NoTrash,
    /// The drive cannot store links.
    #[error("the drive cannot store links")]
    NoLinks,
    /// Links have no permissions of their own.
    #[error("a link has no permissions of its own")]
    Link,
    /// The system said yes and did nothing, or only a part of it.
    #[error("the drive did not accept these permissions")]
    Ignored,
    /// Only the owner may do this, or an administrator.
    #[error("only its owner or an administrator may do this")]
    NotOwner,
    /// The owner may not do this, only an administrator.
    #[error("only an administrator may do this")]
    NotAdministrator,
    /// The work was stopped from outside.
    #[error("it was cancelled")]
    Stopped,
    /// Anything else the system says.
    #[error("{0}")]
    Io(#[source] io::Error),
}

impl From<io::Error> for ChangeError {
    #[allow(
        clippy::wildcard_enum_match_arm,
        reason = "the rest is told in the words of the system"
    )]
    fn from(error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::AlreadyExists | ErrorKind::DirectoryNotEmpty => Self::Exists,
            ErrorKind::NotFound => Self::Missing,
            ErrorKind::PermissionDenied => Self::Denied,
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::Full,
            ErrorKind::ReadOnlyFilesystem => Self::ReadOnly,
            ErrorKind::CrossesDevices => Self::OtherVolume,
            _ => Self::Io(error),
        }
    }
}

#[cfg(unix)]
impl From<rustix::io::Errno> for ChangeError {
    fn from(error: rustix::io::Errno) -> Self {
        io::Error::from(error).into()
    }
}
