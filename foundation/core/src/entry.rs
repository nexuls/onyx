//! [`Entry`]: one thing inside a folder, as it was when we last looked.
//!
//! An entry is a report, not a promise. The file may be gone by the time anyone
//! acts on it, so operations on files must handle that themselves.

use std::time::SystemTime;

use crate::{ByteSize, Category, EntryName, Permissions};

/// A file, folder, link or something rarer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Its name inside the folder.
    pub name: EntryName,
    /// What it is.
    pub kind: EntryKind,
    /// The family it belongs to, for its icon.
    pub category: Category,
    /// When its content last changed, if the system says.
    pub modified: Option<SystemTime>,
    /// Who may do what with it, if the system says. For a link, with what it leads to.
    pub permissions: Option<Permissions>,
    /// Whether the system hides it by default.
    pub hidden: bool,
}

/// What an entry is. Only files have a size: adding up a folder takes long and
/// is done on request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// An ordinary file.
    File {
        /// The length of its content.
        size: ByteSize,
    },
    /// A folder.
    Folder,
    /// A symbolic link.
    Link(LinkTarget),
    /// A socket, pipe or device.
    Special,
    /// We may see its name but nothing else.
    Unreadable,
}

/// Where a symbolic link leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    /// To a file.
    File {
        /// The length of that file.
        size: ByteSize,
    },
    /// To a folder.
    Folder,
    /// To a socket, pipe or device.
    Special,
    /// To nothing, or to something we may not look at.
    Broken,
}

impl EntryKind {
    /// Whether opening it shows a folder. True for links to folders.
    #[must_use]
    pub const fn opens_as_folder(self) -> bool {
        matches!(self, Self::Folder | Self::Link(LinkTarget::Folder))
    }

    /// The size, for those that have one.
    #[must_use]
    pub const fn size(self) -> Option<ByteSize> {
        match self {
            Self::File { size } | Self::Link(LinkTarget::File { size }) => Some(size),
            Self::Folder | Self::Link(_) | Self::Special | Self::Unreadable => None,
        }
    }
}
