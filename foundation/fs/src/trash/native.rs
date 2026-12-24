//! The trash of Windows and macOS. Nothing in it can be found again from here,
//! so undo has to leave it to the user.

use onyx_core::AbsPath;

use crate::change::{ChangeError, Stamp};

/// The trash of the system.
#[derive(Clone, Debug)]
pub struct Trash;

/// Something in the trash that can be put back. There is none here.
#[derive(Clone, Debug)]
pub enum TrashedItem {}

impl Trash {
    /// The folder is only needed on Linux.
    #[must_use]
    pub fn new(_: Option<AbsPath>) -> Self {
        Self
    }

    /// Moves something to the trash. Returns how to put it back, if that is
    /// possible.
    ///
    /// # Errors
    ///
    /// Fails when the system refuses. The item is then where it was.
    pub fn put(&self, item: &AbsPath) -> Result<Option<TrashedItem>, ChangeError> {
        Stamp::of(item)?;
        match trash::delete(item.as_path()) {
            Ok(()) => Ok(None),
            Err(error) => Err(ChangeError::Io(std::io::Error::other(error))),
        }
    }
}

impl TrashedItem {
    /// Where it was.
    #[must_use]
    pub const fn original(&self) -> &AbsPath {
        match *self {}
    }

    /// Puts it back.
    ///
    /// # Errors
    ///
    /// Never called, since there is no such item.
    pub const fn restore(&self) -> Result<(), ChangeError> {
        match *self {}
    }
}
