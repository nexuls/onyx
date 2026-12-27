//! [`Table`]: what is in a spreadsheet or in a text with values between commas (PRV-11,
//! PRV-12), ready to be shown.
//!
//! Texts are read here, as letters cannot do any harm. Files of Excel and `OpenDocument` are
//! read by a helper, which sends all of it at once.

use std::fs::File;
use std::io::{Read as _, Seek as _};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use async_channel::{Receiver, Sender};
use onyx_core::AbsPath;
use onyx_fs::{ChangeError, open_file};
use onyx_platform::confined::Patience;

pub use self::order::{Direction, order};
pub use self::search::{Cell, find_cells};
pub use self::sheet::{Sheet, letters};
use self::written::Written;
use crate::document::Desk;
use crate::office::{Kind, Pages};
use crate::picture::Unreadable;
use crate::queue::PreviewError;
use crate::wire::{self, Request};

mod excel;
mod format;
mod order;
mod search;
mod separated;
mod sheet;
#[cfg(test)]
mod tests;
mod value;
mod written;

pub(crate) use self::excel::read as read_book;
pub(crate) use self::separated::is_separated;
pub use self::value::number;

/// A workbook with a million rows takes some seconds.
const TIME: Duration = Duration::from_secs(60);

/// What a table is read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableSource {
    /// Values with a sign between them. The user can also change it as a text.
    Text,
    /// A spreadsheet. It can also be shown as pages, if `LibreOffice` makes them.
    Book(Pages),
}

/// All sheets of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    first: Arc<Sheet>,
    others: Vec<Arc<Sheet>>,
}

impl Table {
    /// Begins to read a file. It never waits. Dropping the receiver gives it up.
    #[must_use]
    pub fn open(path: AbsPath) -> Receiver<Result<Self, PreviewError>> {
        let (answer, receiver) = async_channel::bounded(1);
        let thread = thread::Builder::new().name("table".into());
        // Without a thread the answer is dropped, which says enough.
        let started = thread.spawn(move || {
            let table = Self::read(&path, &answer);
            // Fails when nobody waits any more.
            drop(answer.try_send(table));
        });
        if let Err(error) = started {
            log::error!("no thread for a table: {error}");
        }
        receiver
    }

    fn read(
        path: &AbsPath,
        answer: &Sender<Result<Self, PreviewError>>,
    ) -> Result<Self, PreviewError> {
        let mut file = open_file(path)?;
        if !is_book(path, &mut file)? {
            let sheet = separated::read(path, file).map_err(ChangeError::from)?;
            let table = Self::new(vec![sheet]);
            return Ok(table.ok_or(Unreadable::Broken)?);
        }
        let given_up = || answer.is_closed();
        let patience = Patience {
            time: TIME,
            given_up: &given_up,
        };
        let mut desk = Desk::new().map_err(PreviewError::NoHelper)?;
        let reply = desk.ask(&file, &Request::Table, patience)?;
        let sheets = wire::parse_written::<Vec<Written>>(&reply)?;
        let sheets: Option<Vec<_>> = sheets.into_iter().map(Written::checked).collect();
        let table = sheets.and_then(Self::new);
        Ok(table.ok_or(Unreadable::Harmful)?)
    }

    fn new(sheets: Vec<Sheet>) -> Option<Self> {
        let mut sheets = sheets.into_iter().map(Arc::new);
        Some(Self {
            first: sheets.next()?,
            others: sheets.collect(),
        })
    }

    /// Its sheets, of which there is at least one.
    pub fn sheets(&self) -> impl Iterator<Item = &Arc<Sheet>> {
        std::iter::once(&self.first).chain(&self.others)
    }

    /// One of its sheets. The first instead of one that is not there.
    #[must_use]
    pub fn sheet(&self, at: usize) -> &Arc<Sheet> {
        let other = at.checked_sub(1).and_then(|at| self.others.get(at));
        other.unwrap_or(&self.first)
    }
}

fn is_book(path: &AbsPath, file: &mut File) -> Result<bool, ChangeError> {
    let mut start = Vec::new();
    (&*file).take(16).read_to_end(&mut start)?;
    file.rewind()?;
    Ok(Kind::of(path, &start).is_some())
}
