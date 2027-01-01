//! Folders that belong to Onyx itself, such as that of a downloaded program.
//!
//! This is the one place where a whole folder is deleted without the trash. It refuses every
//! folder that is not inside one called `onyx`, so a mistake elsewhere cannot reach the files
//! of the user.

#![allow(
    clippy::disallowed_methods,
    reason = "this module is the safe way to do this"
)]

use std::io::{self, ErrorKind};
use std::path::{Component, Path};

use onyx_core::AbsPath;

/// The folder that Onyx has in each place of the system.
const OURS: &str = "onyx";

/// Makes a folder and those around it. Others cannot look into the new ones.
///
/// # Errors
///
/// Fails if it is none of ours, or the system refuses.
pub fn make(folder: &AbsPath) -> io::Result<()> {
    check(folder.as_path())?;
    private(folder.as_path())
}

fn private(folder: &Path) -> io::Result<()> {
    let mut create = std::fs::DirBuilder::new();
    create.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut create, 0o700);
    create.create(folder)
}

/// Lets `fill` write a new folder, and then puts that in the place of `folder`. If it fails,
/// what was there before is still there.
///
/// # Errors
///
/// Fails if it is none of ours, `fill` fails, or the system refuses.
pub fn replace<E: From<io::Error>>(
    folder: &AbsPath,
    fill: impl FnOnce(&Path) -> Result<(), E>,
) -> Result<(), E> {
    check(folder.as_path())?;
    let around = folder.as_path().parent().ok_or(ErrorKind::InvalidInput);
    let around = around.map_err(io::Error::from)?;
    private(around)?;
    // Both are gone at the end, whatever happens.
    let new = tempfile::tempdir_in(around)?;
    let old = tempfile::tempdir_in(around)?;
    fill(new.path())?;
    match std::fs::rename(folder.as_path(), old.path().join("old")) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.into()),
        Ok(()) | Err(_) => {}
    }
    if let Err(error) = std::fs::rename(new.path(), folder.as_path()) {
        // Fails if there was none.
        let _ = std::fs::rename(old.path().join("old"), folder.as_path());
        return Err(error.into());
    }
    // It is no temporary folder any more.
    let _ = new.keep();
    Ok(())
}

/// Deletes a folder with all that is in it. Links in it are deleted, not followed.
///
/// # Errors
///
/// Fails if it is none of ours, or the system refuses. That there is none is fine.
pub fn remove(folder: &AbsPath) -> io::Result<()> {
    check(folder.as_path())?;
    match std::fs::remove_dir_all(folder.as_path()) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        Ok(()) | Err(_) => Ok(()),
    }
}

fn check(folder: &Path) -> io::Result<()> {
    let mut around = folder.ancestors().skip(1);
    let is_ours = around.any(|it| it.file_name().is_some_and(|name| name == OURS));
    // `onyx/../..` would be somewhere else.
    let is_plain = !folder.components().any(|it| it == Component::ParentDir);
    if is_ours && is_plain {
        Ok(())
    } else {
        Err(ErrorKind::PermissionDenied.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside(place: &tempfile::TempDir, way: &str) -> AbsPath {
        AbsPath::parse(place.path().join(way)).unwrap()
    }

    #[test]
    fn a_folder_is_replaced_as_a_whole_or_not_at_all() {
        let place = tempfile::tempdir().unwrap();
        let folder = inside(&place, "onyx/engine");
        let fill = |name: &'static str| {
            move |to: &Path| -> io::Result<()> { std::fs::write(to.join(name), "") }
        };
        replace(&folder, fill("one")).unwrap();
        replace(&folder, fill("two")).unwrap();
        let fails = replace(&folder, |to| {
            std::fs::write(to.join("three"), "")?;
            Err(io::Error::from(ErrorKind::Other))
        });
        assert!(fails.is_err());
        let names = |folder: &Path| -> Vec<_> {
            let entries = folder.read_dir().unwrap();
            entries.map(|it| it.unwrap().file_name()).collect()
        };
        assert_eq!(names(folder.as_path()), ["two"]);
        assert_eq!(names(&place.path().join("onyx")), ["engine"]);
        remove(&folder).unwrap();
        remove(&folder).unwrap();
        assert!(!folder.as_path().exists());
    }

    #[test]
    fn nothing_else_is_ever_deleted() {
        let place = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(place.path().join("onyx")).unwrap();
        std::fs::create_dir_all(place.path().join("other")).unwrap();
        for way in ["other", "onyx"] {
            remove(&inside(&place, way)).unwrap_err();
            assert!(place.path().join(way).exists());
        }
        let outside = inside(&place, "onyx").as_path().join("../other");
        check(&outside).unwrap_err();
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        let place = tempfile::tempdir().unwrap();
        let folder = inside(&place, "onyx/data");
        make(&folder).unwrap();
        std::fs::write(place.path().join("mine"), "").unwrap();
        std::os::unix::fs::symlink(place.path(), folder.as_path().join("link")).unwrap();
        remove(&folder).unwrap();
        assert!(place.path().join("mine").exists());
    }
}
