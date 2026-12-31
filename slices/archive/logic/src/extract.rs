//! Extracts one archive, or a part of it: finds the password, unpacks, and decides what lies
//! at the top.

use std::ops::ControlFlow;

use onyx_core::{AbsPath, ByteSize, EntryName};
use onyx_fs::{ChangeError, Stamp, WebMark, create_folder, read_folder, rename};
use onyx_platform::confined::Program;

use crate::limits::Limits;
use crate::unpack::unpack;
use crate::watcher::{UnpackError, Watcher};
use crate::{Choice, Encoding, Password, ReadError, Reading, Trouble, Wish, helper};

/// What to find at the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    /// A single thing as it is. Several get a folder around them, or they would be spread
    /// among the files of the user.
    AsNeeded,
    /// Always a folder with the name of the archive.
    Folder,
}

/// What to unpack.
#[derive(Clone, Copy, Debug)]
pub enum Take<'a> {
    /// Everything.
    All(Top),
    /// Only these, each one at the top.
    Only(&'a Choice),
}

/// An archive, and what the user has said about it.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    /// The file.
    pub archive: &'a AbsPath,
    /// Asked for if it is missing or wrong.
    pub password: Option<&'a Password>,
    /// How to read names, if the guess was wrong.
    pub encoding: Option<Encoding>,
}

impl<'a> From<&'a AbsPath> for Source<'a> {
    fn from(archive: &'a AbsPath) -> Self {
        Self {
            archive,
            password: None,
            encoding: None,
        }
    }
}

/// Where to work.
#[derive(Clone, Copy, Debug)]
pub struct Room<'a> {
    /// For the finished things. It has to be empty.
    pub finished: &'a AbsPath,
    /// For everything else, on the same volume. It has to be empty, too.
    pub workshop: &'a AbsPath,
}

/// Unpacks an archive, or some of it, into `room.finished`.
///
/// # Errors
///
/// Fails when nothing of it should be used.
pub fn extract<'a>(
    source: impl Into<Source<'a>>,
    take: Take<'_>,
    room: Room<'_>,
    watcher: &mut dyn Watcher,
) -> Result<(), UnpackError> {
    let program = helper::program().map_err(ReadError::NoHelper)?;
    extract_with(&program, source.into(), take, room, watcher)
}

pub(crate) fn extract_with(
    program: &Program,
    source: Source<'_>,
    take: Take<'_>,
    room: Room<'_>,
    watcher: &mut dyn Watcher,
) -> Result<(), UnpackError> {
    let archive = source.archive;
    let (wish, choice) = match take {
        Take::All(_) => (Wish::Content, None),
        Take::Only(choice) => (Wish::Only(choice), Some(choice)),
    };
    // A link has the size of its name, but then it is only suspicious a bit early.
    let size = Stamp::of(archive).map(|stamp| ByteSize::new(stamp.size()));
    let size = size.map_err(ReadError::from)?;
    let limits = Limits::of(size);
    let mark = WebMark::of(archive);
    let mut given = source.password.cloned();
    let mut attempt = 0_u32;
    let unpacked = loop {
        // A new one each time, since a wrong password can show late.
        let name = EntryName::parse(attempt.to_string()).map_err(|_| ReadError::Harmful)?;
        let folder = room.workshop.join(&name);
        create_folder(&folder)?;
        attempt += 1;
        let result = {
            let watcher = &*watcher;
            let given_up = || watcher.go_on().is_break();
            Reading::with(
                program,
                archive,
                wish,
                given.as_ref(),
                source.encoding,
                &given_up,
            )
        };
        let result = result.map_err(UnpackError::from);
        let result = result
            .and_then(|reading| unpack(reading, &folder, choice, limits, mark.as_ref(), watcher));
        match result {
            Err(UnpackError::Read(ReadError::Archive(
                trouble @ (Trouble::Locked | Trouble::WrongPassword),
            ))) => match watcher.password(trouble == Trouble::WrongPassword) {
                Some(password) => given = Some(password),
                None => return Err(ReadError::Archive(Trouble::Locked).into()),
            },
            Ok(read) => {
                // The helper does not tell every bit.
                watcher.read(size.bytes().saturating_sub(read), archive);
                break folder;
            }
            Err(error) => return Err(error),
        }
    };
    match take {
        Take::All(top) => give_all(&unpacked, archive, top, room),
        Take::Only(choice) => give_chosen(&unpacked, choice, room, watcher),
    }
}

/// Each of the chosen things gets out of its folders.
fn give_chosen(
    unpacked: &AbsPath,
    choice: &Choice,
    room: Room<'_>,
    watcher: &mut dyn Watcher,
) -> Result<(), UnpackError> {
    for path in choice.chosen().iter() {
        let from = path.below(unpacked);
        let Some(to) = from.name().map(|name| room.finished.join(&name)) else {
            continue;
        };
        match rename(&from, &to) {
            // Whoever left it out has told that.
            Ok(()) | Err(ChangeError::Missing) => {}
            Err(ChangeError::Exists) => {
                let words = format!("“{path}” was left out: another one has the same name");
                watcher.problem(words);
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

fn give_all(
    unpacked: &AbsPath,
    archive: &AbsPath,
    top: Top,
    room: Room<'_>,
) -> Result<(), UnpackError> {
    let mut names = Vec::new();
    let _ = read_folder(unpacked, |entry| {
        names.push(entry.name);
        // Two say enough.
        if names.len() < 2 {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        }
    });
    let (from, name) = match (&names[..], top) {
        // Nothing came out, and whoever asked will say so.
        ([], _) => return Ok(()),
        ([one], Top::AsNeeded) => (unpacked.join(one), one.clone()),
        _ => (unpacked.clone(), stem(archive).ok_or(ReadError::Harmful)?),
    };
    Ok(rename(&from, &room.finished.join(&name))?)
}

/// `photos` for `photos.zip` as for `photos.tar.gz`.
fn stem(archive: &AbsPath) -> Option<EntryName> {
    let name = archive.name()?;
    let path = std::path::Path::new(name.as_os_str());
    let stem = path.file_stem()?;
    let inner = std::path::Path::new(stem);
    let is_tar = inner
        .extension()
        .is_some_and(|it| it.eq_ignore_ascii_case("tar"));
    let stem = if is_tar { inner.file_stem()? } else { stem };
    EntryName::parse(stem).ok()
}

#[cfg(test)]
mod tests;
