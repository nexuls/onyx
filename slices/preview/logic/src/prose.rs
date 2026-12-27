//! [`Prose`]: the text of an office program, as one long page (PRV-12). It has headings,
//! lists, tables, pictures and notes, but no sheets of paper.
//!
//! A helper reads the file and writes it down as Markdown, for which there is a view. The
//! pictures come one by one, when they are in sight.

use std::fs::File;
use std::ops::Range;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use async_channel::{Receiver, Sender};
use onyx_core::AbsPath;
use onyx_fs::open_file;
use onyx_platform::confined::Patience;
use serde::{Deserialize, Serialize};

use crate::document::Desk;
use crate::office::Package;
use crate::picture::{Decoded, Side, Unreadable};
use crate::queue::{Answer, PreviewError};
use crate::wire::{self, Request};

mod block;
mod inline;
mod markdown;
mod numbers;
#[cfg(test)]
mod tests;
mod word;
mod writer;

/// For a whole text, or for one of its pictures.
const TIME: Duration = Duration::from_secs(30);

/// A helper without work goes after this time.
const REST: Duration = Duration::from_secs(10);

/// A text that was read. Dropping it closes the file.
#[derive(Debug)]
pub struct Prose {
    text: String,
    places: Vec<(String, usize, usize)>,
    pictures: Vec<String>,
    is_cut: bool,
    wishes: mpsc::Sender<Wish>,
}

/// A picture that somebody wants.
#[derive(Debug)]
struct Wish {
    name: String,
    side: Side,
    answer: Sender<Answer>,
}

/// How a text comes from the helper.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Written {
    text: String,
    /// Names that links may lead to, and from where to where that is.
    places: Vec<(String, usize, usize)>,
    /// The files in the archive.
    pictures: Vec<String>,
    is_cut: bool,
}

/// Reads all of it but its pictures. Only for the helper.
pub(crate) fn read(file: File) -> Result<Written, Unreadable> {
    let mut package = Package::open(file)?;
    let text = if package.has(word::MAIN) {
        word::read(&mut package)
    } else if package.has("encrypted-package") {
        Err(Unreadable::Locked)
    } else if package.has(writer::MAIN) {
        writer::read(&mut package)
    } else {
        Err(Unreadable::Unknown)
    };
    text.map(markdown::write)
}

/// One of its pictures. Only for the helper.
pub(crate) fn picture(file: File, name: &str, side: Side) -> Result<Decoded, Unreadable> {
    Package::open(file)?.picture(name, side)
}

impl Prose {
    /// Begins to read a file. It never waits. Dropping the receiver gives it up.
    #[must_use]
    pub fn open(path: AbsPath) -> Receiver<Result<Self, PreviewError>> {
        let (answer, receiver) = async_channel::bounded(1);
        let thread = thread::Builder::new().name("prose".into());
        // Without a thread the answer is dropped, which says enough.
        let started = thread.spawn(move || {
            let (file, mut desk, prose, wishes) = match start(&path, &answer) {
                Ok(started) => started,
                // Fails when nobody waits any more, here and below.
                Err(error) => return drop(answer.try_send(Err(error))),
            };
            drop(answer.try_send(Ok(prose)));
            serve(&file, &mut desk, &wishes);
        });
        if let Err(error) = started {
            log::error!("no thread for a text: {error}");
        }
        receiver
    }

    /// All of it, as Markdown.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the file has more than is shown here.
    #[must_use]
    pub const fn is_cut(&self) -> bool {
        self.is_cut
    }

    /// The bytes of the text that a link within it leads to.
    #[must_use]
    pub fn place(&self, name: &str) -> Option<Range<usize>> {
        let place = self.places.iter().find(|(known, ..)| known == name);
        place.map(|(_, start, end)| *start..*end)
    }

    /// Begins to read the picture that has this address in the text. `None` if there is no
    /// such picture, whatever the text says.
    #[must_use]
    pub fn picture(&self, address: &str, side: Side) -> Option<Receiver<Answer>> {
        let number: usize = address.strip_prefix(inline::PICTURE)?.parse().ok()?;
        let name = self.pictures.get(number)?.clone();
        let (answer, receiver) = async_channel::bounded(1);
        let wish = Wish { name, side, answer };
        self.wishes.send(wish).ok()?;
        Some(receiver)
    }

    fn checked(written: Written, wishes: mpsc::Sender<Wish>) -> Option<Self> {
        let Written {
            text,
            places,
            pictures,
            is_cut,
        } = written;
        let fits = |(_, start, end): &(String, usize, usize)| text.get(*start..*end).is_some();
        places.iter().all(fits).then_some(())?;
        Some(Self {
            text,
            places,
            pictures,
            is_cut,
            wishes,
        })
    }
}

type Started = (File, Desk, Prose, mpsc::Receiver<Wish>);

fn start(
    path: &AbsPath,
    answer: &Sender<Result<Prose, PreviewError>>,
) -> Result<Started, PreviewError> {
    let file = open_file(path)?;
    let given_up = || answer.is_closed();
    let patience = Patience {
        time: TIME,
        given_up: &given_up,
    };
    let mut desk = Desk::new().map_err(PreviewError::NoHelper)?;
    let reply = desk.ask(&file, &Request::Prose, patience)?;
    let written = wire::parse_written::<Written>(&reply)?;
    let (wishes, receiver) = mpsc::channel();
    let prose = Prose::checked(written, wishes).ok_or(Unreadable::Harmful)?;
    Ok((file, desk, prose, receiver))
}

/// Reads pictures until the text is dropped.
fn serve(file: &File, desk: &mut Desk, wishes: &mpsc::Receiver<Wish>) {
    loop {
        let wish = match wishes.recv_timeout(REST) {
            Ok(wish) => wish,
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                desk.rest();
                match wishes.recv() {
                    Ok(wish) => wish,
                    Err(_) => return,
                }
            }
        };
        let given_up = || wish.answer.is_closed();
        if given_up() {
            continue;
        }
        let patience = Patience {
            time: TIME,
            given_up: &given_up,
        };
        let request = Request::Inside(wish.name.clone(), wish.side.get());
        let reply = desk.ask(file, &request, patience);
        let picture = reply.and_then(|it| Ok(wire::parse_reply(it, wish.side)?));
        drop(wish.answer.try_send(picture));
    }
}
