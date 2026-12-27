//! Files that belong to Onyx itself, such as settings.
//!
//! This is the one place where a file is replaced without asking, so it must
//! never be used for the user's files.
//!
//! A new version is written beside the old one and renamed over it. A crash or a
//! full disk therefore leaves either the old file or the new one, never half of
//! one.

#![allow(
    clippy::disallowed_methods,
    reason = "this module is the safe way to do this"
)]

use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use onyx_core::AbsPath;

/// Replaces the content of a file that Onyx owns, creating it and its folder
/// when needed.
///
/// A symbolic link stays a link, and the file it points to is replaced. People
/// who keep their settings in a dotfiles repository rely on that.
///
/// # Errors
///
/// Returns the error of the operating system. The old content is then intact.
pub fn save(file: &AbsPath, content: &[u8]) -> io::Result<()> {
    let target = match file.as_path().canonicalize() {
        Ok(target) => target,
        Err(error) if error.kind() == ErrorKind::NotFound => file.as_path().to_path_buf(),
        Err(error) => return Err(error),
    };
    let folder = target.parent().ok_or(ErrorKind::InvalidInput)?;
    std::fs::create_dir_all(folder)?;

    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    new.write_all(content)?;
    // Without this a power cut could leave the new name on empty content.
    new.as_file().sync_all()?;
    new.persist(&target)?;
    Ok(())
}

/// Replaces a file that can be made again at any time, such as a thumbnail. Others cannot
/// look into the folders that this creates.
///
/// Unlike [`save`] it does not wait for the drive, which would take longer than making
/// the file. After a power cut the file may be broken, so readers must cope with that.
///
/// # Errors
///
/// Returns the error of the operating system.
pub fn save_cached(file: &AbsPath, content: &[u8]) -> io::Result<()> {
    let folder = file.as_path().parent().ok_or(ErrorKind::InvalidInput)?;
    let mut create = std::fs::DirBuilder::new();
    create.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut create, 0o700);
    create.create(folder)?;
    // Only for the user as well, which is how temporary files are made.
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    new.write_all(content)?;
    new.persist(file.as_path())?;
    Ok(())
}

/// Keeps a copy of a file under a new name before it gets replaced, and returns
/// that name. Used for files that Onyx could not understand.
///
/// # Errors
///
/// Returns the error of the operating system. The file itself is never changed.
pub fn keep_copy(file: &AbsPath) -> io::Result<PathBuf> {
    let content = std::fs::read(file.as_path())?;
    for number in 1..1000 {
        let copy = numbered(file.as_path(), number);
        // `create_new` fails when the name is taken, so no copy is ever lost.
        match std::fs::File::create_new(&copy) {
            Ok(mut new) => {
                new.write_all(&content)?;
                new.sync_all()?;
                return Ok(copy);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

fn numbered(file: &Path, number: u32) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".old-{number}"));
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> (tempfile::TempDir, AbsPath) {
        let folder = tempfile::tempdir().unwrap();
        let file = AbsPath::parse(folder.path().join("a/b/settings.json")).unwrap();
        (folder, file)
    }

    fn content(path: impl AsRef<Path>) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn saving_creates_the_folder_and_replaces_the_content() {
        let (_folder, file) = folder();
        save(&file, b"one").unwrap();
        save(&file, b"two").unwrap();
        assert_eq!(content(file.as_path()), "two");
        let entries = file.as_path().parent().unwrap().read_dir().unwrap().count();
        assert_eq!(entries, 1, "no temporary files are left");
    }

    #[cfg(unix)]
    #[test]
    fn what_is_cached_is_for_the_user_only() {
        use std::os::unix::fs::PermissionsExt as _;

        let (_folder, file) = folder();
        save_cached(&file, b"one").unwrap();
        save_cached(&file, b"two").unwrap();
        assert_eq!(content(file.as_path()), "two");
        let mode = |path: &Path| path.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(file.as_path()), 0o600);
        assert_eq!(mode(file.as_path().parent().unwrap()), 0o700);
    }

    #[test]
    fn copies_never_replace_each_other() {
        let (_folder, file) = folder();
        save(&file, b"first").unwrap();
        let one = keep_copy(&file).unwrap();
        save(&file, b"second").unwrap();
        let two = keep_copy(&file).unwrap();
        assert_eq!(
            (content(one).as_str(), content(two).as_str()),
            ("first", "second")
        );
        assert_eq!(content(file.as_path()), "second");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_a_link() {
        let (folder, file) = folder();
        save(&file, b"old").unwrap();
        let link = folder.path().join("link.json");
        std::os::unix::fs::symlink(file.as_path(), &link).unwrap();

        save(&AbsPath::parse(&link).unwrap(), b"new").unwrap();
        assert!(link.is_symlink());
        assert_eq!(content(file.as_path()), "new");
    }
}
