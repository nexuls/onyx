//! Finds everything that goes into an archive, before any of it is read.

use std::ops::ControlFlow;
use std::path::PathBuf;
use std::time::SystemTime;

use onyx_core::{AbsPath, EntryKind, NonEmpty, Permissions};
use onyx_fs::{read_details, read_folder};

use super::Desk;

/// Something that goes into the archive.
pub(super) struct Thing {
    pub(super) path: AbsPath,
    /// Its place in the archive: names with `/` between them, as the system has them.
    pub(super) name: Vec<u8>,
    pub(super) what: What,
    pub(super) modified: Option<SystemTime>,
    pub(super) permissions: Option<Permissions>,
}

pub(super) enum What {
    /// So long when it was found.
    File(u64),
    Folder,
    /// It leads there, as it is written in the link.
    Link(PathBuf),
}

impl Thing {
    pub(super) const fn size(&self) -> u64 {
        match self.what {
            What::File(size) => size,
            What::Folder | What::Link(_) => 0,
        }
    }

    /// Its name for formats that know only text. Whatever is none is told, since the file
    /// will have another name when it comes out.
    pub(super) fn text(&self, desk: &Desk<'_>) -> String {
        String::from_utf8(self.name.clone()).unwrap_or_else(|_| {
            let name = String::from_utf8_lossy(&self.name).into_owned();
            desk.tell(format!(
                "“{name}” has this name in the archive, since its own is no text"
            ));
            name
        })
    }
}

/// The folder that all of these are in, perhaps not directly. Names in the archive begin
/// there, and so the same name in two folders does no harm.
#[must_use]
pub fn common_folder(items: &NonEmpty<AbsPath>) -> Option<AbsPath> {
    let mut folder = items.first().parent()?;
    for item in items.iter() {
        while !item.is_below(&folder) {
            folder = folder.parent()?;
        }
    }
    Some(folder)
}

/// What to call the archive, without its ending: like the only thing in it, or like the
/// folder of all of them.
#[must_use]
pub fn suggested_name(items: &NonEmpty<AbsPath>) -> String {
    let one = items.first();
    let name = if items.count() == 1 {
        // `v1.0` is a folder with a dot, and no file with the ending `0`.
        let is_folder = one.as_path().extension().is_none_or(|ending| {
            ending.is_empty() || ending.as_encoded_bytes()[0].is_ascii_digit()
        });
        let path = one.as_path();
        let stem = if is_folder {
            path.file_name()
        } else {
            path.file_stem()
        };
        stem.map(|name| name.to_string_lossy().into_owned())
    } else {
        let folder = common_folder(items).and_then(|folder| folder.name());
        folder.map(|name| name.as_os_str().to_string_lossy().into_owned())
    };
    name.unwrap_or_else(|| "Archive".into())
}

/// Everything there is in these, folders before what is in them. `None` if it was stopped.
pub(super) fn gather(
    items: &NonEmpty<AbsPath>,
    avoid: &AbsPath,
    desk: &Desk<'_>,
) -> Option<Vec<Thing>> {
    let base = common_folder(items);
    // What is in another one of them would come twice.
    let is_inside = |item: &AbsPath| items.iter().any(|other| item.is_below(other));
    let mut waiting: Vec<_> = items.iter().filter(|item| !is_inside(item)).collect();
    waiting.sort();
    waiting.dedup();
    let mut waiting: Vec<_> = waiting.into_iter().rev().cloned().collect();
    let mut things = Vec::new();
    while let Some(path) = waiting.pop() {
        desk.go_on().ok()?;
        if path == *avoid {
            continue;
        }
        let name = name_below(&path, base.as_ref());
        let shown = String::from_utf8_lossy(&name).into_owned();
        let details = match read_details(&path) {
            Ok(details) => details,
            Err(error) => {
                desk.left_out(&shown, error);
                continue;
            }
        };
        let what = match (details.entry.kind, details.target) {
            (_, Some(target)) => What::Link(target),
            (EntryKind::File { size }, None) => What::File(size.bytes()),
            (EntryKind::Folder, None) => What::Folder,
            (EntryKind::Special, None) => {
                desk.left_out(&shown, "it is a device or a pipe");
                continue;
            }
            (EntryKind::Unreadable | EntryKind::Link(_), None) => {
                desk.left_out(&shown, "it cannot be read");
                continue;
            }
        };
        if matches!(what, What::Folder) {
            let mut inside = Vec::new();
            let read = read_folder(&path, |entry| {
                inside.push(path.join(&entry.name));
                ControlFlow::Continue(())
            });
            if let Err(error) = read {
                desk.tell(format!("“{shown}” is not whole: {error}"));
            }
            inside.sort_by(|one, other| other.cmp(one));
            waiting.append(&mut inside);
        }
        things.push(Thing {
            path,
            name,
            what,
            modified: details.entry.modified,
            permissions: details.entry.permissions,
        });
    }
    Some(things)
}

fn name_below(path: &AbsPath, base: Option<&AbsPath>) -> Vec<u8> {
    let whole = path.as_path();
    let inside = base.and_then(|base| whole.strip_prefix(base.as_path()).ok());
    let parts = inside.unwrap_or(whole).iter();
    let parts: Vec<_> = parts.map(std::ffi::OsStr::as_encoded_bytes).collect();
    parts.join(&b'/')
}
