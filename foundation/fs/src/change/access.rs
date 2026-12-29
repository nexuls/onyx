//! Changes permissions and owners, also of everything in a folder (PRP-02 to PRP-04).
//!
//! No content can be lost here, but a wrong step can lock somebody out of ten thousand
//! files. So every change is written down with what was there before, and
//! [`restore_access`] puts exactly that back.
//!
//! - Links are never followed. Those inside of a folder are passed over, since they have
//!   no permissions of their own.
//! - Only one volume is touched. A drive that is mounted inside is reported.
//! - What the system made of the change is read back. Some drives accept a change and
//!   ignore it.

use std::ops::ControlFlow;

use onyx_core::{AbsPath, Access, AccessEdit, NonEmpty};

use super::ChangeError;

#[cfg(unix)]
mod one;
#[cfg(unix)]
mod target;
#[cfg(unix)]
mod walk;

/// What one file was allowed before and after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessChange {
    /// Which file or folder.
    pub path: AbsPath,
    /// What to go back to.
    pub before: Access,
    /// What it has now.
    pub after: Access,
    /// The volume and the number of the file on it, to know it again.
    #[cfg_attr(not(unix), allow(dead_code, reason = "nothing is changed there yet"))]
    identity: (u64, u64),
}

/// What came of changing permissions.
#[derive(Debug, Default)]
pub struct AccessReport {
    /// What is different now, in the order in which it happened.
    pub changed: Vec<AccessChange>,
    /// What is not as it was wanted, and why.
    pub failed: Vec<(AbsPath, ChangeError)>,
    /// Whether `each` ended the work.
    pub stopped: bool,
}

/// Changes who may do what with these items, and with what is in them if the edit says
/// so. `each` is called before every one and may stop the work.
#[cfg(unix)]
pub fn change_access(
    items: &NonEmpty<AbsPath>,
    edit: &AccessEdit,
    each: &mut dyn FnMut(&AbsPath) -> ControlFlow<()>,
) -> AccessReport {
    walk::change(items, edit, each)
}

/// Puts back what a change found, if the file still has what the change gave it.
///
/// # Errors
///
/// Fails when the file is another one, was changed since, or the system refuses.
#[cfg(unix)]
pub fn restore_access(change: &AccessChange) -> Result<AccessChange, ChangeError> {
    walk::restore(change)
}

/// Windows has lists of who may do what, which are not supported yet (PRP-08).
#[cfg(not(unix))]
#[must_use]
pub fn change_access(
    items: &NonEmpty<AbsPath>,
    _: &AccessEdit,
    _: &mut dyn FnMut(&AbsPath) -> ControlFlow<()>,
) -> AccessReport {
    let failed = items.iter().map(|item| (item.clone(), unsupported()));
    AccessReport {
        failed: failed.collect(),
        ..AccessReport::default()
    }
}

/// Nothing was changed, so nothing can be put back.
///
/// # Errors
///
/// Always fails on this system.
#[cfg(not(unix))]
pub fn restore_access(_: &AccessChange) -> Result<AccessChange, ChangeError> {
    Err(unsupported())
}

#[cfg(not(unix))]
fn unsupported() -> ChangeError {
    std::io::Error::from(std::io::ErrorKind::Unsupported).into()
}

#[cfg(test)]
#[cfg(unix)]
mod tests;
