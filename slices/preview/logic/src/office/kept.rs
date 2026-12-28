//! [`Kept`]: the PDFs that were made before, in the cache of Onyx.
//!
//! A name is the MD5 of where the document is, how long it is and when it was changed. So
//! another state of it has another name, and the old one goes when room is needed.

use std::fs::File;
use std::io::{self, Read as _, Seek as _, SeekFrom};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use md5::{Digest as _, Md5};
use onyx_core::{AbsPath, EntryName};
use onyx_fs::{open_file, own_file};
use onyx_platform::cache_folder;

use crate::limits::documents;

/// Nobody has looked at it for so long.
const UNUSED: Duration = Duration::from_hours(30 * 24);

const ENDING: &str = "pdf";

/// Where the PDF of one state of a document is, or will be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    folder: AbsPath,
    path: AbsPath,
}

impl Kept {
    /// `None` where there is no place for it, or the file does not say when it was changed.
    pub(crate) fn of(document: &AbsPath, file: &File) -> Option<Self> {
        Self::in_folder(&cache_folder()?, document, file)
    }

    pub(super) fn in_folder(cache: &AbsPath, document: &AbsPath, file: &File) -> Option<Self> {
        let metadata = file.metadata().ok()?;
        let changed = metadata.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        let mut digest = Md5::new();
        digest.update(document.as_path().as_os_str().as_encoded_bytes());
        digest.update(metadata.len().to_le_bytes());
        digest.update(changed.as_nanos().to_le_bytes());
        let name = u128::from_be_bytes(digest.finalize().into());
        let folder = in_cache(cache)?;
        let name = EntryName::parse(format!("{name:032x}.{ENDING}")).ok()?;
        let path = folder.join(&name);
        Some(Self { folder, path })
    }

    pub(crate) fn find(&self) -> Option<File> {
        let mut file = open_file(&self.path).ok()?;
        if !is_whole(&mut file).unwrap_or_default() {
            return None;
        }
        // Tells that it was used. Without that it only goes earlier.
        let _ = file.set_modified(SystemTime::now());
        Some(file)
    }

    pub(super) fn keep(&self, mut pdf: &File) -> io::Result<()> {
        let mut content = Vec::new();
        pdf.rewind()?;
        pdf.read_to_end(&mut content)?;
        pdf.rewind()?;
        own_file::save_cached(&self.path, &content)?;
        own_file::tidy_cached(&self.folder, ENDING, documents(), UNUSED)
    }
}

fn in_cache(cache: &AbsPath) -> Option<AbsPath> {
    Some(cache.join(&EntryName::parse("documents").ok()?))
}

/// Forgets the pages of all documents. The documents themselves are not touched, and their
/// pages are made again when somebody looks at them. Blocks.
///
/// # Errors
///
/// Fails when the cache cannot be read.
pub fn forget_documents() -> io::Result<()> {
    cache_folder().map_or(Ok(()), |cache| forget_in(&cache))
}

fn forget_in(cache: &AbsPath) -> io::Result<()> {
    let Some(folder) = in_cache(cache) else {
        return Ok(());
    };
    match own_file::tidy_cached(&folder, ENDING, 0, Duration::ZERO) {
        // Nothing was ever kept.
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// After a power cut there may be only a part of it.
fn is_whole(file: &mut File) -> io::Result<bool> {
    let mut end = Vec::new();
    let length = file.seek(SeekFrom::End(0))?;
    file.seek(SeekFrom::Start(length.saturating_sub(64)))?;
    file.read_to_end(&mut end)?;
    file.rewind()?;
    Ok(end.windows(5).any(|it| it == b"%%EOF"))
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Tree;

    use super::*;

    #[test]
    fn forgetting_removes_only_what_is_ours() {
        let tree = Tree::new(&[]);
        forget_in(&tree.path()).unwrap();
        tree.write("documents/1.pdf", "pages");
        tree.write("documents/note.txt", "of somebody else");
        forget_in(&tree.path()).unwrap();
        assert!(!tree.at("documents/1.pdf").exists());
        assert!(tree.at("documents/note.txt").exists());
    }
}
