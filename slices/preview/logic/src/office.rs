//! Documents of office programs, which the installed `LibreOffice` turns into PDFs (PRV-12,
//! PRV-15). They are looked at like any other PDF after that.
//!
//! `LibreOffice` never touches the file of the user: it gets a copy in a folder that is made
//! for this one conversion. The result is kept until the document changes.

use std::fs::File;
use std::io::{self, Read as _, Seek as _};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use onyx_core::AbsPath;
use onyx_fs::{ChangeError, own_file};
use onyx_platform::office::{Conversion, Converting, Office};

pub(crate) use self::kept::Kept;
pub use self::kept::forget_documents;
pub(crate) use self::kind::{Kind, PACKAGE, is_named_office};
pub(crate) use self::notes::notes;
pub(crate) use self::package::{Link, Package, is_package, thumbnail};
use crate::picture::Unreadable;
use crate::queue::PreviewError;
#[cfg(feature = "test-support")]
use crate::testing::FakeOffice;

mod kept;
mod kind;
mod notes;
mod package;
#[cfg(test)]
pub(crate) mod tests;

/// A long book with many pictures takes about a minute.
const TIME: Duration = Duration::from_secs(120);

/// Of the folders for conversions.
const PREFIX: &str = "onyx-office-";

/// Between two looks at whether it is done.
const GLANCE: Duration = Duration::from_millis(20);

/// The most bytes of a document, and of the PDF that is made of it.
const LARGEST: u64 = 256 << 20;

/// Where the pages of an office document may come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pages {
    /// They were made before, and are there at once.
    Kept,
    /// `LibreOffice` has to make them, which takes seconds.
    ToMake,
    /// They would have to be made, and `LibreOffice` is not installed.
    NoProgram,
}

/// Tells it for a file that is one. Blocks for a moment.
pub(crate) fn pages(path: &AbsPath, file: &File) -> Pages {
    #[cfg(feature = "test-support")]
    if let Some(office) = crate::testing::office(path) {
        return match office {
            FakeOffice::Missing => Pages::NoProgram,
            FakeOffice::Makes(_) => Pages::ToMake,
        };
    }
    if Kept::of(path, file).is_some_and(|kept| kept.find().is_some()) {
        Pages::Kept
    } else if Office::installed().is_some() {
        Pages::ToMake
    } else {
        Pages::NoProgram
    }
}

/// The PDF of a document, from before or made now. Blocks until it is there, or until nobody
/// wants it any more.
pub(crate) fn to_pdf(
    path: &AbsPath,
    file: &File,
    kind: Kind,
    given_up: &dyn Fn() -> bool,
) -> Result<File, PreviewError> {
    #[cfg(feature = "test-support")]
    if let Some(office) = crate::testing::office(path) {
        return match office {
            FakeOffice::Missing => Err(PreviewError::NoOffice),
            FakeOffice::Makes(pdf) => {
                crate::testing::file_with(&pdf).map_err(PreviewError::NotConverted)
            }
        };
    }
    let kept = Kept::of(path, file);
    match kept.as_ref().and_then(Kept::find) {
        Some(found) => Ok(found),
        None => make(path, file, kind, given_up),
    }
}

/// The same, but never takes what was made before. It takes its place.
pub(crate) fn make(
    path: &AbsPath,
    file: &File,
    kind: Kind,
    given_up: &dyn Fn() -> bool,
) -> Result<File, PreviewError> {
    let kept = Kept::of(path, file);
    let office = Office::installed().ok_or(PreviewError::NoOffice)?;
    let metadata = file.metadata().map_err(ChangeError::from)?;
    if metadata.len() > LARGEST {
        return Err(Unreadable::TooLarge.into());
    }
    let _turn = wait_for_turn(given_up)?;
    let made = convert(&office, file, kind, given_up)?;
    // It may have been written while it was copied, and then this is neither state of it.
    let is_same = Kept::of(path, file) == kept;
    if let Some(kept) = kept.filter(|_| is_same)
        && let Err(error) = kept.keep(&made)
    {
        log::warn!("a converted document could not be kept: {error}");
    }
    Ok(made)
}

/// Each takes a core and some hundred megabytes, so one is made after the other.
fn wait_for_turn(given_up: &dyn Fn() -> bool) -> Result<MutexGuard<'static, ()>, PreviewError> {
    static TURN: Mutex<()> = Mutex::new(());
    loop {
        match TURN.try_lock() {
            Ok(turn) => return Ok(turn),
            // It guards nothing that could be half done.
            Err(TryLockError::Poisoned(turn)) => return Ok(turn.into_inner()),
            Err(TryLockError::WouldBlock) if given_up() => return Err(Unreadable::TooSlow.into()),
            Err(TryLockError::WouldBlock) => thread::sleep(GLANCE),
        }
    }
}

fn convert(
    office: &Office,
    file: &File,
    kind: Kind,
    given_up: &dyn Fn() -> bool,
) -> Result<File, PreviewError> {
    let failed = PreviewError::NotConverted;
    // Another window of Onyx may be at work, but not for so long.
    own_file::sweep_temporary(&std::env::temp_dir(), PREFIX, TIME * 5);
    // For the user only, and gone in the end with all that is in it.
    let room = tempfile::Builder::new()
        .prefix(PREFIX)
        .tempdir()
        .map_err(failed)?;
    let name = format!("document.{}", kind.ending());
    copy(file, &room.path().join(&name)).map_err(failed)?;
    let conversion = Conversion {
        room: room.path(),
        document: &name,
        filter: kind.filter(),
    };
    let result = room.path().join(Office::RESULT).join("document.pdf");
    let converting = office.convert(conversion).map_err(failed)?;
    wait(converting, &result, given_up)?;
    // It says little about what went wrong. Most often the file has a password.
    let pdf = File::open(&result).map_err(|_| PreviewError::Refused)?;
    Ok(pdf)
}

fn wait(
    mut converting: Converting,
    result: &Path,
    given_up: &dyn Fn() -> bool,
) -> Result<(), PreviewError> {
    let start = Instant::now();
    while converting
        .ended()
        .map_err(PreviewError::NotConverted)?
        .is_none()
    {
        if given_up() || start.elapsed() > TIME {
            return Err(Unreadable::TooSlow.into());
        }
        if result.metadata().is_ok_and(|it| it.len() > LARGEST) {
            return Err(Unreadable::TooLarge.into());
        }
        thread::sleep(GLANCE);
    }
    Ok(())
}

fn copy(mut file: &File, to: &Path) -> io::Result<()> {
    file.rewind()?;
    let mut copy = File::create_new(to)?;
    // It may grow meanwhile.
    io::copy(&mut file.take(LARGEST), &mut copy)?;
    file.rewind()
}
