//! [`Stamp`]: tells whether a file is still the one that was seen before.

use std::fs::{self, Metadata};
use std::path::Path;
use std::time::SystemTime;

use onyx_core::AbsPath;

use super::ChangeError;

/// What a file looked like at some moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    identity: Identity,
    folder: bool,
    size: u64,
    modified: Option<SystemTime>,
}

impl Stamp {
    /// Looks at a path. A link is looked at itself, not what it leads to.
    ///
    /// # Errors
    ///
    /// Fails when nothing is there, or it may not be looked at.
    pub fn of(path: &AbsPath) -> Result<Self, ChangeError> {
        let metadata = fs::symlink_metadata(path.as_path())?;
        Ok(Self::new(path.as_path(), &metadata))
    }

    pub(super) fn new(path: &Path, metadata: &Metadata) -> Self {
        Self {
            identity: Identity::of(path, metadata),
            folder: metadata.is_dir(),
            size: metadata.len(),
            modified: metadata.modified().ok(),
        }
    }

    /// Whether it is a folder, and not a link to one.
    #[must_use]
    pub const fn is_folder(&self) -> bool {
        self.folder
    }

    /// The length of a file.
    #[must_use]
    pub const fn size(&self) -> u64 {
        self.size
    }

    /// When the content last changed.
    #[must_use]
    pub const fn modified(&self) -> Option<SystemTime> {
        self.modified
    }

    /// Whether nothing happened to it since the other stamp. Folders change with
    /// every file in them, so for those it only means that it is the same one.
    #[must_use]
    pub fn is_unchanged(&self, earlier: &Self) -> bool {
        self.identity == earlier.identity
            && self.folder == earlier.folder
            && (self.folder || (self.size == earlier.size && self.modified == earlier.modified))
    }
}

/// Finds a file again under any path that leads to it. The text of a path is not
/// enough, because links and mounts give one folder several.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(unix)]
struct Identity {
    volume: u64,
    number: u64,
}

#[cfg(unix)]
impl Identity {
    fn of(_: &Path, metadata: &Metadata) -> Self {
        use std::os::unix::fs::MetadataExt as _;
        Self {
            volume: metadata.dev(),
            number: metadata.ino(),
        }
    }
}

/// The path without links, since the standard library hides the number that
/// Windows gives each file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(not(unix))]
struct Identity(std::path::PathBuf);

#[cfg(not(unix))]
impl Identity {
    fn of(path: &Path, _: &Metadata) -> Self {
        Self(path.canonicalize().unwrap_or_else(|_| path.to_path_buf()))
    }
}

/// The volume something lies on. A link is looked at itself.
#[cfg(all(unix, not(target_vendor = "apple")))]
pub(crate) fn volume_of(path: &Path) -> Result<u64, ChangeError> {
    use std::os::unix::fs::MetadataExt as _;
    Ok(fs::symlink_metadata(path)?.dev())
}

/// Whether a path is a folder or lies somewhere in it. Follows links, because
/// what counts is where a file would really end up.
///
/// # Errors
///
/// Fails when one of the two cannot be looked at.
pub fn is_inside(path: &AbsPath, folder: &AbsPath) -> Result<bool, ChangeError> {
    let resolve = |path: &AbsPath| path.as_path().canonicalize();
    let (path, folder) = (resolve(path)?, resolve(folder)?);
    let wanted = Identity::of(&folder, &fs::metadata(&folder)?);
    for around in path.ancestors() {
        if Identity::of(around, &fs::metadata(around)?) == wanted {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn a_file_that_was_written_to_is_noticed() {
        let tree = Tree::new(&["a = 1", "folder/"]);
        let file = AbsPath::parse(tree.at("a")).unwrap();
        let folder = AbsPath::parse(tree.at("folder")).unwrap();
        let (before, folder_before) = (Stamp::of(&file).unwrap(), Stamp::of(&folder).unwrap());
        assert!(Stamp::of(&file).unwrap().is_unchanged(&before));
        tree.write("a", "22");
        tree.write("folder/new", "");
        assert!(!Stamp::of(&file).unwrap().is_unchanged(&before));
        assert!(Stamp::of(&folder).unwrap().is_unchanged(&folder_before));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_does_not_hide_that_a_folder_is_inside() {
        let tree = Tree::new(&["a/b/", "ab/"]);
        tree.link("link", "a/b");
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        assert!(is_inside(&path("link"), &path("a")).unwrap());
        assert!(is_inside(&path("a"), &path("a")).unwrap());
        assert!(!is_inside(&path("ab"), &path("a")).unwrap());
        assert!(!is_inside(&path("a"), &path("link")).unwrap());
    }
}
