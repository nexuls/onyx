//! [`weigh_folder`]: how much room each thing in a folder takes (USG-02).
//!
//! It looks at one folder only. Who wants all that is below decides what to enter, and can
//! share the work among threads. Links are not followed: they take hardly any room
//! themselves.

use std::fs;
use std::io::ErrorKind;
use std::ops::ControlFlow;
use std::time::SystemTime;

use onyx_core::{AbsPath, ByteSize, EntryName};

use crate::FolderError;
use crate::details::on_disk;
use crate::measure::{shared_identity, volume_of};

/// Something in a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weighed {
    /// What it is called.
    pub name: EntryName,
    /// What it is.
    pub kind: WeighedKind,
    /// The room it takes, without what is in it. Where the system does not tell that, it is
    /// the length of the content.
    pub size: ByteSize,
    /// When it was last changed.
    pub modified: Option<SystemTime>,
}

/// What something in a folder is, as far as it matters for its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeighedKind {
    /// It can be entered.
    Folder {
        /// The number of the volume that it is on.
        volume: u64,
    },
    /// A file, a link or something rarer.
    File {
        /// The same for all names of one file, if it has more than one.
        shared: Option<(u64, u64)>,
    },
    /// The system tells nothing about it.
    Unreadable,
}

/// Passes on everything in a folder. Ends early, without an error, when `each` breaks.
///
/// # Errors
///
/// Fails when the folder cannot be opened, or its list breaks off.
pub fn weigh_folder(
    folder: &AbsPath,
    mut each: impl FnMut(Weighed) -> ControlFlow<()>,
) -> Result<(), FolderError> {
    for found in fs::read_dir(folder.as_path())? {
        let found = found?;
        // The system never lists `.` or `..`, and other names always parse.
        let Ok(name) = EntryName::parse(found.file_name()) else {
            continue;
        };
        let weighed = match found.metadata() {
            Ok(metadata) => {
                let kind = if metadata.is_dir() {
                    WeighedKind::Folder {
                        volume: volume_of(&metadata),
                    }
                } else {
                    WeighedKind::File {
                        shared: shared_identity(&metadata),
                    }
                };
                let length = || match kind {
                    WeighedKind::File { .. } => ByteSize::new(metadata.len()),
                    WeighedKind::Folder { .. } | WeighedKind::Unreadable => ByteSize::default(),
                };
                Weighed {
                    name,
                    kind,
                    size: on_disk(&metadata).unwrap_or_else(length),
                    modified: metadata.modified().ok(),
                }
            }
            // Deleted since the list was made.
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(_) => Weighed {
                name,
                kind: WeighedKind::Unreadable,
                size: ByteSize::default(),
                modified: None,
            },
        };
        if each(weighed).is_break() {
            break;
        }
    }
    Ok(())
}

/// The number of the volume that a folder is on. The same for all where the system has no
/// such numbers.
///
/// # Errors
///
/// Fails when there is no such folder, or it cannot be looked at.
pub fn volume_id(folder: &AbsPath) -> Result<u64, FolderError> {
    let metadata = fs::metadata(folder.as_path())?;
    if metadata.is_dir() {
        Ok(volume_of(&metadata))
    } else {
        Err(FolderError::NotAFolder)
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn only_what_is_in_the_folder_itself_is_told() {
        let tree = Tree::new(&["a/b/c = 123", "a/d = 12"]);
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        let mut found = Vec::new();
        weigh_folder(&path("a"), |it| {
            found.push(it);
            ControlFlow::Continue(())
        })
        .unwrap();
        found.sort_by(|a, b| a.name.as_os_str().cmp(b.name.as_os_str()));
        let volume = volume_id(&path("a")).unwrap();
        let kinds: Vec<_> = found.iter().map(|it| it.kind).collect();
        let (folder, file) = (
            WeighedKind::Folder { volume },
            WeighedKind::File { shared: None },
        );
        assert_eq!(kinds, [folder, file]);
        assert!(found[1].size > ByteSize::default());
        let gone = weigh_folder(&path("gone"), |_| ControlFlow::Break(()));
        assert!(matches!(gone, Err(FolderError::Missing)));
        assert!(matches!(
            volume_id(&path("a/d")),
            Err(FolderError::NotAFolder)
        ));
    }
}
