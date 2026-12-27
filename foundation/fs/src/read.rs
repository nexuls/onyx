//! Reads what is in a folder.
//!
//! Entries are handed over as they arrive, so a large folder shows its first
//! files at once. One entry that cannot be read is reported as such and does
//! not hide the others.

use std::fs::{self, DirEntry, FileType, Metadata};
use std::io::{self, ErrorKind};
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;

use onyx_core::{
    AbsPath, ByteSize, Category, Entry, EntryKind, EntryName, LinkTarget, Permissions,
};

use crate::category::category_by_name;

/// Why a folder could not be listed.
#[derive(Clone, Debug, thiserror::Error)]
pub enum FolderError {
    /// Nothing exists at this path.
    #[error("the folder does not exist")]
    Missing,
    /// Something else is at this path.
    #[error("this is not a folder")]
    NotAFolder,
    /// The user may not look inside.
    #[error("permission to open the folder was denied")]
    Denied,
    /// The system failed in another way, for example on a broken disk.
    #[error("the folder could not be read: {0}")]
    Io(#[source] Arc<io::Error>),
}

impl From<io::Error> for FolderError {
    fn from(error: io::Error) -> Self {
        let kind = error.kind();
        if kind == ErrorKind::NotFound {
            Self::Missing
        } else if kind == ErrorKind::NotADirectory {
            Self::NotAFolder
        } else if kind == ErrorKind::PermissionDenied {
            Self::Denied
        } else {
            Self::Io(Arc::new(error))
        }
    }
}

/// Reads a folder, passing on each entry in the order the disk gives them.
/// Reading stops early, without an error, when `each` returns `Break`.
///
/// # Errors
///
/// Fails when the folder cannot be opened or its list breaks off.
pub fn read_folder(
    folder: &AbsPath,
    mut each: impl FnMut(Entry) -> ControlFlow<()>,
) -> Result<(), FolderError> {
    for found in fs::read_dir(folder.as_path())? {
        let found = found?;
        // The system never lists `.` or `..`, and other names always parse.
        let Ok(name) = EntryName::parse(found.file_name()) else {
            continue;
        };
        let entry = match found.metadata() {
            Ok(metadata) => describe(&found.path(), name, &metadata),
            // Deleted since the list was made.
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(_) => unreadable(name, found.file_type().ok()),
        };
        if each(entry).is_break() {
            break;
        }
    }
    Ok(())
}

/// Looks at one entry of a folder again. Returns `None` when it is gone.
#[must_use]
pub fn read_entry(folder: &AbsPath, name: &EntryName) -> Option<Entry> {
    look_at(folder.join(name).as_path(), name.clone())
}

/// Describes what is at a path as an entry with another name.
pub(crate) fn look_at(path: &Path, name: EntryName) -> Option<Entry> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Some(describe(path, name, &metadata)),
        // Without its folder the entry is gone too.
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            None
        }
        Err(_) => Some(unreadable(name, None)),
    }
}

fn describe(path: &Path, name: EntryName, metadata: &Metadata) -> Entry {
    let size = ByteSize::new(metadata.len());
    let mut permissions = permissions_of(metadata);
    let kind = if metadata.is_symlink() {
        let target = fs::metadata(path).ok();
        // Those of the link itself mean nothing.
        permissions = target.as_ref().and_then(permissions_of);
        EntryKind::Link(match target {
            Some(target) if target.is_dir() => LinkTarget::Folder,
            Some(target) if target.is_file() => LinkTarget::File {
                size: ByteSize::new(target.len()),
            },
            Some(_) => LinkTarget::Special,
            None => LinkTarget::Broken,
        })
    } else if metadata.is_dir() {
        EntryKind::Folder
    } else if metadata.is_file() {
        EntryKind::File { size }
    } else {
        EntryKind::Special
    };
    Entry {
        category: category_of(kind, &name),
        hidden: is_hidden(&name, metadata),
        modified: metadata.modified().ok(),
        permissions,
        kind,
        name,
    }
}

/// Usual in a folder that may be listed but not entered. The list itself still
/// tells folders from files on most systems.
fn unreadable(name: EntryName, file_type: Option<FileType>) -> Entry {
    let kind = match file_type {
        Some(file_type) if file_type.is_dir() => EntryKind::Folder,
        _ => EntryKind::Unreadable,
    };
    Entry {
        category: category_of(kind, &name),
        hidden: starts_with_dot(&name),
        modified: None,
        permissions: None,
        kind,
        name,
    }
}

#[cfg(unix)]
#[allow(clippy::unnecessary_wraps, reason = "other systems have none")]
fn permissions_of(metadata: &Metadata) -> Option<Permissions> {
    use std::os::unix::fs::MetadataExt as _;
    Some(Permissions::from_mode(metadata.mode()))
}

/// Windows has lists of who may do what, which do not fit in a few letters.
#[cfg(not(unix))]
const fn permissions_of(_: &Metadata) -> Option<Permissions> {
    None
}

fn category_of(kind: EntryKind, name: &EntryName) -> Category {
    if kind.opens_as_folder() {
        Category::Folder
    } else {
        category_by_name(name)
    }
}

fn starts_with_dot(name: &EntryName) -> bool {
    name.as_os_str().as_encoded_bytes().starts_with(b".")
}

/// Whether something just found in a folder is hidden. Asks the disk only where the
/// name does not tell.
#[cfg(not(windows))]
pub(crate) fn is_found_hidden(name: &EntryName, _: &DirEntry) -> bool {
    starts_with_dot(name)
}

#[cfg(windows)]
pub(crate) fn is_found_hidden(name: &EntryName, found: &DirEntry) -> bool {
    // Comes with the list on Windows.
    found
        .metadata()
        .is_ok_and(|metadata| is_hidden(name, &metadata))
}

#[cfg(not(windows))]
fn is_hidden(name: &EntryName, _: &Metadata) -> bool {
    starts_with_dot(name)
}

#[cfg(windows)]
fn is_hidden(_: &EntryName, metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
}

#[cfg(test)]
mod tests;
