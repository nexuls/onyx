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
pub struct Tree {
    /// As others name it: git and the system answer with the real path, while the folder for
    /// temporary files may be given through a link, or on Windows in its short form.
    path: PathBuf,
    /// Removes it at the end.
    #[allow(dead_code, reason = "kept until the end of the test")]
    folder: tempfile::TempDir,
}

impl Tree {
    /// Creates a tree from one line per entry: `docs/` is a folder, `a.txt` an
    /// empty file, `a.txt = hello` a file with content.
    #[must_use]
    pub fn new(lines: &[&str]) -> Self {
        let tree = Self::of(tempfile::tempdir().expect("a temporary folder"));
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

    fn of(folder: tempfile::TempDir) -> Self {
        let real = folder.path().canonicalize();
        let real = real.expect("the folder was just made");
        // Windows puts this before real paths, but people and programs do not.
        let plain = real.to_str().and_then(|real| real.strip_prefix(r"\\?\"));
        let path = plain.map_or_else(|| real.clone(), PathBuf::from);
        Self { path, folder }
    }

    /// An empty folder on another volume than the others, where the system has
    /// one that everybody may use.
    #[must_use]
    pub fn on_another_volume() -> Option<Self> {
        let other = Self::of(tempfile::tempdir_in("/dev/shm").ok()?);
        let usual = Self::new(&["file"]);
        // Linking works only within a volume.
        let linked = fs::hard_link(usual.at("file"), other.at("link"));
        if linked.is_ok() {
            return None;
        }
        Some(other)
    }

    /// Everything inside, sorted, as `a/b = content`, `folder/` or `link -> to`.
    /// What goes away in the meantime may be missing, since tests look while Onyx works.
    #[must_use]
    pub fn list(&self) -> Vec<String> {
        fn walk(folder: &std::path::Path, before: &str, found: &mut Vec<String>) {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let name = format!("{before}{}", entry.file_name().to_string_lossy());
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_symlink() {
                    let Ok(to) = fs::read_link(entry.path()) else {
                        continue;
                    };
                    found.push(format!("{name} -> {}", to.display()));
                } else if kind.is_dir() {
                    found.push(format!("{name}/"));
                    walk(&entry.path(), &format!("{name}/"), found);
                } else {
                    let content = fs::read(entry.path()).unwrap_or_default();
                    found.push(format!("{name} = {}", String::from_utf8_lossy(&content)));
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.path, "", &mut found);
        found.sort();
        found
    }

    /// The folder itself.
    #[must_use]
    pub fn path(&self) -> AbsPath {
        AbsPath::parse(&self.path).expect("temporary folders are absolute")
    }

    /// The path of something inside, which need not exist.
    #[must_use]
    pub fn at(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    /// Creates or replaces a file, and the folders it needs.
    pub fn write(&self, name: &str, content: &str) {
        self.write_bytes(name, content.as_bytes());
    }

    /// The same with something that is no text.
    pub fn write_bytes(&self, name: &str, content: &[u8]) {
        let path = self.at(name);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).expect("the folder of a new file");
        }
        fs::write(path, content).expect("a new file");
    }

    /// Hides something whose name begins with a dot. Only Windows needs more than the name.
    pub fn hide(&self, name: &str) {
        assert!(name.starts_with('.'), "hidden by its name elsewhere");
        if cfg!(windows) {
            let mut command = std::process::Command::new("attrib");
            let hidden = command.arg("+h").arg(self.at(name)).status();
            assert!(hidden.is_ok_and(|status| status.success()), "a hidden file");
        }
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
