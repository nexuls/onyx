//! What happens when nothing more comes: the film is over, or it breaks off, or somebody is
//! still writing the file. And letting go of the file, for a drive that shall leave.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Phase, Pictures, Player};
use crate::stream::Stream;

/// So long there has to be more of a file before it is opened again. Each time costs a
/// moment, so that a recording that is watched live would else only stutter.
const MORE: Duration = Duration::from_secs(2);

/// The last sound and the last picture may be missing, or a little later than was said.
const NEARLY: Duration = Duration::from_secs(2);

impl<P: Clone + Send + 'static> Player<P> {
    /// Nothing more comes at this place.
    pub(super) fn run_out(&mut self, now: Instant) {
        let place = self.deck.at(now);
        self.deck.stop();
        // Of other files the length is only a guess.
        let told = self.film.duration.filter(|_| self.film.knows_length);
        let is_early = told.is_some_and(|told| {
            let nearly = told.saturating_sub(NEARLY.max(told / 100));
            place < nearly.as_secs_f64()
        });
        if (is_early || told.is_none()) && self.is_growing() {
            if told.is_none() && self.film.duration.is_some() {
                // What was guessed at the beginning is wrong by now.
                Arc::make_mut(&mut self.film).duration = None;
            }
            self.phase = Phase::Growing(now);
            return;
        }
        self.wants_to_play = false;
        if is_early {
            self.phase = Phase::Cut;
            return;
        }
        if let Some(duration) = self.film.duration {
            self.deck.skip_to(duration.as_secs_f64());
        }
        self.phase = Phase::Ended;
    }

    /// Whether the file has become longer since it was opened.
    pub(super) fn is_growing(&self) -> bool {
        let pictures = self.pictures.as_ref().map(|it| &it.stream);
        pictures.is_some_and(Stream::has_grown)
            || self.sound.as_ref().is_some_and(Stream::has_grown)
    }

    /// Opens the file again where it ended before.
    pub(super) fn look_for_more(&mut self, since: Instant, now: Instant) {
        if now.saturating_duration_since(since) >= MORE {
            self.jump.get_or_insert(self.deck.at(now));
        }
    }

    /// Closes the file and stands still. It is opened again when it shall go on.
    pub fn let_go(&mut self) {
        let place = self.place().as_secs_f64();
        self.pause();
        (self.pictures, self.resized, self.sound) = (None::<Pictures<P>>, None, None);
        self.ahead.clear();
        self.past.clear();
        match self.phase {
            Phase::Ended | Phase::Cut | Phase::Failed(_) => {}
            Phase::Fresh
            | Phase::Filling
            | Phase::Ready
            | Phase::Back(_)
            | Phase::Growing(_)
            | Phase::Idle => {
                self.deck.load(None, place);
                self.jump = None;
                self.phase = Phase::Idle;
            }
        }
    }
}
