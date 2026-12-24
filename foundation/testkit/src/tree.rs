//! [`Tree`]: a small folder on disk that disappears after the test.

#![allow(
    clippy::disallowed_methods,
    clippy::missing_panics_doc,
    clippy::expect_used,
    reason = "a fixture writes only below its temporary folder, and fails loudly"
)]

use std::fs;
use std::path::PathBuf;

use onyx_core::AbsPath;

/// A temporary folder with files in it.
#[derive(Debug)]
pub struct Tree(tempfile::TempDir);

impl Tree {
    /// Creates a tree from one line per entry: `docs/` is a folder, `a.txt` an
    /// empty file, `a.txt = hello` a file with content.
    #[must_use]
    pub fn new(lines: &[&str]) -> Self {
        let tree = Self(tempfile::tempdir().expect("a temporary folder"));
        for line in lines {
            if let Some(folder) = line.strip_suffix('/') {
                fs::create_dir_all(tree.at(folder)).expect("a new folder");
            } else {
                let (name, content) = line.split_once(" = ").unwrap_or((line, ""));
                tree.write(name, content);
            }
        }
        tree
    }

    /// The folder itself.
    #[must_use]
    pub fn path(&self) -> AbsPath {
        AbsPath::parse(self.0.path()).expect("temporary folders are absolute")
    }

    /// The path of something inside, which need not exist.
    #[must_use]
    pub fn at(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// Creates or replaces a file, and the folders it needs.
    pub fn write(&self, name: &str, content: &str) {
        let path = self.at(name);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).expect("the folder of a new file");
        }
        fs::write(path, content).expect("a new file");
    }

    /// Renames something.
    pub fn rename(&self, from: &str, to: &str) {
        fs::rename(self.at(from), self.at(to)).expect("a renamed entry");
    }

    /// Removes a file, or a folder with its content.
    pub fn remove(&self, name: &str) {
        let path = self.at(name);
        if path.is_dir() {
            fs::remove_dir_all(path).expect("a removed folder");
        } else {
            fs::remove_file(path).expect("a removed file");
        }
    }

    /// Creates a symbolic link. The target is used as written.
    #[cfg(unix)]
    pub fn link(&self, name: &str, target: &str) {
        std::os::unix::fs::symlink(target, self.at(name)).expect("a new link");
    }

    /// Sets the permission bits.
    #[cfg(unix)]
    pub fn chmod(&self, name: &str, mode: u32) {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(self.at(name), fs::Permissions::from_mode(mode))
            .expect("changed permissions");
    }
}
