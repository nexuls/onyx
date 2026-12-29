//! The trash of Windows and macOS. Nothing in it can be found again from here,
//! so undo has to leave it to the user.

use std::ops::ControlFlow;

use onyx_core::AbsPath;

use super::{ConfirmedErase, TrashEntry};
use crate::FolderError;
use crate::change::{ChangeError, Deleted, Stamp};

/// The trash of the system.
#[derive(Clone, Debug)]
pub struct Trash;

/// Something in the trash that can be put back. There is none here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrashedItem {}

/// The trash of one volume. The system does not let us look into it.
#[derive(Clone, Debug)]
pub enum TrashFolder {}

impl Trash {
    /// Whether this system says what is in its trash.
    pub const CAN_BE_LISTED: bool = false;

    /// None, since the system does not show them.
    #[must_use]
    pub const fn folders(&self, _: &[AbsPath]) -> Vec<TrashFolder> {
        Vec::new()
    }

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

    /// Its place in the trash.
    #[must_use]
    pub const fn place(&self) -> &AbsPath {
        match *self {}
    }

    /// Whether it can be put back or erased.
    ///
    /// # Errors
    ///
    /// Never called, since there is no such item.
    pub const fn still_there(&self) -> Result<(), ChangeError> {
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

impl TrashFolder {
    /// The folder with the items themselves.
    #[must_use]
    pub const fn items(&self) -> Option<AbsPath> {
        match *self {}
    }

    /// Everything in it that can be put back.
    ///
    /// # Errors
    ///
    /// Never called, since there is no such folder.
    pub const fn list(&self) -> Result<Vec<TrashEntry>, FolderError> {
        match *self {}
    }
}

/// Removes items from the trash. There are none to remove here.
#[must_use]
pub fn erase(confirmed: &ConfirmedErase, _: &mut dyn FnMut() -> ControlFlow<()>) -> Deleted {
    match *confirmed.items().first() {}
}
