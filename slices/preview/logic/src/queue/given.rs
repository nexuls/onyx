//! Pictures that are in no file: those of a text, from the web or from the text itself.
//!
//! They have threads and helpers of their own, since a slow server must not hold up the
//! files that somebody opens.

use std::fs::File;
use std::io::{self, Seek as _, Write as _};
use std::thread;

use async_channel::{Receiver, Sender};
use onyx_core::AbsPath;
use onyx_fs::open_file;
use onyx_platform::confined::{Confined, Program};

use super::asking::{Asked, ask};
use super::{Answer, PreviewError, Previews, Urgency};
use crate::helper;
use crate::picture::Side;
use crate::web::fetch;

/// So many are read at the same time.
const THREADS: usize = 3;

/// Where a picture for a text comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A file beside it.
    File(AbsPath),
    /// An address that begins with `http://` or `https://`.
    Web(String),
    /// These bytes, which are a picture as it would be in a file.
    Bytes(Vec<u8>),
}

#[derive(Debug)]
pub(super) struct Given {
    origin: Origin,
    side: Side,
    answer: Sender<Answer>,
}

impl Previews {
    /// Asks for a picture that a text shows, wherever it is. Reading one from the web tells
    /// its owner, so somebody has to have asked for it. Otherwise this is like
    /// [`read`](Self::read).
    #[must_use]
    pub fn read_from(&self, origin: Origin, side: Side) -> Receiver<Answer> {
        let (answer, receiver) = async_channel::bounded(1);
        let given = Given {
            origin,
            side,
            answer,
        };
        // The line has no end, and the threads live as long as this.
        let _ = self.given.try_send(given);
        receiver
    }
}

/// Starts the threads. They end when nobody can ask them any more.
pub(super) fn start(program: &Program) -> Sender<Given> {
    let (sender, line) = async_channel::unbounded();
    for _ in 0..THREADS {
        let (line, helper) = (line.clone(), helper::start(program.clone()));
        let thread = thread::Builder::new().name("preview-text".into());
        if let Err(error) = thread.spawn(move || serve(&line, helper)) {
            log::error!("no thread for the pictures of texts: {error}");
        }
    }
    sender
}

fn serve(line: &Receiver<Given>, mut helper: Confined) {
    while let Ok(given) = line.recv_blocking() {
        if !given.answer.is_closed() {
            // Sending fails when nobody waits any more.
            let _ = given.answer.try_send(read(&given, &mut helper));
        }
        if line.is_empty() {
            helper.rest();
        }
    }
}

fn read(given: &Given, helper: &mut Confined) -> Answer {
    let given_up = || given.answer.is_closed();
    let file = match &given.origin {
        Origin::File(path) => open_file(path)?,
        Origin::Web(address) => fetch(address, given_up).map_err(PreviewError::NotFetched)?,
        Origin::Bytes(bytes) => held(bytes).map_err(PreviewError::NotFetched)?,
    };
    let asked = Asked {
        file: &file,
        side: given.side,
        time: Urgency::Opened.time(),
    };
    ask(asked, &given_up, helper)
}

/// The helper takes only files.
pub(crate) fn held(bytes: &[u8]) -> io::Result<File> {
    let mut file = tempfile::tempfile()?;
    file.write_all(bytes)?;
    file.rewind()?;
    Ok(file)
}
