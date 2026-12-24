//! Copies one thing to a name that is free, with everything in it.

use std::ops::ControlFlow;

use onyx_core::{AbsPath, EntryKind};
use onyx_fs::{ChangeError, Copying, Stamp, copy_file, copy_link, read_folder};

use super::place::{Placed, Trip, Way};
use super::{Cancelled, Engine, Step, kind_of};
use crate::Reason;

impl Engine<'_> {
    /// Removes the sources of finished copies. Returns whether all are gone.
    pub(super) fn remove_carried(&mut self) -> bool {
        let mut all = true;
        for (path, stamp) in std::mem::take(&mut self.carried) {
            let removed = if stamp.is_folder() {
                onyx_fs::remove_empty_folder(&path)
            } else {
                onyx_fs::remove_moved_file(&path, &stamp)
            };
            if let Err(error) = removed {
                self.report.problem(&path, error);
                all = false;
            }
        }
        all
    }

    pub(super) fn copy_one(
        &mut self,
        from: &AbsPath,
        to: &AbsPath,
        trip: Trip,
    ) -> Step<Result<(), ChangeError>> {
        let copying = match trip.way {
            Way::Carry => Copying::ToRemove,
            Way::Copy | Way::Rename => Copying::ToKeep,
        };
        let copied = match kind_of(from) {
            None => Err(ChangeError::Missing),
            Some(EntryKind::Folder) => return self.copy_folder(from, to, trip),
            Some(EntryKind::File { .. }) => copy_file(from, to, copying, &mut |bytes| {
                self.progress(from, |progress| progress.done.bytes += bytes);
                self.worker.go_on()
            }),
            Some(EntryKind::Link(_)) => copy_link(from, to),
            Some(EntryKind::Special) => Err(ChangeError::Special),
            Some(EntryKind::Unreadable) => Err(ChangeError::Denied),
        };
        let copied = match copied {
            Ok(copied) => copied,
            Err(ChangeError::Stopped) => return Err(Cancelled),
            Err(error) => return Ok(Err(error)),
        };
        self.report.plainer += u64::from(!copied.kept_all);
        if trip.recorded {
            self.report.journal.created(to);
        }
        if trip.way == Way::Carry {
            self.carried.push((from.clone(), copied.source));
        }
        self.progress(from, |progress| progress.done.items += 1);
        Ok(Ok(()))
    }

    fn copy_folder(
        &mut self,
        from: &AbsPath,
        to: &AbsPath,
        trip: Trip,
    ) -> Step<Result<(), ChangeError>> {
        let created = Stamp::of(from).and_then(|stamp| {
            onyx_fs::create_folder(to)?;
            Ok(stamp)
        });
        let stamp = match created {
            Ok(stamp) => stamp,
            Err(error) => return Ok(Err(error)),
        };
        if trip.recorded {
            self.report.journal.created(to);
        }
        let inside = Trip {
            recorded: false,
            keep_both: false,
            ..trip
        };
        self.place_content(from, to, inside)?;
        self.report.plainer += u64::from(!onyx_fs::finish_folder(from, to));
        if trip.way == Way::Carry {
            // After its content, so that it is empty when its turn comes.
            self.carried.push((from.clone(), stamp));
        }
        self.progress(from, |progress| progress.done.items += 1);
        Ok(Ok(()))
    }

    pub(super) fn place_content(&mut self, from: &AbsPath, to: &AbsPath, trip: Trip) -> Step {
        let mut names = Vec::new();
        let read = read_folder(from, |entry| {
            names.push(entry.name);
            ControlFlow::Continue(())
        });
        if let Err(error) = read {
            self.report
                .problem(from, Reason::Unreadable(error.to_string()));
        }
        for name in names {
            let source = from.join(&name);
            let placed = self.place(&source, to, &name, trip)?;
            // Another drive is mounted in the folder.
            if placed == Placed::OnOtherVolume {
                let way = Way::Carry;
                self.place(&source, to, &name, Trip { way, ..trip })?;
            }
        }
        Ok(())
    }
}
