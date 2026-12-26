//! Moves things to the trash, back out of it, and out of existence.

use onyx_core::{AbsPath, NonEmpty};
use onyx_fs::{ChangeError, ConfirmedDelete, ConfirmedErase, Deleted, TrashedItem};

use super::{Cancelled, Engine, Step};
use crate::journal::Change;

impl Engine<'_> {
    /// For work that is one step for each item, whatever is in it.
    pub(super) fn expect(&mut self, count: usize, first: &AbsPath) {
        self.progress(first, |progress| {
            progress.total.items = count as u64;
            progress.counted = true;
        });
    }

    pub(super) fn throw_away(&mut self, items: &NonEmpty<AbsPath>) -> Step {
        self.expect(items.count(), items.first());
        for item in items.iter() {
            self.go_on()?;
            self.trash_one(item);
            self.progress(item, |progress| progress.done.items += 1);
        }
        Ok(())
    }

    /// Returns whether it is in the trash now.
    pub(super) fn trash_one(&mut self, item: &AbsPath) -> bool {
        match self.trash.put(item) {
            Ok(trashed) => {
                let trashed = trashed.map(Change::Trashed);
                self.report.journal.0.extend(trashed);
                true
            }
            Err(error) => {
                self.report.problem(item, error);
                false
            }
        }
    }

    /// Folders come before what was in them, if both are to be restored.
    pub(super) fn restore(&mut self, items: &NonEmpty<TrashedItem>) -> Step {
        self.expect(items.count(), items.first().original());
        let mut items: Vec<_> = items.iter().collect();
        items.sort_by_key(|item| item.original());
        for item in items {
            self.go_on()?;
            self.restore_one(item);
            self.progress(item.original(), |progress| progress.done.items += 1);
        }
        Ok(())
    }

    /// Puts one item back. Undoing that throws it away again.
    pub(super) fn restore_one(&mut self, item: &TrashedItem) {
        let original = item.original();
        let restored = item.still_there().and_then(|()| {
            self.folders_around(original)?;
            item.restore()
        });
        match restored {
            Ok(()) => {
                self.report.journal.created(original);
                self.report.results.push(original.clone());
            }
            Err(error) => self.report.problem(original, error),
        }
    }

    /// Its folder may have been deleted as well.
    fn folders_around(&mut self, path: &AbsPath) -> Result<(), ChangeError> {
        let Some(folder) = path.parent() else {
            return Ok(());
        };
        match onyx_fs::create_folder(&folder) {
            Ok(()) => self.report.journal.created(&folder),
            Err(ChangeError::Missing) => {
                self.folders_around(&folder)?;
                onyx_fs::create_folder(&folder)?;
                self.report.journal.created(&folder);
            }
            // It is there, or whatever is wrong will show when it is used.
            Err(_) => {}
        }
        Ok(())
    }

    pub(super) fn delete(&mut self, confirmed: &ConfirmedDelete) -> Step {
        self.count(confirmed.items().iter())?;
        let first = confirmed.items().first().clone();
        let deleted = onyx_fs::delete(confirmed, &mut || {
            self.progress(&first, |progress| progress.done.items += 1);
            self.worker.go_on()
        });
        self.note(deleted)
    }

    pub(super) fn erase(&mut self, confirmed: &ConfirmedErase) -> Step {
        let items = confirmed.items();
        self.count(items.iter().map(TrashedItem::place))?;
        let first = items.first().original().clone();
        let erased = onyx_fs::erase(confirmed, &mut || {
            self.progress(&first, |progress| progress.done.items += 1);
            self.worker.go_on()
        });
        self.note(erased)
    }

    /// Reports what is still there after deleting.
    fn note(&mut self, deleted: Deleted) -> Step {
        let mut stopped = false;
        for (path, error) in deleted.failed {
            if matches!(error, ChangeError::Stopped) {
                stopped = true;
            } else {
                self.report.problem(&path, error);
            }
        }
        if stopped { Err(Cancelled) } else { Ok(()) }
    }
}
