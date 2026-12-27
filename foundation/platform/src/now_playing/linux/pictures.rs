//! The picture of what is played. MPRIS wants its address, so it has to be a file.
//!
//! It lies in the folder that the system empties when the user logs out, and that nobody
//! else can read. Each one has another name, since desktops remember pictures by it.

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::NamedTempFile;

use crate::folders::from_env;

pub(super) struct Pictures {
    /// Without one there are no pictures.
    folder: Option<PathBuf>,
    /// The file goes when this does.
    shown: Option<(Arc<[u8]>, NamedTempFile)>,
}

impl Pictures {
    pub(super) fn new() -> Self {
        let folder = from_env("XDG_RUNTIME_DIR");
        Self::within(folder.map(|it| it.as_path().to_path_buf()))
    }

    const fn within(folder: Option<PathBuf>) -> Self {
        Self {
            folder,
            shown: None,
        }
    }

    /// Writes the picture, and removes the one before it.
    pub(super) fn put(&mut self, picture: Option<&Arc<[u8]>>) -> Option<PathBuf> {
        let is_same = match (&self.shown, picture) {
            (Some((shown, _)), Some(picture)) => Arc::ptr_eq(shown, picture),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        if !is_same {
            self.shown = picture.and_then(|picture| {
                let file = write(self.folder.as_ref()?, picture);
                let file =
                    file.inspect_err(|error| log::info!("the picture was not written: {error}"));
                Some((Arc::clone(picture), file.ok()?))
            });
        }
        self.shown
            .as_ref()
            .map(|(_, file)| file.path().to_path_buf())
    }
}

fn write(folder: &Path, picture: &[u8]) -> io::Result<NamedTempFile> {
    let mut file = tempfile::Builder::new()
        .prefix("onyx-playing-")
        .suffix(".png")
        .tempfile_in(folder)?;
    file.write_all(picture)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn only_the_last_picture_stays_until_the_end() {
        let folder = tempfile::tempdir().unwrap();
        let mut pictures = Pictures::within(Some(folder.path().to_path_buf()));
        let (one, two): (Arc<[u8]>, Arc<[u8]>) = (Arc::from(*b"one"), Arc::from(*b"two"));
        let first = pictures.put(Some(&one)).unwrap();
        assert_eq!(pictures.put(Some(&one)), Some(first.clone()));
        let second = pictures.put(Some(&two)).unwrap();
        assert!(!first.exists() && first != second);
        assert_eq!(fs::read(&second).unwrap(), b"two");
        drop(pictures);
        assert!(!second.exists());
    }
}
