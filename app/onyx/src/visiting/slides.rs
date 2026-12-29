//! [`Slides`]: what a guest has got of the slides, in whatever order it came.

use std::collections::BTreeMap;
use std::rc::Rc;

use onyx_guests::talk::{Detail, View, Whole};
use onyx_guests_ui::Described;
use onyx_preview::{PageSize, Received, Sharpness};

/// Until its size is told, a slide is as wide as most of them.
const USUAL: PageSize = PageSize {
    width: 960.0,
    height: 540.0,
};

/// More slides than any talk has. The number comes from another computer, and room is made
/// for all of them.
const MOST: usize = 10_000;

/// So many pictures can come before it is known how many slides there are.
const EARLY: usize = 64;

/// The slides of one state of the file.
#[derive(Default)]
pub(super) struct Slides {
    /// Which state that is.
    deck: u32,
    told: BTreeMap<usize, (PageSize, String)>,
    early: Vec<Whole>,
    received: Option<Rc<Received>>,
}

impl Slides {
    /// The talk stands here. Whether there are other slides with that.
    pub(super) fn turn_to(&mut self, view: View) -> bool {
        let count = usize::try_from(view.count()).unwrap_or(MOST).min(MOST);
        self.belongs(view.deck());
        let has_all = |it: &Rc<Received>| it.count() == count;
        // An older state is only a late word about what is over.
        if view.deck() != self.deck || self.received.as_ref().is_some_and(has_all) {
            return false;
        }
        self.received = Received::new(self.pages(count)).map(Rc::new);
        for picture in std::mem::take(&mut self.early) {
            self.take(&picture);
        }
        true
    }

    /// Notes what was told about a slide. Whether [`Self::renew`] should follow.
    pub(super) fn describe(&mut self, slide: &Described) -> bool {
        let number = usize::try_from(slide.slide).unwrap_or(MOST);
        if !self.belongs(slide.deck) || number >= MOST {
            return false;
        }
        let (width, height) = slide.size;
        let is_length = |it: f32| it.is_finite() && (1.0..100_000.0).contains(&it);
        let size = if is_length(width) && is_length(height) {
            PageSize { width, height }
        } else {
            USUAL
        };
        let note = slide.note.as_ref().map(|it| it.as_str().to_owned());
        self.told.insert(number, (size, note.unwrap_or_default()));
        true
    }

    /// Shows what was told, with the pictures that are here.
    pub(super) fn renew(&mut self) {
        if let Some(received) = &self.received {
            let pages = self.pages(received.count());
            self.received = received.described(pages).map(Rc::new);
        }
    }

    /// Takes a picture that has come.
    pub(super) fn take(&mut self, picture: &Whole) {
        if !self.belongs(picture.deck) {
            return;
        }
        let Some(received) = &self.received else {
            if self.early.len() < EARLY {
                self.early.push(picture.clone());
            }
            return;
        };
        if let Ok(slide) = usize::try_from(picture.slide) {
            let sharpness = match picture.detail {
                Detail::Small => Sharpness::Small,
                Detail::Full => Sharpness::Full,
            };
            received.take(slide, sharpness, picture.data.clone());
        }
    }

    /// The slides, once it is known how many there are.
    pub(super) fn received(&self) -> Option<Rc<Received>> {
        self.received.clone()
    }

    /// Whether something is of the newest state of the file. A newer one begins it.
    fn belongs(&mut self, deck: u32) -> bool {
        if deck > self.deck {
            *self = Self {
                deck,
                ..Self::default()
            };
        }
        deck == self.deck
    }

    fn pages(&self, count: usize) -> Vec<(PageSize, String)> {
        let page = |slide| self.told.get(&slide).cloned();
        (0..count)
            .map(|slide| page(slide).unwrap_or((USUAL, String::new())))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use onyx_guests::talk::Scene;

    use super::*;

    fn view(deck: u32, count: u32) -> View {
        View::new(deck, 0, count, Scene::Slide).unwrap()
    }

    fn picture(deck: u32, slide: u32) -> Whole {
        // Only the first bytes are looked at before somebody wants to see it.
        let data = b"\x89PNG\r\n\x1a\n".to_vec();
        Whole {
            deck,
            slide,
            detail: Detail::Full,
            data,
        }
    }

    fn told(deck: u32, slide: u32, size: (f32, f32)) -> Described {
        Described {
            deck,
            slide,
            size,
            note: Some("Hello".to_owned().into()),
        }
    }

    #[test]
    fn slides_come_in_any_order() {
        let mut slides = Slides::default();
        slides.take(&picture(3, 1));
        assert!(slides.describe(&told(3, 0, (4.0, 3.0))));
        assert!(slides.turn_to(view(3, 5)), "there were none before");
        assert!(!slides.turn_to(view(3, 5)));
        let received = slides.received().unwrap();
        assert_eq!((received.count(), received.loaded()), (5, 1));
        // What is told later keeps the pictures.
        slides.describe(&told(3, 1, (f32::NAN, 0.0)));
        slides.renew();
        assert!(slides.received().unwrap().has(1));
    }

    #[test]
    fn another_file_begins_anew_and_the_old_one_is_over() {
        let mut slides = Slides::default();
        slides.turn_to(view(0, 5));
        slides.take(&picture(1, 0));
        assert!(slides.received().is_none());
        assert!(!slides.turn_to(view(0, 5)) && !slides.describe(&told(0, 0, (4.0, 3.0))));
        assert!(slides.turn_to(view(1, 2)));
        slides.take(&picture(0, 1));
        assert_eq!(slides.received().unwrap().loaded(), 1);
    }

    #[test]
    fn nobody_makes_room_for_millions_of_slides() {
        let mut slides = Slides::default();
        slides.turn_to(view(0, u32::MAX));
        assert_eq!(slides.received().unwrap().count(), MOST);
    }
}
