//! [`RepoPath`]: where something is inside a repository.
//!
//! Git names files from the top folder of a repository, with `/` on every system.
//! What a repository says is not to be trusted: a path that leads out of it must
//! never reach the code that opens or changes files.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use onyx_core::{AbsPath, EntryName};

use crate::os_bytes::{os_bytes, os_string};

/// The path of a file or folder below the top folder of its repository. It need
/// not exist, since it can be about another commit.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RepoPath(PathBuf);

/// The value does not name something inside a repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a path inside a repository")]
pub struct RepoPathError;

impl RepoPath {
    /// Parses a path as git writes it when lines end with NUL.
    ///
    /// # Errors
    ///
    /// Fails for an empty or absolute path, and for one with `.`, `..`, empty parts
    /// or parts that this system would read in another way.
    pub fn parse(path: impl AsRef<[u8]>) -> Result<Self, RepoPathError> {
        let mut parsed = PathBuf::new();
        for part in path.as_ref().split(|byte| *byte == b'/') {
            let part = os_string(part).ok_or(RepoPathError)?;
            // On Windows this also refuses `C:` and names with a backslash.
            let part = EntryName::parse(part).map_err(|_| RepoPathError)?;
            parsed.push(part.as_os_str());
        }
        Ok(Self(parsed))
    }

    /// The path of something in the folder of a repository. `None` if it is not in there.
    #[must_use]
    pub fn below(root: &AbsPath, path: &AbsPath) -> Option<Self> {
        let path = path.as_path().strip_prefix(root.as_path()).ok()?;
        (!path.as_os_str().is_empty()).then(|| Self(path.to_owned()))
    }

    /// The path in the way of the system, from the top folder. `None` for that itself.
    pub(crate) fn inside(path: &Path) -> Option<Self> {
        // Without a separator at the end, which joining nothing leaves there.
        let path: PathBuf = path.components().collect();
        (!path.as_os_str().is_empty()).then_some(Self(path))
    }

    /// Where this is on the disk.
    #[must_use]
    pub fn in_folder(&self, root: &AbsPath) -> AbsPath {
        let names = self.0.iter().filter_map(|name| EntryName::parse(name).ok());
        names.fold(root.clone(), |folder, name| folder.join(&name))
    }

    /// The path for git. Put it after `--`.
    #[must_use]
    pub fn as_path(&self) -> &Path {
        &self.0
    }

    /// The path for people, as [`EntryName::display`] shows each part of it.
    #[must_use]
    pub fn display(&self) -> String {
        let names = self.0.iter().filter_map(|name| EntryName::parse(name).ok());
        let names: Vec<_> = names.map(|name| name.display().to_string()).collect();
        names.join("/")
    }

    /// The folders that this is in, the uppermost first, and at last the path itself.
    pub(crate) fn way_down(&self) -> impl Iterator<Item = Self> {
        self.0.iter().scan(PathBuf::new(), |path, name| {
            path.push(name);
            Some(Self(path.clone()))
        })
    }

    /// Something in this folder. The name is one that the system has listed there.
    pub(crate) fn with(&self, name: &OsStr) -> Self {
        Self(self.0.join(name))
    }

    /// The path in the bytes of git, which has `/` on every system.
    pub(crate) fn with_slashes(&self) -> Vec<u8> {
        let parts = self.0.iter().map(os_bytes);
        parts.collect::<Vec<_>>().join(&b'/')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_that_lead_elsewhere_are_refused() {
        for path in [
            "",
            "/",
            "/etc",
            "a/",
            "a//b",
            ".",
            "a/./b",
            "..",
            "a/../../b",
            "a\0b",
        ] {
            assert_eq!(RepoPath::parse(path), Err(RepoPathError), "{path:?}");
        }
    }

    #[test]
    fn a_name_cannot_pose_as_another_one() {
        let path = RepoPath::parse("in/two\nlines/photo\u{202E}gpj.exe").unwrap();
        assert_eq!(path.display(), "in/two\u{FFFD}lines/photo\u{FFFD}gpj.exe");
    }

    #[cfg(windows)]
    #[test]
    fn paths_that_only_windows_understands_are_refused() {
        for path in ["C:", "C:/a", "a\\..\\b"] {
            assert_eq!(RepoPath::parse(path), Err(RepoPathError), "{path:?}");
        }
    }

    #[cfg(unix)]
    mod unix {
        use std::os::unix::ffi::OsStrExt as _;

        use proptest::prelude::*;

        use super::*;

        proptest! {
            #[test]
            fn a_path_keeps_its_bytes_and_stays_inside(
                bytes in prop::collection::vec(prop_oneof![Just(b'/'), Just(b'.'), any::<u8>()], 0..12)
            ) {
                let root = AbsPath::parse("/repo").unwrap();
                if let Ok(path) = RepoPath::parse(&bytes) {
                    prop_assert_eq!(path.as_path().as_os_str().as_bytes(), &bytes);
                    let place = path.in_folder(&root);
                    prop_assert!(place.is_below(&root));
                    prop_assert_eq!(RepoPath::below(&root, &place), Some(path.clone()));
                    prop_assert_eq!(place.as_path(), root.as_path().join(path.as_path()));
                }
            }
        }
    }
}
