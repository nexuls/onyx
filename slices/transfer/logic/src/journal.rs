//! [`Journal`]: what a job has changed, so that it can be taken back.

use onyx_core::AbsPath;
use onyx_fs::{AccessChange, Stamp, TrashedItem};

/// One step that can be taken back.
#[derive(Clone, Debug)]
pub(crate) enum Change {
    /// Something lies elsewhere now, or has another name.
    Moved {
        from: AbsPath,
        to: AbsPath,
        /// What it looked like after.
        stamp: Stamp,
    },
    /// Something is there that was not. Taken back by moving it to the trash.
    Created { path: AbsPath, stamp: Stamp },
    /// Something is in the trash.
    Trashed(TrashedItem),
    /// An empty folder is gone.
    FolderRemoved(AbsPath),
    /// Something has other permissions or another owner.
    Access(AccessChange),
}

/// What a job has changed, in order.
#[derive(Clone, Debug, Default)]
pub struct Journal(pub(crate) Vec<Change>);

impl Journal {
    /// Whether there is nothing to take back.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// What lies elsewhere now or has another name, as the old and the new path.
    pub fn moves(&self) -> impl Iterator<Item = (&AbsPath, &AbsPath)> {
        self.0.iter().filter_map(|change| match change {
            Change::Moved { from, to, .. } => Some((from, to)),
            Change::Created { .. }
            | Change::Trashed(_)
            | Change::FolderRemoved(_)
            | Change::Access(_) => None,
        })
    }

    pub(crate) fn created(&mut self, path: &AbsPath) {
        // Without a stamp nothing could tell later whether it is still the same.
        if let Ok(stamp) = Stamp::of(path) {
            let path = path.clone();
            self.0.push(Change::Created { path, stamp });
        }
    }

    pub(crate) fn moved(&mut self, from: &AbsPath, to: &AbsPath) {
        if let Ok(stamp) = Stamp::of(to) {
            let (from, to) = (from.clone(), to.clone());
            self.0.push(Change::Moved { from, to, stamp });
        }
    }
}
