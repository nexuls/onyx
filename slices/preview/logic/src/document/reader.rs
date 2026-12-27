//! [`Reader`]: the file of an open document, and the helper that reads it.

use std::fs::File;
use std::io::{self, Read as _, Seek as _};
use std::sync::Arc;
use std::time::Duration;

use async_channel::Sender;
use onyx_core::AbsPath;
use onyx_fs::{ChangeError, open_file};
use onyx_platform::confined::{Confined, Patience, Reply};

use super::{Contents, Document, Words};
use crate::helper;
use crate::office::{Kind, make, to_pdf};
use crate::picture::{Picture, Side, Unreadable};
use crate::queue::PreviewError;
use crate::queue::asking::send;
use crate::wire::{self, DocumentKey, PagePart, Request};

/// For a page, or for the whole file at first.
const TIME: Duration = Duration::from_secs(20);

/// Letters of a note. Nobody reads more while speaking.
const LONGEST: usize = 10_000;

/// Who reads the files.
pub(crate) enum Desk {
    /// A process that may do nothing else.
    Helper(Confined),
    /// This process, for tests with files that they have written themselves.
    #[cfg(feature = "test-support")]
    Here(crate::pdf::Desk),
}

impl Desk {
    pub(crate) fn new() -> io::Result<Self> {
        #[cfg(feature = "test-support")]
        if crate::testing::is_read_here() {
            return Ok(Self::Here(crate::pdf::Desk::default()));
        }
        Ok(Self::Helper(helper::start(helper::program()?)))
    }

    pub(crate) fn rest(&mut self) {
        match self {
            Self::Helper(helper) => helper.rest(),
            #[cfg(feature = "test-support")]
            Self::Here(desk) => *desk = crate::pdf::Desk::default(),
        }
    }

    pub(crate) fn ask(
        &mut self,
        file: &File,
        request: &Request,
        patience: Patience<'_>,
    ) -> Result<Reply, PreviewError> {
        match self {
            Self::Helper(helper) => send(file, request, patience, helper),
            #[cfg(feature = "test-support")]
            Self::Here(desk) => {
                let file = file.try_clone().map_err(PreviewError::NoHelper)?;
                Ok(helper::answer(desk, file, &request.to_bytes()))
            }
        }
    }
}

/// An open file, and who reads it.
pub(super) struct Reader {
    /// Stays the same file, even if another one takes its place on the disk.
    file: File,
    key: DocumentKey,
    desk: Desk,
    contents: Arc<Contents>,
    notes: Vec<String>,
}

impl Reader {
    pub(super) fn open(
        path: &AbsPath,
        key: DocumentKey,
        mut desk: Desk,
        answer: &Sender<Result<Document, PreviewError>>,
    ) -> Result<Self, PreviewError> {
        let original = open_file(path)?;
        let given_up = || answer.is_closed();
        let kind = kind_of(path, &original)?;
        let mut file = match kind {
            Some(kind) => to_pdf(path, &original, kind, &given_up)?,
            None => original.try_clone().map_err(ChangeError::from)?,
        };
        let patience = Patience {
            time: TIME,
            given_up: &given_up,
        };
        let mut contents = read_contents(&mut desk, &file, &key, patience)?;
        if let Some(kind) = kind.and_then(Kind::on_paper)
            && is_squeezed(&mut desk, &file, &key, &contents, patience)
        {
            file = make(path, &original, kind, &given_up)?;
            // The helper still has the other one open.
            desk.rest();
            contents = read_contents(&mut desk, &file, &key, patience)?;
        }
        let mut notes = Vec::new();
        if kind.is_some_and(Kind::has_notes) {
            let reply = desk.ask(&original, &Request::Notes, patience);
            let found = reply.and_then(|it| Ok(wire::parse_written::<Vec<String>>(&it)?));
            match found {
                // They would stand beside other slides.
                Ok(found) if found.len() != contents.pages.len() => {
                    log::info!("the notes do not fit to the slides");
                }
                Ok(found) => notes = found,
                Err(error) => log::info!("the slides have no notes: {error}"),
            }
        }
        for note in &mut notes {
            if let Some((end, _)) = note.char_indices().nth(LONGEST) {
                note.truncate(end);
            }
        }
        Ok(Self {
            file,
            key,
            desk,
            contents: Arc::new(contents),
            notes,
        })
    }

    pub(super) const fn contents(&self) -> &Arc<Contents> {
        &self.contents
    }

    /// One for each page, or none at all.
    pub(super) fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// Closes the document until somebody asks again.
    pub(super) fn rest(&mut self) {
        self.desk.rest();
    }

    pub(super) fn part(
        &mut self,
        page: usize,
        part: PagePart,
        given_up: &dyn Fn() -> bool,
    ) -> Result<Picture, PreviewError> {
        let request = Request::Part(self.key.clone(), page, part);
        let patience = Patience {
            time: TIME,
            given_up,
        };
        let reply = self.desk.ask(&self.file, &request, patience)?;
        let side = Side::new(part.width.max(part.height));
        Ok(wire::parse_reply(reply, side)?.picture)
    }

    pub(super) fn words(
        &mut self,
        page: usize,
        given_up: &dyn Fn() -> bool,
    ) -> Result<Words, PreviewError> {
        let request = Request::Words(self.key.clone(), page);
        let patience = Patience {
            time: TIME,
            given_up,
        };
        let reply = self.desk.ask(&self.file, &request, patience)?;
        let words = wire::parse_written::<Words>(&reply)?;
        let pages = self.contents.pages.len();
        Ok(words.checked(pages).ok_or(Unreadable::Harmful)?)
    }
}

fn read_contents(
    desk: &mut Desk,
    file: &File,
    key: &DocumentKey,
    patience: Patience<'_>,
) -> Result<Contents, PreviewError> {
    let reply = desk.ask(file, &Request::Contents(key.clone()), patience)?;
    let contents = wire::parse_written::<Contents>(&reply)?;
    Ok(contents.checked().ok_or(Unreadable::Harmful)?)
}

/// Whether a long table was made so small that nobody can read it.
fn is_squeezed(
    desk: &mut Desk,
    file: &File,
    key: &DocumentKey,
    contents: &Contents,
    patience: Patience<'_>,
) -> bool {
    let Some(page) = contents.long_page() else {
        return false;
    };
    let reply = desk.ask(file, &Request::Words(key.clone(), page), patience);
    let words = reply.and_then(|it| Ok(wire::parse_written::<Words>(&it)?));
    // Too much for the helper is too much for one page as well.
    words.map_or(true, |words| words.are_tiny())
}

/// Whether it is an office document, which has to become a PDF first.
fn kind_of(path: &AbsPath, mut file: &File) -> Result<Option<Kind>, PreviewError> {
    let mut start = Vec::new();
    let read = file.take(16).read_to_end(&mut start);
    read.and_then(|_| file.rewind())
        .map_err(ChangeError::from)?;
    Ok(Kind::of(path, &start))
}
