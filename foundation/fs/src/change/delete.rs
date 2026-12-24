//! Removes files for good.
//!
//! The usual way to delete is the trash. This one needs a [`ConfirmedDelete`],
//! which only an answer of the user should lead to.

#![allow(
    clippy::disallowed_methods,
    reason = "this module is the safe way to do this"
)]

use std::fs;
use std::ops::ControlFlow;

use onyx_core::{AbsPath, NonEmpty};

use super::{ChangeError, Stamp};

#[cfg(unix)]
mod tree;

/// The user was asked, and wants exactly these gone for good.
#[derive(Debug)]
pub struct ConfirmedDelete(NonEmpty<AbsPath>);

impl ConfirmedDelete {
    /// Call this only where the user has just said yes to a question that names
    /// or counts these items.
    #[must_use]
    pub const fn by_the_user(items: NonEmpty<AbsPath>) -> Self {
        Self(items)
    }

    /// What will be deleted.
    #[must_use]
    pub const fn items(&self) -> &NonEmpty<AbsPath> {
        &self.0
    }
}

/// What came of deleting.
#[derive(Debug, Default)]
pub struct Deleted {
    /// How many files, links and folders are gone.
    pub count: u64,
    /// What is still there, and why.
    pub failed: Vec<(AbsPath, ChangeError)>,
}

/// Deletes for good, with everything inside. Links are removed, never what they
/// lead to, and so are only things on the volume where an item lies. `each` is
/// called after every one and may stop the work.
pub fn delete(confirmed: &ConfirmedDelete, each: &mut dyn FnMut() -> ControlFlow<()>) -> Deleted {
    let mut deleted = Deleted::default();
    for item in confirmed.items().iter() {
        if delete_item(item, &mut deleted, each).is_break() {
            deleted.failed.push((item.clone(), ChangeError::Stopped));
            break;
        }
    }
    deleted
}

#[cfg(unix)]
use tree::delete_item;

#[cfg(not(unix))]
fn delete_item(
    item: &AbsPath,
    deleted: &mut Deleted,
    each: &mut dyn FnMut() -> ControlFlow<()>,
) -> ControlFlow<()> {
    // The standard library does not follow links here either.
    let removed = fs::symlink_metadata(item.as_path()).and_then(|metadata| {
        if metadata.is_dir() {
            fs::remove_dir_all(item.as_path())
        } else {
            fs::remove_file(item.as_path())
        }
    });
    match removed {
        Ok(()) => deleted.count += 1,
        Err(error) => deleted.failed.push((item.clone(), error.into())),
    }
    each()
}

/// Removes a file or link that was copied to another volume, but only if it is
/// still the one that was copied.
///
/// # Errors
///
/// Fails when it has changed, or the system refuses.
pub fn remove_moved_file(path: &AbsPath, copied: &Stamp) -> Result<(), ChangeError> {
    if !Stamp::of(path)?.is_unchanged(copied) || copied.is_folder() {
        return Err(ChangeError::Changed);
    }
    Ok(fs::remove_file(path.as_path())?)
}

/// Removes a folder that is empty, as after everything in it was moved.
///
/// # Errors
///
/// Fails when something is in it, or the system refuses.
pub fn remove_empty_folder(path: &AbsPath) -> Result<(), ChangeError> {
    Ok(fs::remove_dir(path.as_path())?)
}

#[cfg(test)]
mod tests;
