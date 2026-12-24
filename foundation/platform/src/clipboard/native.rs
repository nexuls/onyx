//! The clipboard of X11, Windows and macOS, through the `arboard` library.

use arboard::{Clipboard, Error};
use onyx_core::{AbsPath, NonEmpty};

use super::{ClipboardError, FileClip};

/// The connection, made when it is first needed. On X11 it has to stay open,
/// because the app that copied hands out the content.
#[derive(Default)]
pub(super) struct Native(Option<Clipboard>);

impl From<Error> for ClipboardError {
    fn from(error: Error) -> Self {
        Self(error.to_string())
    }
}

impl Native {
    fn open(&mut self) -> Result<&mut Clipboard, ClipboardError> {
        let open = match self.0.take() {
            Some(open) => open,
            None => Clipboard::new()?,
        };
        Ok(self.0.insert(open))
    }

    pub(super) fn write(&mut self, clip: &FileClip) -> Result<(), ClipboardError> {
        let paths: Vec<_> = clip.items.iter().map(AbsPath::as_path).collect();
        Ok(self.open()?.set().file_list(&paths)?)
    }

    pub(super) fn read(&mut self) -> Result<Option<NonEmpty<AbsPath>>, ClipboardError> {
        match self.open()?.get().file_list() {
            Ok(paths) => {
                let paths = paths.iter().filter_map(|path| AbsPath::parse(path).ok());
                Ok(NonEmpty::from_items(paths))
            }
            Err(Error::ContentNotAvailable) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    pub(super) fn clear(&mut self) {
        let cleared = self.open().and_then(|open| Ok(open.clear()?));
        if let Err(error) = cleared {
            log::warn!("{error}");
        }
    }
}
