//! Gives a file of the user new content (EDT-02).
//!
//! This is the only place where content of the user is replaced, so it is done
//! only if the file still has the content that the user was looking at. The new
//! content is first written completely to a hidden file beside the old one, and
//! is safe on the disk before the old one is touched. Then there are two ways:
//!
//! - **Exchange** both files in one step. If the old one turns out to have
//!   changed in the last moment, they are exchanged back. A crash leaves the old
//!   file or the new one, never a mixture.
//! - **Write into** the file. The other way would make a new file, which cuts
//!   its other names (hard links), and may lose its owner or something else that
//!   it has. If this fails half way, the hidden file stays, and the error says
//!   where it is.

use std::fs::{File, OpenOptions};
use std::io::{Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

use onyx_core::AbsPath;
use tempfile::NamedTempFile;

use super::content::{Seen, open, real_path};
use super::{ChangeError, Stamp, rename};

/// Why a file did not get its new content.
#[derive(Debug, thiserror::Error)]
pub enum RewriteError {
    /// The file is as it was before.
    #[error(transparent)]
    Untouched(#[from] ChangeError),
    /// Writing stopped half way, so the file may lack something. Whatever that is,
    /// another file has it, and stays.
    #[error("writing stopped half way: {error}. What is missing is in {}", copy.display())]
    HalfWay {
        /// What went wrong.
        error: ChangeError,
        /// The other file.
        copy: PathBuf,
    },
}

/// Replaces the content of a file, if it is still the one that was seen. A link
/// stays a link, and the file it leads to gets the content.
///
/// Permissions, owner, tags and other names of the file stay as they are.
///
/// # Errors
///
/// Fails with [`ChangeError::Changed`] when someone else changed the file, and
/// with [`ChangeError::Missing`] when it is gone.
pub fn rewrite(path: &AbsPath, seen: &Seen, content: &[u8]) -> Result<Seen, RewriteError> {
    let real = real_path(path)?;
    // Opened for writing, because replacing a file asks only for the permission
    // to change its folder. A file that is protected must stay as it is.
    let old = open(&real, OpenOptions::new().read(true).write(true))?;
    if !seen.is_current(path)? {
        return Err(ChangeError::Changed.into());
    }
    let (new, beside) = hidden_copy(&real, content)?;
    let left = if beside {
        exchange(&real, &old, new, seen)?
    } else {
        Some(new)
    };
    if let Some(new) = left {
        write_into(&real, old, new, seen, path, content)?;
    }
    let stamp = Stamp::of(&AbsPath::parse(&real).map_err(|_| ChangeError::Missing)?)?;
    Ok(Seen::new(stamp, content))
}

/// Makes a file with this content. The name must be free.
///
/// # Errors
///
/// Fails when the name is taken, or the system refuses. Nothing is left behind
/// then.
pub fn write_new(path: &AbsPath, content: &[u8]) -> Result<Seen, ChangeError> {
    let folder = path.parent().ok_or(ChangeError::Exists)?;
    let mut builder = tempfile::Builder::new();
    builder.prefix(".onyx-").suffix(".part");
    // Otherwise nobody else could read it, unlike other new files.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    let mut new = builder.tempfile_in(folder.as_path())?;
    new.write_all(content)?;
    new.as_file().sync_all()?;
    let part = new.into_temp_path();
    let hidden = AbsPath::parse(&part).map_err(|_| ChangeError::Missing)?;
    rename(&hidden, path)?;
    let _ = part.keep();
    Ok(Seen::new(Stamp::of(path)?, content))
}

/// Writes the content to a file of its own, and whether that is beside the real
/// one. Some folders cannot be changed although a file in them can.
fn hidden_copy(real: &Path, content: &[u8]) -> Result<(NamedTempFile, bool), ChangeError> {
    let folder = real.parent().ok_or(ChangeError::Special)?;
    let mut builder = tempfile::Builder::new();
    builder.prefix(".onyx-").suffix(".part");
    let (mut new, beside) = match builder.tempfile_in(folder).map_err(ChangeError::from) {
        Ok(new) => (new, true),
        Err(ChangeError::Denied) => (builder.tempfile()?, false),
        Err(error) => return Err(error),
    };
    new.write_all(content)?;
    new.as_file().sync_all()?;
    Ok((new, beside))
}

/// Puts the new file in the place of the old one. Gives it back, with nothing
/// changed, if something would be lost that way.
#[cfg(target_os = "linux")]
fn exchange(
    real: &Path,
    old: &File,
    new: NamedTempFile,
    content: &Seen,
) -> Result<Option<NamedTempFile>, RewriteError> {
    use std::os::unix::fs::MetadataExt as _;

    use rustix::fs::{CWD, RenameFlags, fsync, renameat_with};

    let seen = old.metadata().map_err(ChangeError::from)?;
    if seen.nlink() != 1 || !super::attributes::take_over(old, &seen, new.as_file()) {
        return Ok(Some(new));
    }
    new.as_file().sync_all().map_err(ChangeError::from)?;
    let before = Stamp::new(real, &seen);
    let hidden = new.path().to_path_buf();
    let swap = || renameat_with(CWD, &hidden, CWD, real, RenameFlags::EXCHANGE);
    // Not every volume can do it.
    if swap().is_err() {
        return Ok(Some(new));
    }
    // From here on the hidden name holds the old file. It is only deleted when
    // that is certainly the one we wanted to replace.
    let taken = std::fs::symlink_metadata(&hidden);
    let is_same = taken.is_ok_and(|taken| Stamp::new(real, &taken).is_unchanged(&before))
        && AbsPath::parse(&hidden).is_ok_and(|it| content.is_current(&it).unwrap_or(false));
    if !is_same {
        // Somebody wrote to it, or put another one there, after we looked.
        return Err(match swap() {
            Ok(()) => ChangeError::Changed.into(),
            Err(error) => RewriteError::HalfWay {
                error: error.into(),
                copy: keep(new),
            },
        });
    }
    drop(new);
    // So that the exchange itself survives a power cut. Best effort.
    if let Some(folder) = real.parent().and_then(|folder| File::open(folder).ok()) {
        let _ = fsync(folder);
    }
    Ok(None)
}

/// Other systems keep more with a file than can be taken over here, such as the
/// tags of macOS and the access rules of Windows.
#[cfg(not(target_os = "linux"))]
#[allow(clippy::unnecessary_wraps, reason = "the same on every system")]
fn exchange(
    _: &Path,
    _: &File,
    new: NamedTempFile,
    _: &Seen,
) -> Result<Option<NamedTempFile>, RewriteError> {
    Ok(Some(new))
}

/// Leaves the hidden file where it is, for the user.
fn keep(new: NamedTempFile) -> PathBuf {
    match new.keep() {
        Ok((_, path)) => path,
        // Only a mark could not be changed. Dropping it would delete the file.
        Err(error) => {
            let path = error.file.path().to_path_buf();
            std::mem::forget(error.file);
            path
        }
    }
}

fn write_into(
    real: &Path,
    mut old: File,
    new: NamedTempFile,
    seen: &Seen,
    path: &AbsPath,
    content: &[u8],
) -> Result<(), RewriteError> {
    // Making the hidden file took a while.
    let same = Stamp::new(real, &old.metadata().map_err(ChangeError::from)?);
    let named = std::fs::metadata(real).map_err(ChangeError::from)?;
    if !Stamp::new(real, &named).is_unchanged(&same) || !seen.is_current(path)? {
        return Err(ChangeError::Changed.into());
    }
    let mut write = || {
        old.seek(SeekFrom::Start(0))?;
        old.write_all(content)?;
        old.set_len(content.len() as u64)?;
        old.sync_all()
    };
    match write() {
        Ok(()) => Ok(()),
        Err(error) => {
            // The hidden file is the only whole one now.
            let (error, copy) = (error.into(), keep(new));
            Err(RewriteError::HalfWay { error, copy })
        }
    }
}

#[cfg(test)]
mod tests;
