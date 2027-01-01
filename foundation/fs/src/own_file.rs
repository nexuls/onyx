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
use std::time::Duration;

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

/// Removes a file that Onyx has made. One that is gone already is fine.
///
/// # Errors
///
/// Returns the error of the operating system.
pub fn remove(file: &AbsPath) -> io::Result<()> {
    match std::fs::remove_file(file.as_path()) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        Ok(()) | Err(_) => Ok(()),
    }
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

/// Makes room in a folder of [`save_cached`]: files that nobody has used for so long go, and
/// then the oldest until the others have at most `room` bytes. Only files with this ending
/// are touched. What was used is told by [`std::fs::File::set_modified`].
///
/// # Errors
///
/// Fails when the folder cannot be read. A file that cannot be removed stays.
pub fn tidy_cached(folder: &AbsPath, ending: &str, room: u64, unused: Duration) -> io::Result<()> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder.as_path())? {
        let path = entry?.path();
        // Links are none of ours.
        let Ok(metadata) = path.symlink_metadata() else {
            continue;
        };
        let is_ours = path.extension().is_some_and(|it| it == ending);
        if is_ours && metadata.is_file() {
            files.push((metadata.modified()?, metadata.len(), path));
        }
    }
    files.sort_unstable_by(|one, other| other.cmp(one));
    let mut taken = 0_u64;
    for (used, length, path) in files {
        taken = taken.saturating_add(length);
        let is_old = used.elapsed().is_ok_and(|time| time > unused);
        if (is_old || taken > room)
            && let Err(error) = std::fs::remove_file(&path)
        {
            log::debug!("a file stays in the cache: {error}");
        }
    }
    Ok(())
}

/// Removes temporary folders of Onyx that stayed behind, because it was ended before it could
/// do so. Their names begin with `prefix`, and nothing has changed in them for so long.
pub fn sweep_temporary(folder: &Path, prefix: &str, unused: Duration) {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    for entry in entries {
        let is_ours = entry.file_name().to_string_lossy().starts_with(prefix);
        // Says nothing about where a link leads.
        let Some(metadata) = entry.metadata().ok().filter(|_| is_ours) else {
            continue;
        };
        let age = metadata.modified().ok().and_then(|it| it.elapsed().ok());
        if metadata.is_dir()
            && age.is_some_and(|age| age > unused)
            // Folders of other users cannot be removed.
            && let Err(error) = std::fs::remove_dir_all(entry.path())
        {
            log::debug!("a temporary folder stays: {error}");
        }
    }
}

/// Protects a file that Onyx has made from being written, and lets only its owner read it.
/// It is a copy that is thrown away, so changes would be lost.
///
/// # Errors
///
/// Fails when there is no such file, or the system refuses.
pub fn protect(file: &AbsPath) -> io::Result<()> {
    let metadata = file.as_path().symlink_metadata()?;
    if !metadata.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut permissions = metadata.permissions();
    #[cfg(unix)]
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o400);
    #[cfg(not(unix))]
    permissions.set_readonly(true);
    std::fs::set_permissions(file.as_path(), permissions)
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
mod tests;
