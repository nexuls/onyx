//! What the user does: play, pause, jump, and look at single pictures.

use std::time::{Duration, Instant};

use super::{Phase, Player, State};
use crate::film::Size;
use crate::settings::Loudness;

/// So much is left when somebody jumps to the end, so that it ends by itself with the last
/// picture.
const REST: f64 = 0.3;

/// How many pictures are fetched for a step back. The next steps then take no time.
const BATCH: u32 = 12;

/// So long pictures of another size need, at most, before they can take over.
const LEAD: f64 = 0.4;

/// So soon after the start of a chapter, back means the one before.
const JUST: Duration = Duration::from_secs(3);

impl<P: Clone + Send + 'static> Player<P> {
    /// Goes on, or begins again after the end. Where nothing could be read, it tries again.
    pub fn play(&mut self) {
        match self.phase {
            Phase::Ended => self.seek(Duration::ZERO),
            // The file may be there again, or longer.
            Phase::Cut | Phase::Idle | Phase::Failed(_) => {
                self.jump.get_or_insert(self.deck.at(Instant::now()));
            }
            Phase::Fresh | Phase::Filling | Phase::Ready | Phase::Back(_) | Phase::Growing(_) => {}
        }
        self.wants_to_play = true;
        self.past.clear();
        self.go();
    }

    /// Stands still.
    pub fn pause(&mut self) {
        self.wants_to_play = false;
        self.deck.stop();
    }

    /// One or the other. While it waits, the user has already said that it shall play.
    pub fn toggle(&mut self) {
        match self.state() {
            State::Playing | State::Waiting => self.pause(),
            State::Paused | State::Ended | State::Cut | State::Failed => self.play(),
        }
    }

    /// Goes to a place. The decoders follow a moment later, as there may come more jumps.
    pub fn seek(&mut self, to: Duration) {
        if matches!(self.phase, Phase::Failed(_)) {
            return;
        }
        let end = self.film.duration.map(|end| end.as_secs_f64() - REST);
        let to = to.as_secs_f64();
        self.jump = Some(end.map_or(to, |end| to.min(end.max(0.0))));
        // What is heard would belong to another place.
        self.deck.stop();
    }

    /// Goes by so many seconds.
    pub fn seek_by(&mut self, seconds: f64) {
        let to = (self.place().as_secs_f64() + seconds).max(0.0);
        self.seek(Duration::try_from_secs_f64(to).unwrap_or_default());
    }

    /// Goes to a part of the whole, from 0 to 1.
    pub fn seek_to_part(&mut self, part: f64) {
        if let Some(duration) = self.film.duration {
            self.seek(duration.mul_f64(part.clamp(0.0, 1.0)));
        }
    }

    /// Goes to the next chapter, or to the start of this one, or of the one before it.
    pub fn seek_chapter(&mut self, is_next: bool) {
        let place = self.place();
        let starts = self.film.chapters.iter().map(|chapter| chapter.start);
        let to = if is_next {
            starts.clone().find(|start| *start > place)
        } else {
            let mut before = starts.filter(|start| *start + JUST < place);
            Some(before.next_back().unwrap_or_default())
        };
        if let Some(to) = to.filter(|_| !self.film.chapters.is_empty()) {
            self.seek(to);
        }
    }

    /// Shows the next picture and stands still.
    pub fn step_on(&mut self) {
        self.pause();
        if !matches!(self.phase, Phase::Ready | Phase::Filling) || self.jump.is_some() {
            return;
        }
        let Some(next) = self.ahead.pop_front().or_else(|| self.take()) else {
            return;
        };
        self.deck.skip_to(next.at);
        self.past.extend(self.current.replace(next));
        self.stats.shown += 1;
    }

    /// Shows the picture before this one and stands still.
    pub fn step_back(&mut self) {
        self.pause();
        if matches!(self.phase, Phase::Back(_) | Phase::Fresh | Phase::Idle) || self.jump.is_some()
        {
            return;
        }
        let Some(current) = self.current.clone() else {
            return;
        };
        if let Some(before) = self.past.pop() {
            self.ahead.push_front(current);
            self.show_past(before);
            return;
        }
        if current.at < self.picture_time() / 2.0 {
            return;
        }
        let from = current.at - f64::from(BATCH) * self.picture_time();
        let from = from.max(0.0);
        self.ahead.clear();
        self.resized = None;
        self.pictures = self.open_pictures(from);
        self.sound = self.open_sound(from);
        let queue = self.sound.as_ref().map(|sound| sound.queue.clone());
        self.deck.load(queue, from);
        self.deck.skip_to(current.at);
        self.phase = Phase::Back(current.at);
    }

    pub(super) fn show_past(&mut self, shot: super::Shot<P>) {
        self.deck.skip_to(shot.at);
        self.current = Some(shot);
        self.stats.shown += 1;
    }

    /// Pictures of this size from now on.
    pub fn set_size(&mut self, size: Size) {
        if self.look.size == size {
            return;
        }
        self.look.size = size;
        self.exchange_pictures();
    }

    /// Lays one of [`crate::Film::subtitles`] over the pictures, or none any more. Only for
    /// those that are pictures of words.
    pub fn set_burnt(&mut self, track: Option<usize>) {
        if self.burnt != track {
            self.burnt = track;
            self.exchange_pictures();
        }
    }

    /// Lets new pictures take over. The film goes on meanwhile.
    fn exchange_pictures(&mut self) {
        self.resized = None;
        if matches!(self.phase, Phase::Failed(_) | Phase::Idle) || self.jump.is_some() {
            return;
        }
        let place = self.place().as_secs_f64();
        let from = match (self.state(), &self.current) {
            // On the same places as the old ones, or the film would jump by half a picture.
            (State::Playing, Some(shot)) => {
                let ahead = LEAD * self.speed().factor() + place - shot.at;
                let steps = (ahead / self.picture_time()).ceil().max(0.0);
                shot.at + steps * self.picture_time()
            }
            (_, Some(shot)) => shot.at,
            (_, None) => return,
        };
        self.resized = self.open_pictures(from);
    }

    /// Hears another one of [`crate::Film::sounds`].
    pub fn set_track(&mut self, track: usize) {
        if track == self.track || track >= self.film.sounds.len() {
            return;
        }
        self.track = track;
        self.exchange_sound();
    }

    /// Brings quiet and loud parts closer together, or not any more.
    pub fn set_loudness(&mut self, loudness: Loudness) {
        if self.look.loudness != loudness {
            self.look.loudness = loudness;
            self.exchange_sound();
        }
    }

    /// Lets another sound take over at this place. After a jump it is opened anyway.
    fn exchange_sound(&mut self) {
        if self.jump.is_none() && self.sound.is_some() {
            let place = self.place().as_secs_f64();
            self.sound = self.open_sound(place);
            let queue = self.sound.as_ref().map(|sound| sound.queue.clone());
            self.deck.exchange(queue, place);
        }
    }
}
