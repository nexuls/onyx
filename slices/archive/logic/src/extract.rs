//! Extracts one archive: finds the password, unpacks, and decides what lies at the top.

use std::ops::ControlFlow;

use onyx_core::{AbsPath, ByteSize, EntryName};
use onyx_fs::{Stamp, WebMark, create_folder, read_folder, rename};
use onyx_platform::confined::Program;

use crate::limits::Limits;
use crate::unpack::unpack;
use crate::watcher::{UnpackError, Watcher};
use crate::{ReadError, Reading, Trouble, Wish, helper};

/// What to find at the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Top {
    /// A single thing as it is. Several get a folder around them, or they would be spread
    /// among the files of the user.
    AsNeeded,
    /// Always a folder with the name of the archive.
    Folder,
}

/// Where to work.
#[derive(Clone, Copy, Debug)]
pub struct Room<'a> {
    /// For the finished things. It has to be empty.
    pub finished: &'a AbsPath,
    /// For everything else, on the same volume. It has to be empty, too.
    pub workshop: &'a AbsPath,
}

/// Unpacks an archive into `room.finished`.
///
/// # Errors
///
/// Fails when nothing of it should be used.
pub fn extract(
    archive: &AbsPath,
    top: Top,
    room: Room<'_>,
    watcher: &mut dyn Watcher,
) -> Result<(), UnpackError> {
    let program = helper::program().map_err(ReadError::NoHelper)?;
    extract_with(&program, archive, top, room, watcher)
}

pub(crate) fn extract_with(
    program: &Program,
    archive: &AbsPath,
    top: Top,
    room: Room<'_>,
    watcher: &mut dyn Watcher,
) -> Result<(), UnpackError> {
    // A link has the size of its name, but then it is only suspicious a bit early.
    let size = Stamp::of(archive).map(|stamp| ByteSize::new(stamp.size()));
    let size = size.map_err(ReadError::from)?;
    let limits = Limits::of(size);
    let mark = WebMark::of(archive);
    let mut given = None;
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
                Wish::Content,
                given.as_ref(),
                None,
                &given_up,
            )
        };
        let result = result.map_err(UnpackError::from);
        let result =
            result.and_then(|reading| unpack(reading, &folder, limits, mark.as_ref(), watcher));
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
    let mut names = Vec::new();
    let _ = read_folder(&unpacked, |entry| {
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
        _ => (unpacked, stem(archive).ok_or(ReadError::Harmful)?),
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
