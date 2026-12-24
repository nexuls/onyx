//! Copies one file, link or empty folder.
//!
//! The content first goes into a hidden file beside the target, and gets its
//! real name only when it is complete. A crash, a full drive or the user can
//! therefore stop a copy at any time without leaving half a file.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::ops::ControlFlow;

use onyx_core::AbsPath;

use super::{ChangeError, Stamp, attributes, rename};

/// How much is copied between two looks at whether to go on.
const CHUNK: usize = 4 << 20;

/// What happens to the source afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copying {
    /// It stays.
    ToKeep,
    /// It will be removed, so the copy has to be complete and on the disk.
    ToRemove,
}

/// A finished copy.
#[derive(Clone, Debug)]
pub struct Copied {
    /// What the source was while it was read.
    pub source: Stamp,
    /// The copy.
    pub target: Stamp,
    /// Whether the volume could keep times, permissions and tags.
    pub kept_all: bool,
}

/// Copies an ordinary file to a name that must be free. `each` hears how many
/// bytes were added, and may stop the copy.
///
/// # Errors
///
/// Fails when the name is taken, the source is no ordinary file, or the system
/// refuses. Nothing is left behind then.
pub fn copy_file(
    from: &AbsPath,
    to: &AbsPath,
    copying: Copying,
    each: &mut dyn FnMut(u64) -> ControlFlow<()>,
) -> Result<Copied, ChangeError> {
    // Looked at before opening, since opening a pipe would wait forever.
    if !fs::symlink_metadata(from.as_path())?.is_file() {
        return Err(ChangeError::Special);
    }
    let mut source = open(from)?;
    let seen = source.metadata()?;
    if !seen.is_file() {
        return Err(ChangeError::Changed);
    }
    // Saves the work. What decides is the system, when the copy gets its name.
    if fs::symlink_metadata(to.as_path()).is_ok() {
        return Err(ChangeError::Exists);
    }
    let folder = to.parent().ok_or(ChangeError::Exists)?;
    let mut target = tempfile::Builder::new()
        .prefix(".onyx-")
        .suffix(".part")
        .tempfile_in(folder.as_path())?;

    let written = copy_content(&mut source, target.as_file_mut(), each)?;
    if copying == Copying::ToRemove {
        let stamp = |metadata| Stamp::new(from.as_path(), metadata);
        let unchanged = stamp(&source.metadata()?).is_unchanged(&stamp(&seen));
        if !unchanged || written != seen.len() {
            return Err(ChangeError::Changed);
        }
    }
    let kept_all = attributes::copy_all(&source, &seen, target.as_file());
    if copying == Copying::ToRemove {
        target.as_file().sync_all()?;
    }
    let part = target.into_temp_path();
    let hidden = AbsPath::parse(&part).map_err(|_| ChangeError::Missing)?;
    rename(&hidden, to)?;
    // It has its name, so there is nothing to clean up. Fails only on Windows,
    // over a mark that hides the file.
    let _ = part.keep();
    Ok(Copied {
        source: Stamp::new(from.as_path(), &seen),
        target: Stamp::of(to)?,
        kept_all,
    })
}

#[cfg(unix)]
fn open(path: &AbsPath) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt as _;

    use rustix::fs::OFlags;

    // Someone may put a link or a pipe there since we looked.
    let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let flags = i32::try_from(flags.bits()).unwrap_or_default();
    OpenOptions::new()
        .read(true)
        .custom_flags(flags)
        .open(path.as_path())
}

#[cfg(not(unix))]
fn open(path: &AbsPath) -> io::Result<File> {
    OpenOptions::new().read(true).open(path.as_path())
}

fn copy_content(
    from: &mut File,
    to: &mut File,
    each: &mut dyn FnMut(u64) -> ControlFlow<()>,
) -> Result<u64, ChangeError> {
    let mut written = in_the_kernel(from, to, each)?;
    // What is left: everything, where the kernel cannot do it, and usually
    // nothing.
    let mut buffer = vec![0; CHUNK / 4];
    loop {
        let length = match from.read(&mut buffer) {
            Ok(0) => return Ok(written),
            Ok(length) => length,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        };
        to.write_all(&buffer[..length])?;
        written += length as u64;
        report(length, each)?;
    }
}

/// Lets the kernel copy. Btrfs and XFS then share the content, which takes no
/// time and no room.
#[cfg(target_os = "linux")]
fn in_the_kernel(
    from: &File,
    to: &File,
    each: &mut dyn FnMut(u64) -> ControlFlow<()>,
) -> Result<u64, ChangeError> {
    use rustix::fs::copy_file_range;
    use rustix::io::Errno;

    let mut written = 0;
    loop {
        match copy_file_range(from, None, to, None, CHUNK) {
            // Also said for files whose content is made while reading, so the
            // caller tries to read on.
            Ok(0) => return Ok(written),
            Ok(length) => {
                written += length as u64;
                report(length, each)?;
            }
            Err(Errno::INTR) => {}
            Err(error @ (Errno::NOSPC | Errno::DQUOT | Errno::IO)) => return Err(error.into()),
            // The volumes do not fit together. Reading on starts where this
            // stopped, because both files remember it.
            Err(_) => return Ok(written),
        }
    }
}

#[cfg(not(target_os = "linux"))]
#[allow(clippy::unnecessary_wraps, reason = "the same on every system")]
fn in_the_kernel(
    _: &File,
    _: &File,
    _: &mut dyn FnMut(u64) -> ControlFlow<()>,
) -> Result<u64, ChangeError> {
    Ok(0)
}

fn report(length: usize, each: &mut dyn FnMut(u64) -> ControlFlow<()>) -> Result<(), ChangeError> {
    match each(length as u64) {
        ControlFlow::Continue(()) => Ok(()),
        ControlFlow::Break(()) => Err(ChangeError::Stopped),
    }
}

/// Makes a link that leads to the same place, under a name that must be free.
///
/// # Errors
///
/// Fails when the name is taken, or the volume knows no links.
pub fn copy_link(from: &AbsPath, to: &AbsPath) -> Result<Copied, ChangeError> {
    let source = Stamp::of(from)?;
    let leads_to = fs::read_link(from.as_path())?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(&leads_to, to.as_path())?;
    #[cfg(windows)]
    if fs::metadata(from.as_path()).is_ok_and(|target| target.is_dir()) {
        std::os::windows::fs::symlink_dir(&leads_to, to.as_path())?;
    } else {
        std::os::windows::fs::symlink_file(&leads_to, to.as_path())?;
    }
    Ok(Copied {
        source,
        target: Stamp::of(to)?,
        kept_all: true,
    })
}

/// Gives a copied folder the times and permissions of its source. Done once its
/// files are in it, since they change the time and may need the permission.
#[must_use]
pub fn finish_folder(from: &AbsPath, to: &AbsPath) -> bool {
    let done = || -> io::Result<bool> {
        let (source, target) = (File::open(from.as_path())?, File::open(to.as_path())?);
        Ok(attributes::copy_all(&source, &source.metadata()?, &target))
    };
    done().unwrap_or(false)
}

#[cfg(test)]
mod tests;
