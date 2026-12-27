//! Reads the content of a file, and tells later whether it is still the same.
//!
//! Whoever changes a file has to know that nobody else did meanwhile. Times
//! alone cannot say that: they change when a file is only touched, and two
//! writes may fall into one tick of the clock. So the content counts as well.

use std::fs::{self, File, OpenOptions};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::io::{self, Read as _};
use std::path::PathBuf;

use onyx_core::AbsPath;

use super::{ChangeError, Stamp};

/// The content of a file, and what the file was at that moment.
#[derive(Clone, Debug)]
pub struct FileContent {
    /// All of it.
    pub bytes: Vec<u8>,
    /// To find out later whether it changed.
    pub seen: Seen,
}

/// What a file was when it was read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    stamp: Stamp,
    hash: u64,
}

/// Why the content of a file was not read.
#[derive(Debug, thiserror::Error)]
pub enum ReadFileError {
    /// It is larger than the caller can use.
    #[error("it is too large")]
    TooLarge,
    /// The system refuses, or it is no ordinary file.
    #[error(transparent)]
    Failed(#[from] ChangeError),
}

/// Reads a whole file of at most `most` bytes. A link is followed.
///
/// # Errors
///
/// Fails when the file is larger, when it is no ordinary file, or when the
/// system refuses.
pub fn read_file(path: &AbsPath, most: u64) -> Result<FileContent, ReadFileError> {
    let real = real_path(path)?;
    let mut file = open(&real, OpenOptions::new().read(true))?;
    let metadata = file.metadata().map_err(ChangeError::from)?;
    if metadata.len() > most {
        return Err(ReadFileError::TooLarge);
    }
    let mut bytes = Vec::new();
    // It may grow while it is read, and some files claim to be empty.
    let mut limited = (&mut file).take(most + 1);
    limited.read_to_end(&mut bytes).map_err(ChangeError::from)?;
    if bytes.len() as u64 > most {
        return Err(ReadFileError::TooLarge);
    }
    let stamp = Stamp::new(&real, &metadata);
    let seen = Seen::new(stamp, &bytes);
    Ok(FileContent { bytes, seen })
}

/// Opens an ordinary file for others to read, and never waits for a pipe or a device. A link
/// is followed.
///
/// # Errors
///
/// Fails when it is no ordinary file, or when the system refuses.
pub fn open_file(path: &AbsPath) -> Result<File, ChangeError> {
    open(&real_path(path)?, OpenOptions::new().read(true))
}

impl Seen {
    pub(super) fn new(stamp: Stamp, bytes: &[u8]) -> Self {
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        let hash = hasher.finish();
        Self { stamp, hash }
    }

    /// Whether the file still has this content. Blocks, and reads the file if
    /// anything about it is new.
    ///
    /// # Errors
    ///
    /// Fails when it cannot be read, for example because it is gone.
    pub fn is_current(&self, path: &AbsPath) -> Result<bool, ChangeError> {
        let real = real_path(path)?;
        let stamp = Stamp::new(&real, &fs::metadata(&real)?);
        if stamp.is_unchanged(&self.stamp) {
            return Ok(true);
        }
        if stamp.size() != self.stamp.size() {
            return Ok(false);
        }
        match read_file(path, stamp.size()) {
            Ok(now) => Ok(now.seen.hash == self.hash),
            // It grew since the look above.
            Err(ReadFileError::TooLarge) => Ok(false),
            Err(ReadFileError::Failed(error)) => Err(error),
        }
    }
}

/// Where a path leads in the end.
pub(super) fn real_path(path: &AbsPath) -> Result<PathBuf, ChangeError> {
    Ok(path.as_path().canonicalize()?)
}

/// Opens an ordinary file, and nothing else. Opening a pipe would wait forever,
/// and reading from a device never ends.
pub(super) fn open(real: &std::path::Path, options: &mut OpenOptions) -> Result<File, ChangeError> {
    if !fs::symlink_metadata(real)?.is_file() {
        return Err(ChangeError::Special);
    }
    // Someone may put something else there since we looked.
    let file = open_without_waiting(real, options)?;
    if !file.metadata()?.is_file() {
        return Err(ChangeError::Special);
    }
    Ok(file)
}

#[cfg(unix)]
fn open_without_waiting(real: &std::path::Path, options: &mut OpenOptions) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt as _;

    use rustix::fs::OFlags;

    let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let flags = i32::try_from(flags.bits()).unwrap_or_default();
    options.custom_flags(flags).open(real)
}

#[cfg(not(unix))]
fn open_without_waiting(real: &std::path::Path, options: &mut OpenOptions) -> io::Result<File> {
    options.open(real)
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn only_ordinary_files_of_a_useful_size_are_read() {
        let tree = Tree::new(&["a = 12345", "folder/"]);
        let path = |name| AbsPath::parse(tree.at(name)).unwrap();
        assert_eq!(read_file(&path("a"), 5).unwrap().bytes, b"12345");
        let result = read_file(&path("a"), 4);
        assert!(matches!(result, Err(ReadFileError::TooLarge)));
        let result = read_file(&path("folder"), 4);
        assert!(matches!(
            result,
            Err(ReadFileError::Failed(ChangeError::Special))
        ));
        let result = read_file(&path("gone"), 4);
        assert!(matches!(
            result,
            Err(ReadFileError::Failed(ChangeError::Missing))
        ));
    }

    #[test]
    fn only_another_content_is_a_change() {
        let tree = Tree::new(&["a = 1"]);
        let path = AbsPath::parse(tree.at("a")).unwrap();
        let seen = read_file(&path, 10).unwrap().seen;
        assert!(seen.is_current(&path).unwrap());
        // As with `touch`, and a file that git brings back.
        let file = OpenOptions::new().write(true).open(tree.at("a")).unwrap();
        file.set_modified(std::time::UNIX_EPOCH).unwrap();
        assert!(seen.is_current(&path).unwrap());
        tree.write("a", "2");
        assert!(!seen.is_current(&path).unwrap());
        tree.remove("a");
        let result = seen.is_current(&path);
        assert!(matches!(result, Err(ChangeError::Missing)));
    }
}
