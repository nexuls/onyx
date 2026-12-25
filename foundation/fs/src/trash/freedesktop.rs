//! The trash of Linux, by the specification of freedesktop.org, version 1.0.
//!
//! There is one trash in the folder of the user, and one on every other volume,
//! so that nothing ever has to be copied to be deleted. Each has a folder
//! `files` with the items and a folder `info` that says where they were.

#![allow(
    clippy::disallowed_methods,
    reason = "this module is the safe way to do this"
)]

use std::fs::{self, DirBuilder, File};
use std::io::{ErrorKind, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _};
use std::path::{Path, PathBuf};

use onyx_core::{AbsPath, EntryName, percent_encode};

use crate::change::{ChangeError, Stamp, rename, volume_of};

mod erase;
mod list;

pub use erase::erase;
pub use list::TrashFolder;

/// The trash of the user, on every volume.
#[derive(Clone, Debug)]
pub struct Trash {
    /// Usually `~/.local/share/Trash`.
    home: Option<AbsPath>,
}

/// Something in the trash that can be put back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashedItem {
    original: AbsPath,
    file: AbsPath,
    info: AbsPath,
    stamp: Stamp,
}

/// The folder that holds `files` and `info`, and how paths are written in it.
#[derive(Clone, Debug)]
struct Place {
    folder: PathBuf,
    /// On volumes that may be mounted elsewhere next time, paths begin here.
    top: Option<PathBuf>,
}

impl Trash {
    /// `home` is the trash in the folder of the user, which is made when it is
    /// needed.
    #[must_use]
    pub const fn new(home: Option<AbsPath>) -> Self {
        Self { home }
    }

    /// Moves something to the trash of its volume. Returns how to put it back,
    /// which is always possible here.
    ///
    /// # Errors
    ///
    /// Fails when the volume has no trash, or the system refuses. The item is
    /// then where it was.
    pub fn put(&self, item: &AbsPath) -> Result<Option<TrashedItem>, ChangeError> {
        let stamp = Stamp::of(item)?;
        let place = self.place_for(item)?;
        put_into(&place, item, &stamp).map(Some)
    }

    fn place_for(&self, item: &AbsPath) -> Result<Place, ChangeError> {
        let volume = volume_of(item.as_path())?;
        let folder = item.parent().ok_or(ChangeError::Denied)?;
        if volume_of(folder.as_path())? != volume {
            // The folder is where another drive is mounted.
            return Err(ChangeError::OtherVolume);
        }
        if let Some(home) = &self.home
            && nearest_volume(home.as_path()) == Some(volume)
        {
            let folder = home.as_path().to_path_buf();
            // Whatever is in the way, the trash cannot be used.
            return match prepare(&folder) {
                Ok(()) => Ok(Place { folder, top: None }),
                Err(_) => Err(ChangeError::NoTrash),
            };
        }
        // The volume as it really is, or a link would lead out of it.
        let around = folder.as_path().canonicalize()?;
        let on_volume = |path: &&Path| volume_of(path).is_ok_and(|other| other == volume);
        let top = around.ancestors().take_while(on_volume).last();
        let top = top.ok_or(ChangeError::NoTrash)?.to_path_buf();
        let user = rustix::process::getuid().as_raw();
        shared(&top, user)
            .into_iter()
            .chain([top.join(format!(".Trash-{user}"))])
            .find(|folder| prepare(folder).is_ok())
            .map(|folder| Place {
                folder,
                top: Some(top),
            })
            .ok_or(ChangeError::NoTrash)
    }
}

/// The trash that an administrator made for everybody. It must be a real folder
/// where users cannot touch the files of others.
fn shared(top: &Path, user: u32) -> Option<PathBuf> {
    const STICKY: u32 = 0o1000;
    let folder = top.join(".Trash");
    let found = fs::symlink_metadata(&folder).ok()?;
    (found.is_dir() && found.mode() & STICKY != 0).then(|| folder.join(user.to_string()))
}

/// The volume where a folder is or will be.
fn nearest_volume(path: &Path) -> Option<u64> {
    let mut around = path.ancestors();
    let found = around.find_map(|folder| fs::metadata(folder).ok())?;
    Some(found.dev())
}

/// Makes the folders of a trash, where only the user may look.
fn prepare(folder: &Path) -> Result<(), ChangeError> {
    for inside in ["files", "info"] {
        let folder = folder.join(inside);
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&folder)?;
    }
    // Someone else may have put a link there, or a folder of their own.
    let found = fs::symlink_metadata(folder)?;
    if !found.is_dir() || found.uid() != rustix::process::getuid().as_raw() {
        return Err(ChangeError::NoTrash);
    }
    Ok(())
}

fn put_into(place: &Place, item: &AbsPath, stamp: &Stamp) -> Result<TrashedItem, ChangeError> {
    let name = item.name().ok_or(ChangeError::Denied)?;
    let trash = AbsPath::parse(&place.folder).map_err(|_| ChangeError::NoTrash)?;
    for number in 1..10_000 {
        let taken = numbered(&name, number);
        let info = place.folder.join("info").join(format!("{taken}.trashinfo"));
        // Making the description reserves the name for the file as well.
        let mut description = match File::create_new(&info) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        };
        let file = trash.as_path().join("files").join(&taken);
        let paths = AbsPath::parse(&file).ok().zip(AbsPath::parse(&info).ok());
        let moved = description
            .write_all(describe(place, item).as_bytes())
            .map_err(ChangeError::from)
            .and_then(|()| {
                let (file, info) = paths.ok_or(ChangeError::NoTrash)?;
                rename(item, &file)?;
                Ok(TrashedItem {
                    original: item.clone(),
                    file,
                    info,
                    stamp: stamp.clone(),
                })
            });
        if let Err(error) = moved {
            // Without its file the description is of no use.
            let _ = fs::remove_file(&info);
            // Left by a program that keeps to other rules.
            if matches!(error, ChangeError::Exists) {
                continue;
            }
            return Err(error);
        }
        return moved;
    }
    Err(ChangeError::Exists)
}

/// A name for the item in the trash. The real one is in the description, so this
/// one may lose what cannot be read, and is short enough to get an ending.
fn numbered(name: &EntryName, number: u32) -> String {
    const LONGEST: usize = 200;
    let name = name.display().to_string();
    let end = (0..=LONGEST.min(name.len())).rev();
    let end = end.into_iter().find(|end| name.is_char_boundary(*end));
    let name = &name[..end.unwrap_or(0)];
    match number {
        1 => name.to_owned(),
        // The number goes before the ending, so that the file still opens.
        _ => match name.rsplit_once('.') {
            Some((stem, ending)) if !stem.is_empty() => format!("{stem}.{number}.{ending}"),
            _ => format!("{name}.{number}"),
        },
    }
}

fn describe(place: &Place, item: &AbsPath) -> String {
    let real = || {
        let folder = item.parent()?.as_path().canonicalize().ok()?;
        let path = folder.join(item.name()?.as_os_str());
        let inside = path.strip_prefix(place.top.as_ref()?).ok()?;
        Some(percent_encode(inside))
    };
    let path = real().unwrap_or_else(|| percent_encode(item.as_path()));
    let now = jiff::ZonedDateTime::now().strftime("%Y-%m-%dT%H:%M:%S");
    format!("[Trash Info]\nPath={path}\nDeletionDate={now}\n")
}

impl TrashedItem {
    /// Where it was.
    #[must_use]
    pub const fn original(&self) -> &AbsPath {
        &self.original
    }

    /// Its place in the trash, which no other item there has.
    #[must_use]
    pub const fn place(&self) -> &AbsPath {
        &self.file
    }

    /// Puts it back where it was.
    ///
    /// # Errors
    ///
    /// Fails when it is no longer in the trash, when its name is taken again, or
    /// when its folder is gone. It then stays where it is.
    pub fn restore(&self) -> Result<(), ChangeError> {
        self.still_there()?;
        rename(&self.file, &self.original)?;
        // Harmless when it stays: other programs ignore it without its file.
        let _ = fs::remove_file(self.info.as_path());
        Ok(())
    }
}

#[cfg(test)]
mod tests;
