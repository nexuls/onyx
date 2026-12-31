//! [`NewFile`]: a file that is written piece by piece, and what else can come out of an
//! archive: links as they were written, second names, and folders with a date.
//!
//! These are for a [`Staging`](super::Staging) folder, where nobody sees half a file.

use std::fs::{self, File, FileTimes, OpenOptions};
use std::io;
use std::path::Path;
use std::time::SystemTime;

use onyx_core::{AbsPath, Permissions};

use super::{ChangeError, link};

/// A new file. It is removed again unless it is finished.
#[derive(Debug)]
pub struct NewFile {
    path: AbsPath,
    file: Option<File>,
}

impl NewFile {
    /// Makes it under a name that must be free. The system takes away from `permissions`
    /// what the user does not want new files to have.
    ///
    /// # Errors
    ///
    /// Fails when the name is taken, or the system refuses.
    pub fn create(path: &AbsPath, permissions: Option<Permissions>) -> Result<Self, ChangeError> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        if let Some(permissions) = permissions {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(permissions.mode() & 0o777);
        }
        #[cfg(not(unix))]
        let _ = permissions;
        Ok(Self {
            file: Some(options.open(path.as_path())?),
            path: path.clone(),
        })
    }

    /// Writes all of these.
    ///
    /// # Errors
    ///
    /// Fails when the drive is full, or the system refuses.
    pub fn write(&mut self, bytes: &[u8]) -> Result<(), ChangeError> {
        Ok(io::Write::write_all(self, bytes)?)
    }

    /// It is whole, and stays. Returns whether the date could be kept.
    #[allow(clippy::must_use_candidate, reason = "a lost date is often fine")]
    pub fn finish(mut self, modified: Option<SystemTime>) -> bool {
        let file = self.file.take();
        file.zip(modified).is_none_or(|(file, modified)| {
            let times = FileTimes::new().set_modified(modified);
            file.set_times(times).is_ok()
        })
    }
}

/// For libraries that write files. Some go back to fill in what they know only later.
impl io::Write for NewFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.file
            .as_mut()
            .map_or(Ok(0), |file| io::Write::write(file, bytes))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), io::Write::flush)
    }
}

impl io::Seek for NewFile {
    fn seek(&mut self, to: io::SeekFrom) -> io::Result<u64> {
        self.file
            .as_mut()
            .map_or(Ok(0), |file| io::Seek::seek(file, to))
    }
}

impl Drop for NewFile {
    fn drop(&mut self) {
        if let Some(file) = self.file.take() {
            // Windows does not remove what is open.
            drop(file);
            #[allow(clippy::disallowed_methods, reason = "made here, and only half")]
            let _ = fs::remove_file(self.path.as_path());
        }
    }
}

/// Makes a link that leads to `target` as it is written there, so from its own folder if
/// that is no whole path. `to_folder` matters only on Windows.
///
/// # Errors
///
/// Fails when the name is taken, the volume knows no links, or the system refuses.
pub fn write_link(target: &Path, at: &AbsPath, to_folder: bool) -> Result<(), ChangeError> {
    link::link(target, at, || to_folder)
}

/// Gives a file one more name, which must be free. Where the volume cannot do that, it gets
/// a copy.
///
/// # Errors
///
/// Fails when the name is taken, `file` is no ordinary file, or the system refuses.
pub fn second_name(file: &AbsPath, at: &AbsPath) -> Result<(), ChangeError> {
    if !fs::symlink_metadata(file.as_path())?.is_file() {
        return Err(ChangeError::Special);
    }
    #[allow(clippy::disallowed_methods, reason = "fails if the name is taken")]
    let linked = fs::hard_link(file.as_path(), at.as_path()).map_err(ChangeError::from);
    match linked {
        Err(ChangeError::Exists) => Err(ChangeError::Exists),
        Err(_) => super::copy_file(file, at, super::Copying::ToKeep, &mut |_| {
            std::ops::ControlFlow::Continue(())
        })
        .map(drop),
        Ok(()) => Ok(()),
    }
}

/// Gives a new folder its date, and takes away what `permissions` does not allow. Its owner
/// keeps every right, or it could not be moved. To be called when its content is complete.
/// Returns whether all of that worked.
#[must_use]
pub fn finish_new_folder(
    folder: &AbsPath,
    modified: Option<SystemTime>,
    permissions: Option<Permissions>,
) -> bool {
    #[cfg(unix)]
    let done = finish_open(folder, modified, permissions).is_ok();
    // Folders are opened in another way there, and their dates matter little.
    #[cfg(not(unix))]
    let done = {
        let _ = (folder, modified, permissions);
        true
    };
    done
}

#[cfg(unix)]
fn finish_open(
    folder: &AbsPath,
    modified: Option<SystemTime>,
    permissions: Option<Permissions>,
) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    let folder = File::open(folder.as_path())?;
    if let Some(permissions) = permissions {
        let now = folder.metadata()?.permissions().mode() & 0o777;
        let wanted = now & (permissions.mode() | 0o700);
        if wanted != now {
            folder.set_permissions(fs::Permissions::from_mode(wanted))?;
        }
    }
    if let Some(modified) = modified {
        folder.set_times(FileTimes::new().set_modified(modified))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    fn path(tree: &Tree, name: &str) -> AbsPath {
        AbsPath::parse(tree.at(name)).unwrap()
    }

    #[test]
    fn only_what_is_finished_stays() {
        let tree = Tree::new(&["taken = 1"]);
        let mut file = NewFile::create(&path(&tree, "half"), None).unwrap();
        file.write(b"ha").unwrap();
        drop(file);
        let mut file = NewFile::create(&path(&tree, "whole"), None).unwrap();
        file.write(b"who").unwrap();
        file.write(b"le").unwrap();
        assert!(file.finish(Some(SystemTime::UNIX_EPOCH)));
        let taken = NewFile::create(&path(&tree, "taken"), None);
        assert!(matches!(taken, Err(ChangeError::Exists)));
        assert_eq!(tree.list(), ["taken = 1", "whole = whole"]);
        let modified = fs::metadata(tree.at("whole")).unwrap().modified().unwrap();
        assert_eq!(modified, SystemTime::UNIX_EPOCH);
    }

    #[test]
    fn a_second_name_replaces_nothing() {
        let tree = Tree::new(&["a = 1", "b = 2", "folder/"]);
        second_name(&path(&tree, "a"), &path(&tree, "c")).unwrap();
        let taken = second_name(&path(&tree, "a"), &path(&tree, "b"));
        assert!(matches!(taken, Err(ChangeError::Exists)));
        let folder = second_name(&path(&tree, "folder"), &path(&tree, "d"));
        assert!(matches!(folder, Err(ChangeError::Special)));
        assert_eq!(tree.list(), ["a = 1", "b = 2", "c = 1", "folder/"]);
    }

    #[cfg(unix)]
    #[test]
    fn permissions_are_kept_but_never_grow() {
        use std::os::unix::fs::PermissionsExt as _;

        let tree = Tree::new(&["folder/"]);
        tree.chmod("folder", 0o750);
        let mode = |name: &str| fs::metadata(tree.at(name)).unwrap().permissions().mode() & 0o777;
        let wanted = |mode| Some(Permissions::from_mode(mode));
        // Read-only, and written all the same.
        let mut file = NewFile::create(&path(&tree, "a"), wanted(0o4500)).unwrap();
        file.write(b"1").unwrap();
        assert!(file.finish(None));
        assert_eq!(mode("a"), 0o500);
        assert!(finish_new_folder(
            &path(&tree, "folder"),
            None,
            wanted(0o055)
        ));
        assert_eq!(mode("folder"), 0o750);
        assert!(finish_new_folder(
            &path(&tree, "folder"),
            None,
            wanted(0o500)
        ));
        assert_eq!(mode("folder"), 0o700);
    }
}
