//! [`look`]: tells what is in an archive, piece by piece, while it is still being read.
//!
//! A large tar has no list. All of it has to be unpacked to find out what is in there, and
//! nobody should wait for the end of that to see the beginning.

use std::time::{Duration, Instant};

use onyx_core::{AbsPath, ByteSize};
use onyx_fs::Stamp;

use crate::{Encoding, Entry, Format, Found, LeftOut, Password, ReadError, Reading, Trouble, Wish};

/// With more entries the list would take gigabytes. The sources of Linux have 90 000.
const MOST: usize = 2_000_000;

/// How long entries are gathered before they are told.
const PACE: Duration = Duration::from_millis(50);

/// What is known of the archive itself. It comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct About {
    /// What kind of archive it is.
    pub format: Format,
    /// How names were read. `None` if there was nothing to guess.
    pub encoding: Option<Encoding>,
    /// The size of the file.
    pub size: ByteSize,
}

/// What was found since the last one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Piece {
    /// What can be used, in the order of the archive.
    pub entries: Vec<Entry>,
    /// What cannot.
    pub left_out: Vec<LeftOut>,
    /// How much of the file was read so far.
    pub read: ByteSize,
}

/// What [`look`] has to tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    /// Reading begins.
    About(About),
    /// More was found.
    Piece(Piece),
}

/// How the list ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// It is all there.
    Whole,
    /// The archive is damaged, so there may have been more.
    Early,
}

/// Reads the list. Blocks, and for a large tar that takes as long as unpacking it.
///
/// # Errors
///
/// Fails when there is no list, or `given_up` says so. If at least a part of it could be
/// read, that is told.
pub fn look(
    archive: &AbsPath,
    password: Option<&Password>,
    encoding: Option<Encoding>,
    tell: &mut dyn FnMut(News),
    given_up: &dyn Fn() -> bool,
) -> Result<End, ReadError> {
    let size = Stamp::of(archive).map_err(ReadError::from)?.size();
    let reading = Reading::start(archive, Wish::List, password, encoding, given_up)?;
    look_on(reading, ByteSize::new(size), tell, given_up)
}

pub(crate) fn look_on(
    mut reading: Reading,
    size: ByteSize,
    tell: &mut dyn FnMut(News),
    given_up: &dyn Fn() -> bool,
) -> Result<End, ReadError> {
    tell(News::About(About {
        format: reading.format(),
        encoding: reading.encoding(),
        size,
    }));
    let (mut piece, mut told, mut count) = (Piece::default(), Instant::now(), 0);
    let end = loop {
        match reading.next(given_up) {
            Ok(Some(Found::Entry(entry))) => piece.entries.push(entry),
            Ok(Some(Found::LeftOut(entry))) => piece.left_out.push(entry),
            Ok(Some(Found::Read(bytes))) => piece.read = bytes,
            Ok(Some(Found::Content(_) | Found::Whole | Found::Damaged)) => {
                break Err(ReadError::Harmful);
            }
            Ok(None) => break Ok(End::Whole),
            Err(ReadError::Archive(Trouble::Broken)) if count > 0 || !piece.entries.is_empty() => {
                break Ok(End::Early);
            }
            Err(error) => break Err(error),
        }
        if count + piece.entries.len() + piece.left_out.len() > MOST {
            break Err(Trouble::TooLarge.into());
        }
        if told.elapsed() >= PACE {
            count += piece.entries.len() + piece.left_out.len();
            let read = piece.read;
            tell(News::Piece(std::mem::take(&mut piece)));
            (piece.read, told) = (read, Instant::now());
        }
    };
    if end.is_ok() {
        tell(News::Piece(piece));
    }
    end
}
