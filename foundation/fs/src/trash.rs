//! [`Trash`]: the trash of the system, where deleted files wait.
//!
//! On Linux Onyx keeps it itself, by the rules that all desktops share, because
//! undo has to know where each file went. Windows and macOS have a call for it,
//! which does not say.

#[cfg(all(unix, not(target_vendor = "apple")))]
mod freedesktop;
#[cfg(any(windows, target_vendor = "apple"))]
mod native;

#[cfg(all(unix, not(target_vendor = "apple")))]
pub use freedesktop::{Trash, TrashFolder, TrashedItem, erase};
#[cfg(any(windows, target_vendor = "apple"))]
pub use native::{Trash, TrashFolder, TrashedItem, erase};

use std::time::SystemTime;

use onyx_core::{Entry, NonEmpty};

/// Something in the trash, as it was when we last looked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashEntry {
    /// How to put it back.
    pub item: TrashedItem,
    /// What it is, under the name it had.
    pub entry: Entry,
    /// When it was deleted, if that was written down.
    pub deleted: Option<SystemTime>,
}

/// The user was asked, and wants exactly these gone from the trash for good.
#[derive(Debug)]
pub struct ConfirmedErase(NonEmpty<TrashedItem>);

impl ConfirmedErase {
    /// Call this only where the user has just said yes to a question that names
    /// or counts these items.
    #[must_use]
    pub const fn by_the_user(items: NonEmpty<TrashedItem>) -> Self {
        Self(items)
    }

    /// What will be erased.
    #[must_use]
    pub const fn items(&self) -> &NonEmpty<TrashedItem> {
        &self.0
    }
}
