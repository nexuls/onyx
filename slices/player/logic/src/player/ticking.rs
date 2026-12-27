//! What happens by itself: decoders are started, and each picture comes when it is due.

use std::time::{Duration, Instant};

use super::{PICTURES, Phase, Player, Shot};
use crate::decoder::why_nothing;

/// Jumps that follow each other faster than this count as one, unless the last one has
/// shown its picture.
const HASTE: Duration = Duration::from_millis(120);

/// What is drawn now is seen a little later, half a refresh of most screens.
const LATER: Duration = Duration::from_millis(8);

/// How often to look for something that comes from another thread.
const SOON: Duration = Duration::from_millis(4);
const LEAST: Duration = Duration::from_millis(1);
/// The bar has to go on as well.
const MOST: Duration = Duration::from_millis(100);

/// Enough pictures to begin. After it had to wait there have to be more, or it would have to
/// wait again at once.
const ENOUGH: usize = 3;

/// So far a picture may be behind the sound, in seconds, before the sound waits for it.
const PATIENCE: f64 = 0.5;

impl<P: Clone + Send + 'static> Player<P> {
    /// Finds the picture for this moment. Call it before each frame while
    /// [`Player::is_moving`], and also several times a second while nobody looks.
    pub fn tick(&mut self, now: Instant) {
        self.begin_jump(now);
        match self.phase {
            Phase::Fresh => self.begin(now),
            Phase::Back(place) => self.arrive_back(place),
            Phase::Filling => self.go_when_filled(),
            Phase::Ready => {
                if self.wants_to_play {
                    self.go_on(now);
                }
            }
            Phase::Growing(since) => self.look_for_more(since, now),
            Phase::Idle | Phase::Ended | Phase::Cut | Phase::Failed(_) => {}
        }
        self.change_size();
    }

    /// How long nothing can change, for whoever wants to sleep until [`Player::tick`].
    #[must_use]
    pub fn rest(&self, now: Instant) -> Option<Duration> {
        if !self.is_moving() {
            return None;
        }
        let is_steady = self.jump.is_none() && self.resized.is_none();
        let next = match &self.phase {
            Phase::Ready if self.film.vision.is_none() => Some(MOST),
            Phase::Ready => self.ahead.front().map(|next| {
                let left = (next.at - self.deck.at(now + LATER)) / self.speed().factor();
                Duration::try_from_secs_f64(left).unwrap_or_default()
            }),
            Phase::Growing(_) => Some(MOST),
            Phase::Fresh
            | Phase::Filling
            | Phase::Back(_)
            | Phase::Idle
            | Phase::Ended
            | Phase::Cut
            | Phase::Failed(_) => None,
        };
        let next = next.filter(|_| is_steady).unwrap_or(SOON);
        Some(next.clamp(LEAST, MOST))
    }

    /// Starts the decoders at the place where the user wants to go.
    fn begin_jump(&mut self, now: Instant) {
        let Some(to) = self.jump else {
            return;
        };
        let is_busy = matches!(self.phase, Phase::Fresh)
            && (self.started).is_some_and(|started| now.saturating_duration_since(started) < HASTE);
        if is_busy {
            return;
        }
        // Always where a picture begins. Another size of the same one could else be the next.
        let time = self.picture_time();
        let to = (to / time + 0.01).floor() * time;
        self.jump = None;
        self.started = Some(now);
        self.ahead.clear();
        self.past.clear();
        self.resized = None;
        // The old ones end first, so that both do not need the processor.
        (self.pictures, self.sound) = (None, None);
        self.pictures = self.open_pictures(to);
        self.sound = self.open_sound(to);
        let queue = self.sound.as_ref().map(|sound| sound.queue.clone());
        self.deck.load(queue, to);
        self.phase = Phase::Fresh;
    }

    pub(super) fn take(&self) -> Option<Shot<P>> {
        self.pictures.as_ref()?.stream.queue.pop()
    }

    /// Whether no more pictures come.
    fn is_blind(&self) -> bool {
        let pictures = self.pictures.as_ref();
        self.ahead.is_empty() && pictures.is_none_or(|it| it.stream.queue.is_over())
    }

    /// Shows the first picture as soon as it is there, before anything is heard.
    fn begin(&mut self, now: Instant) {
        if let Some(first) = self.take() {
            self.current = Some(first);
            self.stats.shown += 1;
            self.phase = Phase::Filling;
            self.go_when_filled();
            return;
        }
        if !self.is_blind() {
            return;
        }
        let sound = self.sound.as_ref();
        if sound.is_some_and(|sound| !sound.queue.is_over()) {
            // Music, or the pictures end before the sound.
            if sound.is_some_and(|sound| sound.queue.has(1)) {
                self.phase = Phase::Filling;
                self.go_when_filled();
            }
            return;
        }
        let of_pictures = self.pictures.as_ref().and_then(|it| it.stream.error());
        let error = of_pictures.or_else(|| self.sound.as_ref()?.error());
        if let Some(error) = error {
            self.phase = Phase::Failed(error);
            return;
        }
        // Nobody has seen anything of it, not even at the beginning.
        let has_nothing = self.stats.shown == 0 && self.deck.at(now) < 1e-3;
        if has_nothing && !self.is_growing() {
            self.phase = Phase::Failed(why_nothing(&self.film));
            return;
        }
        // Some files say that they are longer than they are.
        self.run_out(now);
    }

    fn go_when_filled(&mut self) {
        let enough = if self.stats.stalls > 0 {
            PICTURES
        } else {
            ENOUGH
        };
        let pictures = self.pictures.as_ref();
        let has_pictures = pictures
            .is_none_or(|pictures| pictures.stream.queue.has(enough) || !self.ahead.is_empty());
        let has_sound = (self.sound.as_ref()).is_none_or(|sound| sound.queue.has(ENOUGH));
        if has_pictures && has_sound {
            self.phase = Phase::Ready;
            self.go();
        }
    }

    /// Lets the sound go, if everything is there and the user wants it.
    pub(super) fn go(&self) {
        if self.wants_to_play && matches!(self.phase, Phase::Ready) && self.jump.is_none() {
            self.deck.run();
            self.speaker.wake();
        }
    }

    fn go_on(&mut self, now: Instant) {
        let time = self.deck.at(now + LATER);
        let mut due = None;
        loop {
            if self.ahead.is_empty() {
                self.ahead.extend(self.take());
            }
            let Some(next) = self.ahead.pop_front_if(|next| next.at <= time) else {
                break;
            };
            if due.replace(next).is_some() {
                self.stats.dropped += 1;
            }
        }
        if let Some(due) = due {
            let late = Duration::try_from_secs_f64(time - due.at);
            self.stats.late = late.unwrap_or_default();
            self.current = Some(due);
            self.stats.shown += 1;
        }
        let last = self.current.as_ref().map(|shot| shot.at);
        if self.is_blind() {
            let is_seen = last.is_none_or(|last| time >= last + self.picture_time());
            if is_seen && (self.sound.is_none() || self.deck.is_sound_over()) {
                self.run_out(now);
            }
        } else if self.ahead.is_empty() && last.is_some_and(|last| time > last + PATIENCE) {
            self.deck.stop();
            self.stats.stalls += 1;
            self.phase = Phase::Filling;
        }
    }

    /// Collects the pictures before this place, and shows the last one of them.
    fn arrive_back(&mut self, place: f64) {
        let half = self.picture_time() / 2.0;
        while let Some(shot) = self.take() {
            if shot.at < place - half {
                self.past.push(shot);
                continue;
            }
            self.ahead.push_back(shot);
            break;
        }
        if self.ahead.is_empty() && !self.is_blind() {
            return;
        }
        self.phase = Phase::Ready;
        if let Some(before) = self.past.pop() {
            self.show_past(before);
        }
        self.go();
    }

    /// Goes over to pictures of another size, as soon as they are there.
    fn change_size(&mut self) {
        let Some(resized) = &self.resized else {
            return;
        };
        let is_going = self.wants_to_play && matches!(self.phase, Phase::Ready);
        let time = self.deck.at(Instant::now() + LATER);
        let queue = &resized.stream.queue;
        if queue.is_over() {
            // It ended before they came. The old ones are only less sharp.
            self.resized = None;
            return;
        }
        let first = self.ahead.front().map(|shot| shot.at);
        let from = resized.from;
        let is_time = !is_going || first.is_none_or(|first| first >= from) || time >= from;
        if !is_time || !queue.has(if is_going { ENOUGH } else { 1 }) {
            return;
        }
        self.pictures = self.resized.take();
        self.ahead.clear();
        if !is_going {
            self.current = self.take().or(self.current.take());
        }
    }
}
