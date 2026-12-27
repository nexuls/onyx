//! [`Deck`]: what the player and the thread of the loudspeaker share: the mixer, and the
//! clock that follows it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::clock::Clock;
use crate::mixer::{Chunk, Mixer};
use crate::queue::Queue;
use crate::settings::{Speed, Volume};

pub(crate) struct Deck(Mutex<Inside>);

struct Inside {
    mixer: Mixer,
    clock: Clock,
    /// When it was stopped, or began.
    resting: Option<Instant>,
    /// When somebody took sound last, or should have begun to.
    taken: Instant,
}

impl Deck {
    pub(crate) fn new() -> Self {
        Self(Mutex::new(Inside {
            mixer: Mixer::new(),
            clock: Clock::standing(0.0, 1.0),
            resting: Some(Instant::now()),
            taken: Instant::now(),
        }))
    }

    /// Fills a buffer that is heard from this moment on.
    pub(crate) fn fill(&self, out: &mut [f32], when: Instant) {
        let mut inside = self.lock();
        let given = inside.mixer.fill(out);
        inside.taken = Instant::now();
        if !inside.mixer.is_running() {
            return;
        }
        if given.is_dry {
            inside.clock.stop(when);
        } else if let Some(place) = given.from {
            inside.clock.report(place, when);
        }
    }

    /// Begins anew at this place, and stands still there.
    pub(crate) fn load(&self, queue: Option<Arc<Queue<Chunk>>>, from: f64) {
        let mut inside = self.lock();
        inside.mixer.load(queue, from);
        inside.mixer.run(false);
        inside.clock.stop(Instant::now());
        inside.move_to(from);
    }

    /// Goes on with another sound at the same place.
    pub(crate) fn exchange(&self, queue: Option<Arc<Queue<Chunk>>>, from: f64) {
        self.lock().mixer.load(queue, from);
    }

    pub(crate) fn run(&self) {
        let mut inside = self.lock();
        inside.mixer.run(true);
        inside.resting = None;
        inside.taken = Instant::now();
    }

    pub(crate) fn stop(&self) {
        let mut inside = self.lock();
        inside.mixer.run(false);
        let now = Instant::now();
        inside.clock.stop(now);
        inside.resting.get_or_insert(now);
    }

    /// Goes to a later place without stopping, for example to a single picture.
    pub(crate) fn skip_to(&self, place: f64) {
        let mut inside = self.lock();
        inside.mixer.skip_to(place);
        inside.move_to(place);
    }

    /// The place in the film at a moment, in seconds.
    pub(crate) fn at(&self, now: Instant) -> f64 {
        self.lock().clock.at(now).max(0.0)
    }

    /// Nothing was played for so long.
    pub(crate) fn rests_for(&self, time: Duration) -> bool {
        self.lock()
            .resting
            .is_some_and(|since| since.elapsed() >= time)
    }

    /// Something is played, but nobody has taken it for so long.
    pub(crate) fn is_ignored_for(&self, time: Duration) -> bool {
        let inside = self.lock();
        inside.resting.is_none() && inside.taken.elapsed() >= time
    }

    pub(crate) fn is_sound_over(&self) -> bool {
        self.lock().mixer.is_over()
    }

    pub(crate) fn set_speed(&self, speed: Speed) {
        let mut inside = self.lock();
        inside.mixer.set_speed(speed.factor());
        inside.clock.set_speed(speed.factor(), Instant::now());
    }

    pub(crate) fn set_volume(&self, volume: Volume) {
        self.lock().mixer.set_level(volume.level());
    }

    /// Nothing is ever half changed here, so a panic elsewhere does no harm.
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Inside {
    const fn move_to(&mut self, place: f64) {
        self.clock.move_to(place);
    }
}
