//! [`Mixer`]: turns decoded sound into what the loudspeaker wants next, at the chosen speed
//! and loudness, and knows which place of the film that is.

use std::sync::Arc;

use crate::queue::Queue;
use crate::stretch::{Frame, HOP, RATE, Stretch, frames};

/// Sound as it is decoded.
pub(crate) type Chunk = Vec<Frame>;

/// It begins and ends within so many frames, 5 ms, as anything faster is heard as a click.
const EDGE: f32 = 240.0;

/// What a loudspeaker was given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Given {
    /// The place in the film of the first frame. `None` if it was only silence.
    pub(crate) from: Option<f64>,
    /// The sound was not there in time.
    pub(crate) is_dry: bool,
}

pub(crate) struct Mixer {
    source: Source,
    speed: f64,
    /// Set by the user, and what it is at the moment.
    wanted: f32,
    level: f32,
    is_running: bool,
    /// From silence to all of the sound, for the beginning and the end.
    gate: f32,
    /// The piece that is being heard, where it begins, and how much of it is used up.
    piece: Vec<Frame>,
    piece_from: f64,
    piece_speed: f64,
    used: usize,
}

enum Source {
    /// The film goes on without a sound.
    Silence(f64),
    Sound {
        queue: Arc<Queue<Chunk>>,
        stretch: Stretch,
    },
}

/// There is no piece in time.
struct Dry;

impl Mixer {
    pub(crate) const fn new() -> Self {
        Self {
            source: Source::Silence(0.0),
            speed: 1.0,
            wanted: 1.0,
            level: 1.0,
            is_running: false,
            gate: 0.0,
            piece: Vec::new(),
            piece_from: 0.0,
            piece_speed: 1.0,
            used: 0,
        }
    }

    /// Goes on with this sound, which begins at that place, or without any.
    pub(crate) fn load(&mut self, queue: Option<Arc<Queue<Chunk>>>, from: f64) {
        self.source = match queue {
            Some(queue) => Source::Sound {
                queue,
                stretch: Stretch::new(from),
            },
            None => Source::Silence(from),
        };
        self.piece.clear();
        (self.used, self.gate) = (0, 0.0);
    }

    pub(crate) const fn run(&mut self, is_running: bool) {
        self.is_running = is_running;
    }

    pub(crate) const fn is_running(&self) -> bool {
        self.is_running
    }

    pub(crate) const fn set_speed(&mut self, speed: f64) {
        self.speed = speed;
    }

    pub(crate) const fn set_level(&mut self, level: f32) {
        self.wanted = level;
    }

    /// Leaves out what comes before this place.
    pub(crate) fn skip_to(&mut self, place: f64) {
        self.piece.clear();
        self.used = 0;
        match &mut self.source {
            Source::Silence(at) => *at = place,
            Source::Sound { stretch, .. } => stretch.skip_to(place),
        }
    }

    /// All of the sound was given away.
    pub(crate) const fn is_over(&self) -> bool {
        matches!(self.source, Source::Silence(_))
    }

    /// Fills a buffer with frames for the left and right ear.
    pub(crate) fn fill(&mut self, out: &mut [f32]) -> Given {
        let mut given = Given {
            from: None,
            is_dry: false,
        };
        let (buffer, rest) = out.as_chunks_mut::<2>();
        rest.fill(0.0);
        for heard in buffer {
            *heard = [0.0; 2];
            if given.is_dry || (!self.is_running && self.gate <= 0.0) {
                continue;
            }
            if self.used >= self.piece.len() && self.refill().is_err() {
                // It comes back softly.
                (given.is_dry, self.gate) = (true, 0.0);
                continue;
            }
            if given.from.is_none() {
                let within = frames(self.used) * self.piece_speed / RATE;
                given.from = Some(self.piece_from + within);
            }
            let step = if self.is_running { 1.0 } else { -1.0 } / EDGE;
            self.gate = (self.gate + step).clamp(0.0, 1.0);
            self.level += (self.wanted - self.level).clamp(-1.0 / EDGE, 1.0 / EDGE);
            let frame = self.piece[self.used];
            self.used += 1;
            for (heard, sample) in heard.iter_mut().zip(frame) {
                *heard = sample * self.gate * self.level;
            }
        }
        given
    }

    fn refill(&mut self) -> Result<(), Dry> {
        (self.used, self.piece_speed) = (0, self.speed);
        if let Source::Sound { queue, stretch } = &mut self.source {
            while stretch.is_hungry() {
                match queue.pop() {
                    Some(chunk) => stretch.push(&chunk),
                    None if queue.is_over() => stretch.finish(),
                    None => {
                        self.piece.clear();
                        return Err(Dry);
                    }
                }
            }
            if let Some(place) = stretch.next(self.speed, &mut self.piece) {
                self.piece_from = place;
                return Ok(());
            }
            self.source = Source::Silence(stretch.place());
        }
        if let Source::Silence(place) = &mut self.source {
            self.piece_from = *place;
            *place += frames(HOP) * self.speed / RATE;
        }
        self.piece.clear();
        self.piece.resize(HOP, [0.0; 2]);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sound that is always 1, so that only the mixer changes it.
    fn mixer(chunks: usize) -> (Mixer, Arc<Queue<Chunk>>) {
        let queue = Arc::new(Queue::new(100));
        for _ in 0..chunks {
            assert!(queue.push(vec![[1.0; 2]; 4800]));
        }
        let mut mixer = Mixer::new();
        mixer.load(Some(Arc::clone(&queue)), 10.0);
        (mixer, queue)
    }

    fn fill(mixer: &mut Mixer, count: usize) -> (Vec<f32>, Given) {
        let mut out = vec![9.0; count * 2];
        let given = mixer.fill(&mut out);
        (out, given)
    }

    #[test]
    fn it_begins_and_ends_softly_and_tells_the_place() {
        let (mut mixer, _queue) = mixer(5);
        let (out, given) = fill(&mut mixer, 100);
        assert!(out.iter().all(|it| *it == 0.0) && given.from.is_none());
        mixer.run(true);
        let (out, given) = fill(&mut mixer, 480);
        assert_eq!(given.from, Some(10.0));
        assert!(out[0] < 0.01 && (out[959] - 1.0).abs() < 1e-3);
        mixer.run(false);
        let (out, given) = fill(&mut mixer, 480);
        assert!((given.from.unwrap() - 10.01).abs() < 1e-6);
        assert!(out[0] > 0.9 && out[959] == 0.0);
        // It goes on where it stopped, and not where it would be by now.
        mixer.run(true);
        let given = fill(&mut mixer, 480).1;
        assert!((given.from.unwrap() - 10.015).abs() < 1e-4);
    }

    #[test]
    fn when_the_sound_is_late_the_place_waits_for_it() {
        let (mut mixer, queue) = mixer(1);
        mixer.run(true);
        let given = fill(&mut mixer, 4800).1;
        assert!(given.is_dry);
        let given = fill(&mut mixer, 480).1;
        assert_eq!((given.from, given.is_dry), (None, true));
        assert!(queue.push(vec![[1.0; 2]; 4800]));
        let place = fill(&mut mixer, 480).1.from.unwrap();
        assert!(place > 10.0 && place < 10.1, "{place}");
    }

    #[test]
    fn after_the_sound_the_film_goes_on() {
        let (mut mixer, queue) = mixer(1);
        queue.finish();
        mixer.run(true);
        mixer.set_speed(2.0);
        fill(&mut mixer, 48_000);
        assert!(mixer.is_over());
        let place = fill(&mut mixer, 480).1.from.unwrap();
        assert!((place - 12.0).abs() < 0.03, "{place}");
    }

    #[test]
    fn loudness_changes_without_a_click() {
        let (mut mixer, _queue) = mixer(5);
        mixer.run(true);
        fill(&mut mixer, 1000);
        mixer.set_level(0.25);
        let out = fill(&mut mixer, 480).0;
        let step = out.windows(3).map(|it| (it[0] - it[2]).abs());
        assert!(step.fold(0.0, f32::max) < 0.01 && (out[959] - 0.25).abs() < 1e-3);
    }
}
