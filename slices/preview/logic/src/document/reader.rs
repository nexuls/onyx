//! [`Reader`]: the file of an open document, and the helper that reads it.

use std::fs::File;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use async_channel::Sender;
use onyx_core::AbsPath;
use onyx_fs::open_file;
use onyx_platform::confined::{Confined, Patience, Reply};

use super::{Contents, Document, Words};
use crate::helper;
use crate::picture::{Picture, Side, Unreadable};
use crate::queue::PreviewError;
use crate::queue::asking::send;
use crate::wire::{self, DocumentKey, PagePart, Request};

/// For a page, or for the whole file at first.
const TIME: Duration = Duration::from_secs(20);

/// Who reads the files.
pub(super) enum Desk {
    /// A process that may do nothing else.
    Helper(Confined),
    /// This process, for tests with files that they have written themselves.
    #[cfg(feature = "test-support")]
    Here(crate::pdf::Desk),
}

impl Desk {
    pub(super) fn new() -> io::Result<Self> {
        #[cfg(feature = "test-support")]
        if crate::testing::is_read_here() {
            return Ok(Self::Here(crate::pdf::Desk::default()));
        }
        Ok(Self::Helper(helper::start(helper::program()?)))
    }

    fn ask(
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
}

impl Reader {
    pub(super) fn open(
        path: &AbsPath,
        key: DocumentKey,
        mut desk: Desk,
        answer: &Sender<Result<Document, PreviewError>>,
    ) -> Result<Self, PreviewError> {
        let file = open_file(path)?;
        let given_up = || answer.is_closed();
        let patience = Patience {
            time: TIME,
            given_up: &given_up,
        };
        let request = Request::Contents(key.clone());
        let reply = desk.ask(&file, &request, patience)?;
        let contents = wire::parse_written::<Contents>(&reply)?;
        let contents = contents.checked().ok_or(Unreadable::Harmful)?;
        Ok(Self {
            file,
            key,
            desk,
            contents: Arc::new(contents),
        })
    }

    pub(super) const fn contents(&self) -> &Arc<Contents> {
        &self.contents
    }

    /// Closes the document until somebody asks again.
    pub(super) fn rest(&mut self) {
        match &mut self.desk {
            Desk::Helper(helper) => helper.rest(),
            #[cfg(feature = "test-support")]
            Desk::Here(desk) => *desk = crate::pdf::Desk::default(),
        }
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
