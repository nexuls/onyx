//! Removes things from the trash for good.

use std::fs;
use std::ops::ControlFlow;

use super::TrashedItem;
use crate::change::{ChangeError, ConfirmedDelete, Deleted, Stamp, delete};
use crate::trash::ConfirmedErase;

/// Deletes exactly the confirmed items, each only if it is still the one the
/// user saw. What failed is named by where it was before. `each` is called after
/// every file and may stop the work.
pub fn erase(confirmed: &ConfirmedErase, each: &mut dyn FnMut() -> ControlFlow<()>) -> Deleted {
    let mut erased = Deleted::default();
    for item in confirmed.items().iter() {
        if let Err(error) = item.still_there() {
            erased.failed.push((item.original.clone(), error));
            continue;
        }
        let file = onyx_core::NonEmpty::one(item.file.clone());
        let deleted = delete(&ConfirmedDelete::by_the_user(file), each);
        erased.count += deleted.count;
        let mut stopped = false;
        for (path, error) in deleted.failed {
            stopped |= matches!(error, ChangeError::Stopped);
            erased.failed.push((item.called(&path), error));
        }
        // As long as something is left, it can still be put back.
        if fs::symlink_metadata(item.file.as_path()).is_err() {
            // Harmless when it stays: nothing lists it without its file.
            let _ = fs::remove_file(item.info.as_path());
        }
        if stopped {
            break;
        }
    }
    erased
}

impl TrashedItem {
    /// Whether it can be put back or erased.
    ///
    /// # Errors
    ///
    /// Fails if it is gone, or another one has taken its name in the trash.
    pub fn still_there(&self) -> Result<(), ChangeError> {
        if Stamp::of(&self.file)?.is_unchanged(&self.stamp) {
            Ok(())
        } else {
            Err(ChangeError::Missing)
        }
    }

    /// The path that a file inside it had before.
    fn called(&self, path: &onyx_core::AbsPath) -> onyx_core::AbsPath {
        let inside = path.as_path().strip_prefix(self.file.as_path());
        let inside = inside.ok().filter(|inside| inside.iter().next().is_some());
        inside
            .and_then(|inside| onyx_core::AbsPath::parse(self.original.as_path().join(inside)).ok())
            .unwrap_or_else(|| self.original.clone())
    }
}

#[cfg(test)]
#[path = "tests/erase.rs"]
mod tests;
