//! [`AbsPath`]: an absolute path with no `.` or `..` in it.
//!
//! Relative paths depend on the working directory, and `..` hides where a path
//! really leads. Both are dangerous when deleting or moving files, so they are
//! resolved here, once, and cannot appear in the rest of the program.
//!
//! `..` is resolved from the text alone, as shells do for `cd`. For a path that
//! goes through a symlink this can differ from what the kernel would do, so
//! show the parsed path to the user before acting on typed input.
//!
//! An `AbsPath` says nothing about whether the file exists. That can change at
//! any moment, and no type can promise it.

use std::path::{Component, Path, PathBuf};

use crate::EntryName;

/// An absolute, lexically resolved path. It may not exist.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AbsPath(PathBuf);

/// Why a path was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AbsPathError {
    /// The path depends on the working directory.
    #[error("the path is not absolute")]
    NotAbsolute,
    /// No operating system accepts NUL in a path.
    #[error("the path contains a NUL character")]
    ContainsNul,
}

impl AbsPath {
    /// Parses an absolute path, resolving `.` and `..`.
    ///
    /// `..` at the root stays at the root, as it does on every system.
    ///
    /// # Errors
    ///
    /// Fails when the path is relative or contains NUL.
    pub fn parse(path: impl AsRef<Path>) -> Result<Self, AbsPathError> {
        let path = path.as_ref();
        if !path.is_absolute() {
            return Err(AbsPathError::NotAbsolute);
        }
        if path.as_os_str().as_encoded_bytes().contains(&0) {
            return Err(AbsPathError::ContainsNul);
        }

        let mut resolved = PathBuf::new();
        for component in path.components() {
            match component {
                Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                    resolved.push(component);
                }
                Component::CurDir => {}
                // `pop` does nothing at the root, which is what we want.
                Component::ParentDir => {
                    resolved.pop();
                }
            }
        }
        Ok(Self(resolved))
    }

    /// The path of an entry directly inside this folder.
    #[must_use]
    pub fn join(&self, name: &EntryName) -> Self {
        // An `EntryName` is a single ordinary component, so this cannot
        // introduce `..` or replace the whole path.
        Self(self.0.join(name.as_os_str()))
    }

    /// The containing folder, or `None` at a root.
    #[must_use]
    pub fn parent(&self) -> Option<Self> {
        self.0.parent().map(|parent| Self(parent.to_path_buf()))
    }

    /// The last component, or `None` at a root.
    #[must_use]
    pub fn name(&self) -> Option<EntryName> {
        self.0
            .file_name()
            .and_then(|name| EntryName::parse(name).ok())
    }

    /// Whether this is inside a folder, at any depth. A folder is not inside itself.
    #[must_use]
    pub fn is_below(&self, folder: &Self) -> bool {
        self != folder && self.0.starts_with(&folder.0)
    }

    /// Where this lies after `from` became `to`. `None` if it did not move along.
    #[must_use]
    pub fn moved_along(&self, from: &Self, to: &Self) -> Option<Self> {
        if self == from {
            return Some(to.clone());
        }
        let rest = self.0.strip_prefix(&from.0).ok()?;
        Some(Self(to.0.join(rest)))
    }

    /// The path for passing to the operating system.
    #[must_use]
    pub fn as_path(&self) -> &Path {
        &self.0
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn parsed(text: &str) -> PathBuf {
        AbsPath::parse(text).unwrap().0
    }

    #[test]
    fn dots_and_extra_separators_are_resolved() {
        assert_eq!(parsed("/home/./me//docs/"), Path::new("/home/me/docs"));
        assert_eq!(parsed("/home/me/../you"), Path::new("/home/you"));
    }

    #[test]
    fn going_above_the_root_stays_at_the_root() {
        assert_eq!(parsed("/../../etc"), Path::new("/etc"));
    }

    #[test]
    fn relative_and_empty_paths_are_refused() {
        for text in ["", "docs", "./docs", "../docs", "~"] {
            assert_eq!(
                AbsPath::parse(text),
                Err(AbsPathError::NotAbsolute),
                "{text:?}"
            );
        }
    }

    #[test]
    fn nul_is_refused() {
        assert_eq!(AbsPath::parse("/a\0b"), Err(AbsPathError::ContainsNul));
    }

    #[test]
    fn the_root_has_no_parent_and_no_name() {
        let root = AbsPath::parse("/").unwrap();
        assert_eq!(root.parent(), None);
        assert_eq!(root.name(), None);
    }

    #[test]
    fn what_is_in_a_folder_moves_along_with_it() {
        let path = |text| AbsPath::parse(text).unwrap();
        let (from, to) = (path("/a/b"), path("/c"));
        for (before, after) in [
            ("/a/b", Some("/c")),
            ("/a/b/d/e", Some("/c/d/e")),
            ("/a/bc", None),
            ("/a", None),
        ] {
            let moved = path(before).moved_along(&from, &to);
            assert_eq!(moved, after.map(path), "{before}");
        }
        assert!(path("/a/b").is_below(&path("/a")) && !from.is_below(&from));
    }

    proptest! {
        #[test]
        fn parsing_twice_changes_nothing(text in "/[a-c./]{0,24}") {
            let once = AbsPath::parse(&text).unwrap();
            prop_assert_eq!(AbsPath::parse(once.as_path()).unwrap(), once);
        }

        #[test]
        fn a_joined_path_splits_back(folder in "/[a-c/]{0,12}", name in "[a-c]{1,8}") {
            let folder = AbsPath::parse(&folder).unwrap();
            let name = EntryName::parse(&name).unwrap();
            let child = folder.join(&name);
            prop_assert_eq!(child.parent(), Some(folder));
            prop_assert_eq!(child.name(), Some(name));
        }
    }
}
