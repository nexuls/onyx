//! [`Deck`]: the slides of a talk, wherever they come from (TLK-07).
//!
//! The speaker has the document itself. A guest gets only pictures from the host, which come
//! one after the other. The views of a talk ask both in the same way.

use std::rc::Rc;

use async_channel::Receiver;

pub use self::received::{Received, Sharpness};
pub use self::shot::Shot;
use crate::document::{Document, PageSize, Words};
use crate::picture::Picture;
use crate::queue::PreviewError;
use crate::wire::PagePart;

mod received;
mod shot;

/// The slides of a talk. A copy is the same deck.
#[derive(Clone, Debug)]
pub enum Deck {
    /// Of a document that is open here.
    Document(Rc<Document>),
    /// Pictures from somebody else.
    Received(Rc<Received>),
}

impl Deck {
    /// The sizes of all slides. There is at least one.
    #[must_use]
    pub fn pages(&self) -> &[PageSize] {
        match self {
            Self::Document(document) => &document.contents().pages,
            Self::Received(received) => received.pages(),
        }
    }

    /// What the speaker wrote below this slide. `None` if there are no notes at all.
    #[must_use]
    pub fn note(&self, slide: usize) -> Option<&str> {
        match self {
            Self::Document(document) => document.note(slide),
            Self::Received(received) => received.note(slide),
        }
    }

    /// Whether these are one and the same, and not only alike.
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Document(one), Self::Document(other)) => Rc::ptr_eq(one, other),
            (Self::Received(one), Self::Received(other)) => Rc::ptr_eq(one, other),
            (Self::Document(_), Self::Received(_)) | (Self::Received(_), Self::Document(_)) => {
                false
            }
        }
    }

    /// Prepares to ask for the picture of a part of a slide. The question does not keep the
    /// deck, and answers `None` when that is gone.
    pub fn part(
        &self,
        slide: usize,
        part: PagePart,
    ) -> impl FnOnce() -> Option<Receiver<Result<Picture, PreviewError>>> + use<> {
        let (document, received) = match self {
            Self::Document(it) => (Some(Rc::downgrade(it)), None),
            Self::Received(it) => (None, Some(Rc::downgrade(it))),
        };
        move || {
            let document = document.and_then(|it| it.upgrade());
            let received = received.and_then(|it| it.upgrade());
            let own = document.map(|it| it.part(slide, part));
            own.or_else(|| received.map(|it| it.part(slide, part)))
        }
    }

    /// Asks for the words on a slide. Pictures have none. It never waits.
    #[must_use]
    pub fn words(&self, slide: usize) -> Receiver<Result<Words, PreviewError>> {
        match self {
            Self::Document(document) => document.words(slide),
            Self::Received(_) => {
                let (answer, receiver) = async_channel::bounded(1);
                drop(answer.try_send(Ok(Words::default())));
                receiver
            }
        }
    }
}

impl From<&Rc<Document>> for Deck {
    fn from(document: &Rc<Document>) -> Self {
        Self::Document(Rc::clone(document))
    }
}
