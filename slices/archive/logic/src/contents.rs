//! [`Contents`]: the list of what is in an archive.

use onyx_core::{AbsPath, ByteSize};

use crate::{Encoding, Entry, Format, Found, LeftOut, Password, ReadError, Reading, Trouble, Wish};

/// With more entries the list would take gigabytes. The sources of Linux have 90 000.
const MOST: usize = 2_000_000;

/// Everything that an archive says it holds, in its own order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contents {
    /// What kind of archive it is.
    pub format: Format,
    /// How names were read. `None` if there was nothing to guess.
    pub encoding: Option<Encoding>,
    /// What can be used.
    pub entries: Vec<Entry>,
    /// What cannot.
    pub left_out: Vec<LeftOut>,
    /// The archive is damaged, so there may have been more.
    pub ends_early: bool,
}

impl Contents {
    /// Reads the list. Blocks, and for a large tar that takes as long as unpacking it.
    /// `read` hears how much of the file was read.
    ///
    /// # Errors
    ///
    /// Fails when there is no list. If at least a part of it could be read, that is given.
    pub fn read(
        path: &AbsPath,
        password: Option<&Password>,
        encoding: Option<Encoding>,
        mut read: impl FnMut(ByteSize),
        given_up: &dyn Fn() -> bool,
    ) -> Result<Self, ReadError> {
        let reading = Reading::start(path, Wish::List, password, encoding, given_up)?;
        Self::collect(reading, &mut read, given_up)
    }

    pub(crate) fn collect(
        mut reading: Reading,
        read: &mut dyn FnMut(ByteSize),
        given_up: &dyn Fn() -> bool,
    ) -> Result<Self, ReadError> {
        let mut contents = Self {
            format: reading.format(),
            encoding: reading.encoding(),
            entries: Vec::new(),
            left_out: Vec::new(),
            ends_early: false,
        };
        loop {
            match reading.next(given_up) {
                Ok(Some(Found::Entry(entry))) => contents.entries.push(entry),
                Ok(Some(Found::LeftOut(entry))) => contents.left_out.push(entry),
                Ok(Some(Found::Read(bytes))) => read(bytes),
                Ok(Some(Found::Content(_) | Found::Whole | Found::Damaged)) => {
                    return Err(ReadError::Harmful);
                }
                Ok(None) => return Ok(contents),
                Err(ReadError::Archive(Trouble::Broken)) if !contents.entries.is_empty() => {
                    contents.ends_early = true;
                    return Ok(contents);
                }
                Err(error) => return Err(error),
            }
            if contents.entries.len() + contents.left_out.len() > MOST {
                return Err(Trouble::TooLarge.into());
            }
        }
    }
}
