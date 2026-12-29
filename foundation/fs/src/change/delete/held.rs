//! Deletes a folder with everything in it, on Windows.
//!
//! Each folder is held open while we are in it, and nobody else may rename or delete it
//! during that time. Otherwise another program could put a link in its place at the right
//! moment, and we would delete what it leads to.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::ops::ControlFlow;
use std::os::windows::fs::{FileTypeExt as _, OpenOptionsExt as _};

use onyx_core::{AbsPath, EntryName};

use super::Deleted;
use crate::change::ChangeError;

/// Others may read and write, but not delete or rename: `FILE_SHARE_READ` and `_WRITE`.
const HELD: u32 = 0x1 | 0x2;
/// Needed to open a folder at all: `FILE_FLAG_BACKUP_SEMANTICS`.
const FOLDER: u32 = 0x0200_0000;
/// Opens a link itself, not what it leads to: `FILE_FLAG_OPEN_REPARSE_POINT`.
const NO_FOLLOW: u32 = 0x0020_0000;

pub(super) fn delete_item(
    item: &AbsPath,
    deleted: &mut Deleted,
    each: &mut dyn FnMut() -> ControlFlow<()>,
) -> ControlFlow<()> {
    let failures = deleted.failed.len();
    match remove(item, deleted, each) {
        Ok(ControlFlow::Break(())) => return ControlFlow::Break(()),
        Ok(ControlFlow::Continue(())) => deleted.count += 1,
        // A folder that is not empty because something in it failed needs no line of its
        // own.
        Err(ChangeError::Exists) if deleted.failed.len() > failures => {}
        Err(error) => deleted.failed.push((item.clone(), error)),
    }
    each()
}

fn remove(
    item: &AbsPath,
    deleted: &mut Deleted,
    each: &mut dyn FnMut() -> ControlFlow<()>,
) -> Result<ControlFlow<()>, ChangeError> {
    let path = item.as_path();
    let kind = fs::symlink_metadata(path)?.file_type();
    if kind.is_symlink_dir() {
        // Removes the link. Of a folder that came in its place, only an empty one.
        fs::remove_dir(path)?;
        return Ok(ControlFlow::Continue(()));
    }
    if !kind.is_dir() {
        fs::remove_file(path)?;
        return Ok(ControlFlow::Continue(()));
    }
    let held = hold(item)?;
    // Collected first, because deleting while listing may skip entries.
    let names = fs::read_dir(path)?.map(|entry| entry.map(|entry| entry.file_name()));
    for name in names.collect::<io::Result<Vec<_>>>()? {
        // A name that we cannot use stays, and then so does the folder.
        let Ok(name) = EntryName::parse(name) else {
            continue;
        };
        if delete_item(&item.join(&name), deleted, each).is_break() {
            return Ok(ControlFlow::Break(()));
        }
    }
    drop(held);
    fs::remove_dir(path)?;
    Ok(ControlFlow::Continue(()))
}

/// Keeps a folder in its place until the file is dropped.
fn hold(folder: &AbsPath) -> Result<File, ChangeError> {
    let held = OpenOptions::new()
        .read(true)
        .share_mode(HELD)
        .custom_flags(FOLDER | NO_FOLLOW)
        .open(folder.as_path())?;
    // Somebody may have been faster.
    if !held.metadata()?.is_dir() {
        return Err(ChangeError::Changed);
    }
    Ok(held)
}
