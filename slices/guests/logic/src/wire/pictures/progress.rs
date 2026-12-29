//! [`Progress`]: which slides one guest has got.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use onyx_talk::Detail;

use super::{Cut, Item, Next, Pictures};

/// Pictures that are sent in part. The guest keeps a few more, and drops the others, so with
/// that many even the slide that is on has to wait until one is complete.
const OPEN: usize = 6;

#[derive(Debug, Default)]
pub(in crate::wire) struct Progress {
    deck: u32,
    sent: BTreeSet<Item>,
    /// The words of each slide, which are sent again when the speaker hides the notes.
    told: BTreeMap<usize, Arc<str>>,
    /// The last one goes on. The others had to wait for something more urgent.
    begun: Vec<Begun>,
}

#[derive(Debug)]
struct Begun {
    item: Item,
    pieces: Cut,
    next: usize,
}

impl Progress {
    /// What this guest needs most. `None` if there is nothing for them now.
    pub(in crate::wire) fn next(&mut self, all: &Pictures) -> Option<Next> {
        if self.deck != all.deck {
            *self = Self {
                deck: all.deck,
                ..Self::default()
            };
        }
        let on = Item::Picture(all.current, Detail::Full);
        let is_other = self.begun.last().is_none_or(|it| it.item != on);
        if is_other && !self.sent.contains(&on) {
            // It may have been begun before, when it was on already.
            if let Some(at) = self.begun.iter().position(|it| it.item == on) {
                let begun = self.begun.remove(at);
                self.begun.push(begun);
            } else if self.begun.len() < OPEN && all.picture(all.current, Detail::Full).is_some() {
                return self.start(all);
            }
        }
        if self.begun.is_empty() {
            return self.start(all);
        }
        self.go_on()
    }

    /// Begins with the first of all that was not sent yet.
    fn start(&mut self, all: &Pictures) -> Option<Next> {
        let is_done =
            |item: &Item| self.sent.contains(item) || self.begun.iter().any(|it| it.item == *item);
        let is_told = |slide: &usize, words: &Arc<str>| {
            (self.told.get(slide)).is_some_and(|told| Arc::ptr_eq(told, words))
        };
        let found = all.order().find_map(|item| match item {
            Item::Words(slide) => {
                let words = all.slides.get(slide)?.words.as_ref()?;
                (!is_told(&slide, words)).then(|| Err((slide, Arc::clone(words))))
            }
            Item::Picture(slide, detail) => {
                let pieces = all.picture(slide, detail)?;
                (!is_done(&item)).then(|| Ok((item, Arc::clone(pieces))))
            }
        })?;
        match found {
            Err((slide, words)) => {
                self.told.insert(slide, Arc::clone(&words));
                Some(Next::Words(words))
            }
            Ok((item, pieces)) => {
                let next = 0;
                self.begun.push(Begun { item, pieces, next });
                self.go_on()
            }
        }
    }

    fn go_on(&mut self) -> Option<Next> {
        let begun = self.begun.last_mut()?;
        let piece = begun.pieces.get(begun.next)?.clone();
        begun.next += 1;
        if begun.next == begun.pieces.len() {
            self.sent.insert(begun.item);
            self.begun.pop();
        }
        Some(Next::Piece(piece))
    }
}
