//! Changes who may do what with files, and takes that back.

use onyx_core::{AbsPath, AccessEdit, NonEmpty};
use onyx_fs::AccessChange;

use super::{Cancelled, Engine, Step};
use crate::Journal;
use crate::journal::Change;

impl Engine<'_> {
    pub(super) fn change_access(&mut self, items: &NonEmpty<AbsPath>, edit: &AccessEdit) -> Step {
        if edit.inside.is_some() {
            self.count(items.iter())?;
        } else {
            self.expect(items.count(), items.first());
        }
        // Told before each file, so the one before is finished then.
        let mut begun = false;
        let report = onyx_fs::change_access(items, edit, &mut |path| {
            self.progress(path, |progress| progress.done.items += u64::from(begun));
            begun = true;
            self.worker.go_on()
        });
        let changes = report.changed.into_iter().map(Change::Access);
        self.report.journal.0.extend(changes);
        for (path, error) in report.failed {
            self.report.problem(&path, error);
        }
        if report.stopped {
            return Err(Cancelled);
        }
        Ok(())
    }

    /// Such a job can have changed any number of files, so taking it back shows how far
    /// it is.
    pub(super) fn expect_access(&mut self, journal: &Journal) {
        let mut paths = journal.0.iter().filter_map(|change| match change {
            Change::Access(change) => Some(&change.path),
            Change::Moved { .. }
            | Change::Created { .. }
            | Change::Trashed(_)
            | Change::FolderRemoved(_) => None,
        });
        if let Some(first) = paths.next() {
            self.expect(1 + paths.count(), first);
        }
    }

    pub(super) fn restore_access(&mut self, change: &AccessChange) {
        match onyx_fs::restore_access(change) {
            Ok(back) => self.report.journal.0.push(Change::Access(back)),
            Err(error) => self.report.problem(&change.path, error),
        }
        self.progress(&change.path, |progress| progress.done.items += 1);
    }
}
