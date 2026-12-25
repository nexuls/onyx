//! Reads what is in the trash.
//!
//! A drive that somebody else prepared may hold a trash with lies in it. So
//! only real folders of this user are read, and a description that leads out of
//! its volume is not believed.

use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Component, Path};
use std::time::SystemTime;

use jiff::civil::DateTime;
use jiff::tz::TimeZone;
use onyx_core::{AbsPath, EntryName, percent_decode};

use super::{Place, Trash, TrashedItem, shared};
use crate::change::Stamp;
use crate::read::look_at;
use crate::trash::TrashEntry;
use crate::{FolderError, read_folder};

/// The trash of one volume.
#[derive(Clone, Debug)]
pub struct TrashFolder(Place);

impl Trash {
    /// Whether this system says what is in its trash.
    pub const CAN_BE_LISTED: bool = true;

    /// Every trash that exists: the one of the user, and those on volumes that
    /// are mounted at `tops`. May block for as long as a drive takes to answer.
    #[must_use]
    pub fn folders(&self, tops: &[AbsPath]) -> Vec<TrashFolder> {
        let user = rustix::process::getuid().as_raw();
        let home = self.home.iter().map(|home| Place {
            folder: home.as_path().to_path_buf(),
            top: None,
        });
        let volumes = tops.iter().flat_map(|top| {
            let top = top.as_path();
            let folders = shared(top, user).into_iter();
            let folders = folders.chain([top.join(format!(".Trash-{user}"))]);
            folders.map(|folder| Place {
                folder,
                top: Some(top.to_path_buf()),
            })
        });
        let mut seen = Vec::new();
        let mut found = Vec::new();
        for place in home.chain(volumes) {
            // One volume may be mounted at several places.
            if let Some(identity) = own_folder(&place.folder)
                && !seen.contains(&identity)
            {
                seen.push(identity);
                found.push(TrashFolder(place));
            }
        }
        found
    }
}

impl TrashFolder {
    /// The folder with the items themselves. It changes whenever something
    /// comes or goes.
    #[must_use]
    pub fn items(&self) -> Option<AbsPath> {
        AbsPath::parse(self.0.folder.join("files")).ok()
    }

    /// Everything in it that can be put back. A file without a description is
    /// left out, because nothing says what it was.
    ///
    /// # Errors
    ///
    /// Fails when the folder cannot be read. One that is not there is empty.
    pub fn list(&self) -> Result<Vec<TrashEntry>, FolderError> {
        let inside = ["files", "info"].map(|name| self.0.folder.join(name));
        let Some(files) = self.items() else {
            return Ok(Vec::new());
        };
        // A link here would lead the user to delete something else.
        if inside.iter().any(|folder| own_folder(folder).is_none()) {
            return Ok(Vec::new());
        }
        let mut found = Vec::new();
        read_folder(&files, |entry| {
            found.extend(self.entry(&files, &entry.name));
            std::ops::ControlFlow::Continue(())
        })?;
        Ok(found)
    }

    fn entry(&self, files: &AbsPath, name: &EntryName) -> Option<TrashEntry> {
        let file = files.join(name);
        let mut described = name.as_os_str().to_os_string();
        described.push(".trashinfo");
        let info = AbsPath::parse(self.0.folder.join("info").join(described)).ok()?;
        let text = fs::read_to_string(info.as_path()).ok()?;
        let (original, deleted) = parse(&text, self.0.top.as_deref())?;
        // Looked at in the trash, but called what it was called.
        let entry = look_at(file.as_path(), original.name()?)?;
        let stamp = Stamp::of(&file).ok()?;
        Some(TrashEntry {
            item: TrashedItem {
                original,
                file,
                info,
                stamp,
            },
            entry,
            deleted,
        })
    }
}

/// Tells a real folder of this user, and which one it is.
fn own_folder(folder: &Path) -> Option<(u64, u64)> {
    let found = fs::symlink_metadata(folder).ok()?;
    let own = found.is_dir() && found.uid() == rustix::process::getuid().as_raw();
    own.then(|| (found.dev(), found.ino()))
}

/// Where the item was, and when it was deleted.
fn parse(text: &str, top: Option<&Path>) -> Option<(AbsPath, Option<SystemTime>)> {
    let mut lines = text.lines().map(str::trim);
    if lines.next()? != "[Trash Info]" {
        return None;
    }
    let lines: Vec<_> = lines.take_while(|line| !line.starts_with('[')).collect();
    // The first of several counts, as the specification says.
    let value = |key: &str| {
        let mut values = lines.iter().filter_map(|line| line.split_once('='));
        let found = values.find(|(name, _)| name.trim() == key);
        found.map(|(_, value)| value.trim())
    };
    let path = percent_decode(value("Path")?)?;
    if path.components().any(|part| part == Component::ParentDir) {
        return None;
    }
    let path = match top {
        Some(top) => top.join(path),
        None => path,
    };
    Some((
        AbsPath::parse(path).ok()?,
        value("DeletionDate").and_then(date),
    ))
}

/// Dates are written in the time of the place where the computer was.
fn date(text: &str) -> Option<SystemTime> {
    let time: DateTime = text.parse().ok()?;
    let time = time.to_zoned_datetime(TimeZone::system()).ok()?;
    time.timestamp().try_into().ok()
}

#[cfg(test)]
#[path = "tests/list.rs"]
mod tests;
