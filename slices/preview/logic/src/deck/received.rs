//! [`Received`]: slides that come as pictures, one after the other.
//!
//! They stay packed, as all slides of a talk together would take hundreds of megabytes. They
//! are from another computer, so only a helper opens them. Whoever asks for a slide that is
//! not here yet gets the answer when it comes.

use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use async_channel::{Receiver, Sender};
use image::ImageFormat;
use onyx_platform::confined::Patience;

use self::cutting::{covers_all, cut};
use crate::document::{Contents, Desk, PageSize};
use crate::picture::{Picture, Side, Unreadable};
use crate::queue::{PreviewError, held};
use crate::wire::{self, PagePart, Request};

mod cutting;
#[cfg(test)]
mod tests;

/// For one picture.
const TIME: Duration = Duration::from_secs(10);
/// A helper without work goes after this time.
const REST: Duration = Duration::from_secs(20);

type Drawn = Result<Picture, PreviewError>;

/// How much can be seen in a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sharpness {
    /// For a strip or a grid, up to [`Received::SMALL`] pixels.
    Small,
    /// For everything.
    Full,
}

/// Slides of which some may not be here yet.
#[derive(Debug)]
pub struct Received {
    pages: Vec<PageSize>,
    /// One for each slide.
    notes: Vec<String>,
    line: Arc<Line>,
}

/// What the thread that opens pictures shares with the deck.
#[derive(Debug)]
struct Line {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Debug)]
struct State {
    slides: Vec<Packed>,
    questions: Vec<Question>,
    closed: bool,
}

/// The pictures of a slide, as they came.
#[derive(Clone, Debug, Default)]
struct Packed {
    small: Option<Arc<[u8]>>,
    full: Option<Arc<[u8]>>,
}

#[derive(Debug)]
struct Question {
    slide: usize,
    page: PageSize,
    part: PagePart,
    answer: Sender<Drawn>,
}

impl Received {
    /// Pixels along the longer side of a small picture.
    pub const SMALL: u16 = 400;

    /// Slides of these sizes with these notes, without pictures yet. `None` if there are no
    /// slides, or if one has a size that cannot be.
    #[must_use]
    pub fn new(slides: Vec<(PageSize, String)>) -> Option<Self> {
        Self::with(slides, Desk::new)
    }

    fn with(
        slides: Vec<(PageSize, String)>,
        desk: impl FnOnce() -> io::Result<Desk> + Send + 'static,
    ) -> Option<Self> {
        let (pages, notes) = slides.into_iter().unzip();
        let outline = Vec::new();
        let Contents { pages, .. } = Contents { pages, outline }.checked()?;
        let state = State {
            slides: vec![Packed::default(); pages.len()],
            questions: Vec::new(),
            closed: false,
        };
        let line = Arc::new(Line {
            state: Mutex::new(state),
            changed: Condvar::new(),
        });
        let shared = Arc::clone(&line);
        let thread = thread::Builder::new().name("slides".into());
        if let Err(error) = thread.spawn(move || shared.serve(desk())) {
            log::error!("no thread for the slides of a talk: {error}");
            line.close();
        }
        Some(Self { pages, notes, line })
    }

    /// Takes a picture that has come. Whether it is one, only its first bytes tell here.
    pub fn take(&self, slide: usize, sharpness: Sharpness, picture: Vec<u8>) {
        // Everything else that a helper can open has no place in a talk.
        let format = image::guess_format(&picture);
        if !matches!(
            format,
            Ok(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)
        ) {
            log::warn!("what came for slide {} is no picture", slide + 1);
            return;
        }
        let mut state = self.line.lock();
        if let Some(packed) = state.slides.get_mut(slide) {
            let place = match sharpness {
                Sharpness::Small => &mut packed.small,
                Sharpness::Full => &mut packed.full,
            };
            *place = Some(picture.into());
        }
        drop(state);
        self.line.changed.notify_all();
    }

    pub(super) fn pages(&self) -> &[PageSize] {
        &self.pages
    }

    pub(super) fn note(&self, slide: usize) -> Option<&str> {
        let has_notes = self.notes.iter().any(|note| !note.is_empty());
        self.notes
            .get(slide)
            .filter(|_| has_notes)
            .map(String::as_str)
    }

    /// Asks for a part of a slide. It never waits, but the answer may take as long as the
    /// picture is on its way.
    pub(super) fn part(&self, slide: usize, part: PagePart) -> Receiver<Drawn> {
        let (answer, receiver) = async_channel::bounded(1);
        let mut state = self.line.lock();
        let page = self.pages.get(slide).filter(|_| !state.closed);
        // Without a slide or a thread the answer is dropped, which says enough.
        if let Some(&page) = page {
            state.questions.push(Question {
                slide,
                page,
                part,
                answer,
            });
        }
        drop(state);
        self.line.changed.notify_all();
        receiver
    }
}

impl Drop for Received {
    fn drop(&mut self) {
        self.line.close();
    }
}

impl State {
    /// A question that can be answered now, and the picture for it.
    fn next(&mut self) -> Option<(Question, Arc<[u8]>)> {
        self.questions.retain(|it| !it.answer.is_closed());
        let found = self.questions.iter().enumerate().find_map(|(at, it)| {
            let packed = self.slides.get(it.slide)?;
            let is_small = it.part.width.max(it.part.height) <= Received::SMALL;
            let small = packed.small.as_ref().filter(|_| is_small);
            Some((at, Arc::clone(small.or(packed.full.as_ref())?)))
        });
        found.map(|(at, picture)| (self.questions.remove(at), picture))
    }
}

impl Line {
    fn lock(&self) -> MutexGuard<'_, State> {
        // Nothing is left half done under this lock.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        state.questions.clear();
        drop(state);
        self.changed.notify_all();
    }

    /// Answers until the deck is gone.
    fn serve(&self, desk: io::Result<Desk>) {
        let mut desk = match desk {
            Ok(desk) => desk,
            Err(error) => {
                log::warn!("no helper for the slides of a talk: {error}");
                return self.close();
            }
        };
        while let Some((question, picture)) = self.wait(&mut desk) {
            let given_up = || question.answer.is_closed() || self.lock().closed;
            let drawn = open(&mut desk, &picture, &question, &given_up);
            // Fails when nobody waits any more.
            drop(question.answer.try_send(drawn));
        }
    }

    /// Returns `None` when the deck is gone.
    fn wait(&self, desk: &mut Desk) -> Option<(Question, Arc<[u8]>)> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(next) = state.next() {
                return Some(next);
            }
            let woken = self.changed.wait_timeout(state, REST);
            let (guard, time) = woken.unwrap_or_else(PoisonError::into_inner);
            state = guard;
            if time.timed_out() {
                // Takes a moment, and the interface may need the lock.
                drop(state);
                desk.rest();
                state = self.lock();
            }
        }
    }
}

/// Has a picture opened, and gives the part of it. It may have fewer pixels than were asked
/// for, but it is all of the part.
fn open(
    desk: &mut Desk,
    picture: &[u8],
    &Question { page, part, .. }: &Question,
    given_up: &dyn Fn() -> bool,
) -> Drawn {
    let file = held(picture).map_err(PreviewError::NoHelper)?;
    let is_all = covers_all(page, part);
    let side = if is_all {
        Side::new(part.width.max(part.height))
    } else {
        Side::LARGEST
    };
    let patience = Patience {
        time: TIME,
        given_up,
    };
    let reply = desk.ask(&file, &Request::picture(side), patience)?;
    let picture = wire::parse_reply(reply, side)?.picture;
    if is_all {
        return Ok(picture);
    }
    Ok(cut(&picture, page, part).ok_or(Unreadable::Broken)?)
}
