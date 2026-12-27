//! [`Document`]: an open PDF, which gives its pages, words and links when asked (PRV-06).
//! Office documents become one first, which takes seconds.
//!
//! Each has a thread and a helper of its own, so that turning pages waits for nothing else.
//! The helper keeps the file open between questions, and goes when nobody asks for a while.
//! Dropping the document ends all of it, and dropping a receiver cancels its question.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use async_channel::{Receiver, Sender};
use onyx_core::AbsPath;

pub use self::contents::{Contents, Heading, PageSize, Place};
use self::line::{Drawn, Line, Question, Read};
pub(crate) use self::reader::Desk;
use self::reader::Reader;
pub use self::shelf::{Layout, Nearer, Shelf, Zoom};
pub use self::words::{Area, PageLink, Target, Words, find_in};
use crate::queue::PreviewError;
use crate::wire::{DocumentKey, PagePart};

mod contents;
mod line;
mod reader;
mod shelf;
#[cfg(test)]
mod tests;
mod words;

/// An open document.
#[derive(Debug)]
pub struct Document {
    contents: Arc<Contents>,
    notes: Vec<String>,
    line: Arc<Line>,
}

impl Document {
    /// Opens a document. The password is empty for nearly all of them; an answer of
    /// [`Unreadable::Locked`] asks for another one. It never waits.
    #[must_use]
    pub fn open(path: AbsPath, password: String) -> Receiver<Result<Self, PreviewError>> {
        let (answer, receiver) = async_channel::bounded(1);
        match Desk::new() {
            Ok(desk) => Self::open_at(desk, path, password, answer),
            Err(error) => drop(answer.try_send(Err(PreviewError::NoHelper(error)))),
        }
        receiver
    }

    fn open_at(
        desk: Desk,
        path: AbsPath,
        password: String,
        answer: Sender<Result<Self, PreviewError>>,
    ) {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let key = DocumentKey { number, password };
        let thread = thread::Builder::new().name("document".into());
        // Without a thread the answer is dropped, which says enough.
        let started = thread.spawn(move || {
            let mut reader = match Reader::open(&path, key, desk, &answer) {
                Ok(reader) => reader,
                Err(error) => return drop(answer.try_send(Err(error))),
            };
            let line = Arc::new(Line::default());
            let document = Self {
                contents: Arc::clone(reader.contents()),
                notes: reader.take_notes(),
                line: Arc::clone(&line),
            };
            // Fails when nobody waits any more, and the document is closed by that.
            drop(answer.try_send(Ok(document)));
            line.serve(&mut reader);
        });
        if let Err(error) = started {
            log::error!("no thread for a document: {error}");
        }
    }

    /// Its pages and its outline.
    #[must_use]
    pub const fn contents(&self) -> &Arc<Contents> {
        &self.contents
    }

    /// What the speaker wrote below this slide. `None` if the document has no notes at all.
    #[must_use]
    pub fn note(&self, page: usize) -> Option<&str> {
        self.has_notes().then_some(())?;
        self.notes.get(page).map(String::as_str)
    }

    /// Whether there is a note for any slide.
    #[must_use]
    pub fn has_notes(&self) -> bool {
        self.notes.iter().any(|note| !note.is_empty())
    }

    /// Asks for the picture of a part of a page. It never waits.
    #[must_use]
    pub fn part(&self, page: usize, part: PagePart) -> Receiver<Drawn> {
        let (answer, receiver) = async_channel::bounded(1);
        self.line.ask(Question::Part(page, part, answer));
        receiver
    }

    /// Asks for the words on a page. It never waits.
    #[must_use]
    pub fn words(&self, page: usize) -> Receiver<Read> {
        let (answer, receiver) = async_channel::bounded(1);
        self.line.ask(Question::Words(page, answer));
        receiver
    }
}

impl Drop for Document {
    fn drop(&mut self) {
        self.line.close();
    }
}
