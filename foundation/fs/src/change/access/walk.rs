//! Goes from file to file, and from folder to folder through what it has opened.
//!
//! The order matters for a folder. If we can look into it now, what is in it comes
//! first, since the change may close it. If we cannot, the folder comes first, since the
//! change may open it. Either way nothing gets a permission that nobody asked for, not
//! even for a moment.

use std::ffi::{OsStr, OsString};
use std::ops::ControlFlow;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStrExt as _;

use onyx_core::{AbsPath, AccessEdit, AccessRules, EntryName, NonEmpty, PermissionsEdit};
use rustix::fs::{AtFlags, CWD, Dir, FileType, Mode, OFlags, Stat, fstat, openat, statat};

use super::one::{access, apply, described, identity};
use super::target::Target;
use super::{AccessChange, AccessReport};
use crate::change::ChangeError;

pub(super) fn change(
    items: &NonEmpty<AbsPath>,
    edit: &AccessEdit,
    each: &mut dyn FnMut(&AbsPath) -> ControlFlow<()>,
) -> AccessReport {
    let mut work = Work {
        edit,
        each,
        volume: None,
        report: AccessReport::default(),
    };
    for item in items.iter() {
        work.volume = None;
        let flow = match open_around(item) {
            Ok((folder, name)) => work.entry(folder.as_fd(), &name, item, edit.chosen),
            Err(error) => work.failed(item, error),
        };
        if flow.is_break() {
            work.report.stopped = true;
            break;
        }
    }
    work.report
}

pub(super) fn restore(change: &AccessChange) -> Result<AccessChange, ChangeError> {
    let (folder, name) = open_around(&change.path)?;
    let target = Target::find(folder.as_fd(), &name)?;
    let found = target.look()?;
    if identity(&found) != change.identity || access(&found) != change.after {
        return Err(ChangeError::Changed);
    }
    let wanted = change.before;
    let edit = PermissionsEdit::exactly(wanted.permissions);
    let (done, error) = apply(&target, &found, edit, Some(wanted.user), Some(wanted.group));
    match (done, error) {
        // Half of it would be hard to explain, but it must not be kept secret.
        (_, Some(error)) => Err(error),
        (Some(after), None) => Ok(described(&change.path, &found, after)),
        (None, None) => Ok(described(&change.path, &found, change.after)),
    }
}

struct Work<'a> {
    edit: &'a AccessEdit,
    each: &'a mut dyn FnMut(&AbsPath) -> ControlFlow<()>,
    /// The volume of the chosen item. `None` until that was looked at.
    volume: Option<u64>,
    report: AccessReport,
}

impl Work<'_> {
    fn failed(&mut self, path: &AbsPath, error: ChangeError) -> ControlFlow<()> {
        self.report.failed.push((path.clone(), error));
        ControlFlow::Continue(())
    }

    fn has_just_failed(&self, path: &AbsPath) -> bool {
        let last = self.report.failed.last();
        last.is_some_and(|(failed, _)| failed == path)
    }

    /// Changes one entry of an open folder. `path` is only for the report.
    fn entry(
        &mut self,
        folder: BorrowedFd<'_>,
        name: &OsStr,
        path: &AbsPath,
        rules: AccessRules,
    ) -> ControlFlow<()> {
        (self.each)(path)?;
        let found = Target::find(folder, name).and_then(|target| {
            let found = target.look()?;
            Ok((target, found))
        });
        let (target, found) = match found {
            Ok(found) => found,
            Err(error) => return self.failed(path, error.into()),
        };
        let (volume, _) = identity(&found);
        let chosen = self.volume.is_none();
        if *self.volume.get_or_insert(volume) != volume {
            return self.failed(path, ChangeError::OtherVolume);
        }
        match FileType::from_raw_mode(found.st_mode) {
            FileType::Symlink if chosen => self.failed(path, ChangeError::Link),
            FileType::Symlink => ControlFlow::Continue(()),
            FileType::Directory => {
                let Some(inside) = self.edit.inside else {
                    self.apply(&target, &found, path, rules.folders);
                    return ControlFlow::Continue(());
                };
                let opened = match open_inside(folder, name, &found) {
                    Ok(opened) => opened,
                    Err(ChangeError::Denied) => {
                        // Perhaps we may look into it afterwards.
                        self.apply(&target, &found, path, rules.folders);
                        return match open_inside(folder, name, &found) {
                            Ok(opened) => self.folder(&opened, path, inside),
                            // The reason was told already if it stayed as it was.
                            Err(_) if self.has_just_failed(path) => ControlFlow::Continue(()),
                            Err(error) => self.failed(path, error),
                        };
                    }
                    Err(error) => return self.failed(path, error),
                };
                self.folder(&opened, path, inside)?;
                self.apply(&target, &found, path, rules.folders);
                ControlFlow::Continue(())
            }
            FileType::RegularFile
            | FileType::Fifo
            | FileType::Socket
            | FileType::CharacterDevice
            | FileType::BlockDevice
            | FileType::Unknown => {
                self.apply(&target, &found, path, rules.files);
                ControlFlow::Continue(())
            }
        }
    }

    /// Changes everything in an open folder.
    fn folder(&mut self, folder: &OwnedFd, path: &AbsPath, rules: AccessRules) -> ControlFlow<()> {
        // Collected first, so that no second handle stays open for each folder.
        let names = match names(folder) {
            Ok(names) => names,
            Err(error) => return self.failed(path, error),
        };
        for name in names {
            self.entry(folder.as_fd(), name.as_os_str(), &path.join(&name), rules)?;
        }
        ControlFlow::Continue(())
    }

    fn apply(&mut self, target: &Target, found: &Stat, path: &AbsPath, edit: PermissionsEdit) {
        let (done, error) = apply(target, found, edit, self.edit.user, self.edit.group);
        if let Some(after) = done {
            self.report.changed.push(described(path, found, after));
        }
        if let Some(error) = error {
            self.report.failed.push((path.clone(), error));
        }
    }
}

/// The folder around something, opened, and the name in it. The root of the system has
/// neither, and stands for itself.
fn open_around(path: &AbsPath) -> Result<(OwnedFd, OsString), ChangeError> {
    let (folder, name) = match (path.parent(), path.name()) {
        (Some(folder), Some(name)) => (folder, name.as_os_str().to_owned()),
        _ => (path.clone(), ".".into()),
    };
    // Looking up a name needs no right to list the folder, but opening it does, except
    // on Linux.
    #[cfg(target_os = "linux")]
    let access = OFlags::PATH;
    #[cfg(not(target_os = "linux"))]
    let access = OFlags::RDONLY;
    let flags = access | OFlags::DIRECTORY | OFlags::CLOEXEC;
    Ok((openat(CWD, folder.as_path(), flags, Mode::empty())?, name))
}

/// Opens the folder that was found, and only that one. Fails with `Denied` if what is in
/// it could not be reached.
fn open_inside(folder: BorrowedFd<'_>, name: &OsStr, found: &Stat) -> Result<OwnedFd, ChangeError> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let opened = openat(folder, name, flags, Mode::empty())?;
    if identity(&fstat(&opened)?) != identity(found) {
        return Err(ChangeError::Changed);
    }
    // Listing names and reaching them are two permissions.
    statat(&opened, ".", AtFlags::empty())?;
    Ok(opened)
}

fn names(folder: &OwnedFd) -> Result<Vec<EntryName>, ChangeError> {
    let mut names = Vec::new();
    for entry in Dir::read_from(folder)? {
        // Neither `.` nor `..` is a name.
        if let Ok(name) = EntryName::parse(OsStr::from_bytes(entry?.file_name().to_bytes())) {
            names.push(name);
        }
    }
    Ok(names)
}
