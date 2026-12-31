//! Copies one thing to a name that is free, with everything in it.

use std::ops::ControlFlow;

use onyx_core::{AbsPath, EntryKind};
use onyx_fs::{ChangeError, Copying, Stamp, copy_file, copy_link, read_folder};

use super::place::{Placed, Trip, Way};
use super::{Cancelled, Carried, Engine, Step, kind_of};
use crate::Reason;

impl Engine<'_> {
    /// Removes the sources of finished copies. Returns whether all are gone.
    pub(super) fn remove_carried(&mut self) -> Step<bool> {
        let mut all = true;
        for carried in std::mem::take(&mut self.carried) {
            let (path, removed) = match carried {
                Carried::Folder(path) => {
                    let removed = onyx_fs::remove_empty_folder(&path);
                    (path, removed)
                }
                Carried::Item(original) => {
                    let path = original.path().clone();
                    (path, original.remove(&mut || self.worker.go_on()))
                }
            };
            match removed {
                Ok(()) => {}
                Err(ChangeError::Stopped) => return Err(Cancelled),
                Err(error) => {
                    self.report.problem(&path, error);
                    all = false;
                }
            }
        }
        Ok(all)
    }

    pub(super) fn copy_one(
        &mut self,
        from: &AbsPath,
        to: &AbsPath,
        trip: Trip,
    ) -> Step<Result<(), ChangeError>> {
        let copying = match trip.way {
            Way::Carry => Copying::ToRemove,
            Way::Copy | Way::Rename | Way::HandOver => Copying::ToKeep,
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
            self.carried.extend(copied.original.map(Carried::Item));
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
        // Looked at first, so that nothing is made for a folder that is gone.
        let created = Stamp::of(from).and_then(|_| onyx_fs::create_folder(to));
        if let Err(error) = created {
            return Ok(Err(error));
        }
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
            self.carried.push(Carried::Folder(from.clone()));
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
                // What was made here goes away by itself.
                let way = if trip.way == Way::HandOver {
                    Way::Copy
                } else {
                    Way::Carry
                };
                self.place(&source, to, &name, Trip { way, ..trip })?;
            }
        }
        Ok(())
    }
}
