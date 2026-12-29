//! [`Pictures`]: the slides as pictures, and in which order each guest gets them.
//!
//! The slide that is on comes first, then its neighbours, then small pictures of all slides
//! for the grid, and then the rest. Nobody is sent the whole file.

use std::sync::Arc;

use onyx_talk::{Detail, FromHost, Note, cut};

pub(super) use self::progress::Progress;

mod progress;
#[cfg(test)]
mod tests;

/// Slides that are most likely the next ones, counted from the one that is on.
const NEAR: [i64; 3] = [1, -1, 2];

/// A picture that was cut into messages.
type Cut = Arc<[Vec<u8>]>;

/// What there is of one slide. It comes bit by bit.
#[derive(Debug, Default)]
struct Slide {
    /// Its size and note, ready to be sent.
    words: Option<Arc<str>>,
    small: Option<Cut>,
    full: Option<Cut>,
}

/// All slides of one state of the file.
#[derive(Debug, Default)]
pub(super) struct Pictures {
    deck: u32,
    slides: Vec<Slide>,
    /// Which one is on.
    current: usize,
}

/// One thing that a guest gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Words(usize),
    Picture(usize, Detail),
}

/// What one is sent at a time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Next {
    Words(Arc<str>),
    Piece(Vec<u8>),
}

impl Pictures {
    /// Begins again, since the file has changed.
    pub(super) fn begin(&mut self, deck: u32, count: usize) {
        self.deck = deck;
        self.slides = std::iter::repeat_with(Slide::default).take(count).collect();
        self.current = self.current.min(count.saturating_sub(1));
    }

    pub(super) const fn show(&mut self, slide: usize) {
        self.current = slide;
    }

    pub(super) fn describe(&mut self, slide: u32, size: (f32, f32), note: Option<Note>) {
        let deck = self.deck;
        let words = FromHost::Slide {
            deck,
            slide,
            size,
            note,
        };
        if let Some(place) = self.slide_mut(slide) {
            place.words = Some(words.write().into());
        }
    }

    /// Takes a picture that was made of the file in this state. One that comes late or is too
    /// large is left out.
    pub(super) fn add(&mut self, deck: u32, slide: u32, detail: Detail, picture: &[u8]) {
        if deck != self.deck {
            return;
        }
        let pieces = cut(deck, slide, detail, picture).map(Cut::from);
        if let Some(place) = self.slide_mut(slide) {
            match detail {
                Detail::Small => place.small = pieces,
                Detail::Full => place.full = pieces,
            }
        }
    }

    fn slide_mut(&mut self, slide: u32) -> Option<&mut Slide> {
        self.slides.get_mut(usize::try_from(slide).ok()?)
    }

    fn picture(&self, slide: usize, detail: Detail) -> Option<&Cut> {
        let slide = self.slides.get(slide)?;
        match detail {
            Detail::Small => slide.small.as_ref(),
            Detail::Full => slide.full.as_ref(),
        }
    }

    /// The slide that is on, and then the others from near to far.
    fn near_to_far(&self) -> impl Iterator<Item = usize> {
        let (current, count) = (self.current, self.slides.len());
        let others =
            (1..count).flat_map(move |far| [Some(current + far), current.checked_sub(far)]);
        let others = others.flatten().filter(move |it| *it < count);
        std::iter::once(current).chain(others)
    }

    /// Everything, in the order in which a guest needs it.
    fn order(&self) -> impl Iterator<Item = Item> {
        let here = |far: i64| self.current.checked_add_signed(isize::try_from(far).ok()?);
        let first = std::iter::once(0).chain(NEAR).filter_map(here);
        let both = |detail| move |slide| [Item::Words(slide), Item::Picture(slide, detail)];
        let first = first.flat_map(both(Detail::Full));
        let small = self.near_to_far().flat_map(both(Detail::Small));
        let rest = self.near_to_far();
        first
            .chain(small)
            .chain(rest.map(|slide| Item::Picture(slide, Detail::Full)))
    }
}
