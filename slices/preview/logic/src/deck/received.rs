//! [`Received`]: slides that come as pictures, one after the other.
//!
//! They stay packed, as all slides of a talk together would take hundreds of megabytes. They
//! are from another computer, so only a helper opens them. Whoever asks for a slide that is
//! not here yet gets the answer when it comes.

use std::io;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use async_channel::Receiver;
use image::ImageFormat;

use self::line::{Line, Packed, Question, State};
use crate::document::{Contents, Desk, PageSize};
use crate::picture::Picture;
use crate::queue::PreviewError;
use crate::wire::PagePart;

mod cutting;
mod line;
#[cfg(test)]
mod tests;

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
    held: Arc<Held>,
}

/// Lets the thread go when the last deck with these pictures is gone.
#[derive(Debug)]
struct Held(Arc<Line>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.close();
    }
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
        let (pages, notes) = checked(slides)?;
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
        let held = Arc::new(Held(line));
        Some(Self { pages, notes, held })
    }

    /// The same pictures with other sizes and notes, which come later than the first pictures.
    /// `None` as for [`Self::new`], and if it is another number of slides.
    #[must_use]
    pub fn described(&self, slides: Vec<(PageSize, String)>) -> Option<Self> {
        let (pages, notes) = checked(slides).filter(|it| it.0.len() == self.pages.len())?;
        let held = Arc::clone(&self.held);
        Some(Self { pages, notes, held })
    }

    /// How many slides there are.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.pages.len()
    }

    /// Whether this slide can be shown as it is meant to be.
    #[must_use]
    pub fn has(&self, slide: usize) -> bool {
        let state = self.line().lock();
        state.slides.get(slide).is_some_and(|it| it.full.is_some())
    }

    /// How many slides that are.
    #[must_use]
    pub fn loaded(&self) -> usize {
        let state = self.line().lock();
        state.slides.iter().filter(|it| it.full.is_some()).count()
    }

    fn line(&self) -> &Line {
        &self.held.0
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
        let mut state = self.line().lock();
        if let Some(packed) = state.slides.get_mut(slide) {
            let place = match sharpness {
                Sharpness::Small => &mut packed.small,
                Sharpness::Full => &mut packed.full,
            };
            *place = Some(picture.into());
        }
        drop(state);
        self.line().changed.notify_all();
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
        let mut state = self.line().lock();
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
        self.line().changed.notify_all();
        receiver
    }
}

/// The sizes and the notes, if there can be such slides.
fn checked(slides: Vec<(PageSize, String)>) -> Option<(Vec<PageSize>, Vec<String>)> {
    let (pages, notes) = slides.into_iter().unzip();
    let outline = Vec::new();
    let Contents { pages, .. } = Contents { pages, outline }.checked()?;
    Some((pages, notes))
}
