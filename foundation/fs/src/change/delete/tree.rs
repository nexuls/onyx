//! Deletes a folder with everything in it.
//!
//! Every step goes through the folder that was opened before, not through a
//! path. Otherwise another program could put a link in place of a folder at the
//! right moment, and we would delete what it leads to.

use std::ffi::OsStr;
use std::ops::ControlFlow;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::ffi::OsStrExt as _;

use onyx_core::{AbsPath, EntryName};
use rustix::fs::{AtFlags, CWD, Dir, FileType, Mode, OFlags, openat, statat, unlinkat};

use super::Deleted;
use crate::change::ChangeError;

pub(super) fn delete_item(
    item: &AbsPath,
    deleted: &mut Deleted,
    each: &mut dyn FnMut() -> ControlFlow<()>,
) -> ControlFlow<()> {
    let (Some(folder), Some(name)) = (item.parent(), item.name()) else {
        deleted.failed.push((item.clone(), ChangeError::Denied));
        return ControlFlow::Continue(());
    };
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let opened = openat(CWD, folder.as_path(), flags, Mode::empty());
    let opened = opened.and_then(|folder| {
        let volume = rustix::fs::fstat(&folder)?.st_dev;
        Ok((folder, volume))
    });
    match opened {
        Ok((folder, volume)) => Work {
            volume,
            deleted,
            each,
        }
        .entry(folder.as_fd(), &name, item),
        Err(error) => {
            deleted.failed.push((item.clone(), error.into()));
            ControlFlow::Continue(())
        }
    }
}

struct Work<'a> {
    /// The volume of the item. A drive that is mounted inside is not touched.
    volume: rustix::fs::Dev,
    deleted: &'a mut Deleted,
    each: &'a mut dyn FnMut() -> ControlFlow<()>,
}

impl Work<'_> {
    /// Deletes one entry of an open folder. `path` is only for the report.
    fn entry(
        &mut self,
        folder: BorrowedFd<'_>,
        name: &EntryName,
        path: &AbsPath,
    ) -> ControlFlow<()> {
        let failures = self.deleted.failed.len();
        let removed = self.remove(folder, name, path);
        match removed {
            Ok(ControlFlow::Break(())) => return ControlFlow::Break(()),
            Ok(ControlFlow::Continue(())) => self.deleted.count += 1,
            // A folder that is not empty because something in it failed needs no
            // line of its own.
            Err(ChangeError::Exists) if self.deleted.failed.len() > failures => {}
            Err(error) => self.deleted.failed.push((path.clone(), error)),
        }
        (self.each)()
    }

    fn remove(
        &mut self,
        folder: BorrowedFd<'_>,
        name: &EntryName,
        path: &AbsPath,
    ) -> Result<ControlFlow<()>, ChangeError> {
        let found = statat(folder, name.as_os_str(), AtFlags::SYMLINK_NOFOLLOW)?;
        if FileType::from_raw_mode(found.st_mode) != FileType::Directory {
            unlinkat(folder, name.as_os_str(), AtFlags::empty())?;
            return Ok(ControlFlow::Continue(()));
        }
        if found.st_dev != self.volume {
            return Err(ChangeError::OtherVolume);
        }
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let inside = openat(folder, name.as_os_str(), flags, Mode::empty())?;
        // Collected first, because deleting while listing may skip entries.
        let names: Vec<_> = Dir::read_from(&inside)?
            .filter_map(|entry| match entry {
                // Neither `.` nor `..` is a name.
                Ok(entry) => EntryName::parse(OsStr::from_bytes(entry.file_name().to_bytes()))
                    .ok()
                    .map(Ok),
                Err(error) => Some(Err(error)),
            })
            .collect::<Result<_, _>>()?;
        for name in names {
            if self
                .entry(inside.as_fd(), &name, &path.join(&name))
                .is_break()
            {
                return Ok(ControlFlow::Break(()));
            }
        }
        unlinkat(folder, name.as_os_str(), AtFlags::REMOVEDIR)?;
        Ok(ControlFlow::Continue(()))
    }
}
