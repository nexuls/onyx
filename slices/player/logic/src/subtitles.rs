//! [`Subtitles`]: words that belong to places in a film (PLY-05).
//!
//! `ffmpeg` turns every form into that of `SubRip`, which is read here. A film has them in
//! between its pictures, so all of it has to be read, and they come one after the other.

use std::sync::Arc;
use std::time::Duration;

use onyx_core::AbsPath;

use crate::decoder::{Decoder, Request};
use crate::film::Film;
use crate::stream::Stream;

pub use self::beside::{SubtitleFile, subtitles_beside};
use self::reading::Reading;
pub use self::reading::{Cue, Run, Side};

mod beside;
mod reading;

/// So many wait until somebody takes them.
const ROOM: usize = 1024;

/// More than any film has. A file could go on for ever.
const MOST: usize = 100_000;

/// Which subtitles are wanted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// Those of [`Film::subtitles`] with this place in the list.
    Inside(usize),
    /// A file of their own.
    Beside(AbsPath),
}

/// The words of a film, as far as they were read.
pub struct Subtitles {
    stream: Stream<Cue>,
    cues: Vec<Cue>,
}

impl Subtitles {
    /// Begins to read them. Nothing here blocks.
    #[must_use]
    pub fn read(
        decoder: Arc<dyn Decoder>,
        path: &AbsPath,
        film: &Arc<Film>,
        source: Source,
    ) -> Self {
        let (path, film) = (path.clone(), Arc::clone(film));
        let open = move || match source {
            Source::Inside(track) => decoder.open(&path, &film, Request::Words { track }),
            Source::Beside(words) => decoder.open_words(&words),
        };
        let mut reading = Reading::default();
        let stream = Stream::start(ROOM, open, move |output| reading.next(output));
        Self {
            stream,
            cues: Vec::new(),
        }
    }

    /// Takes what was read since the last time. False once there is nothing more to come.
    pub fn gather(&mut self) -> bool {
        // Asked first, or the last ones could be missed.
        let is_over = self.stream.queue.is_over();
        while let Some(cue) = self.stream.queue.pop() {
            if self.cues.len() < MOST {
                self.cues.push(cue);
            }
        }
        !is_over
    }

    /// Whether there are any at all, so far.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.cues.is_empty()
    }

    /// Those that belong to a place. Two people may speak at once.
    pub fn at(&self, place: Duration) -> impl Iterator<Item = &Cue> {
        let cues = self.cues.iter();
        cues.filter(move |cue| cue.from <= place && place < cue.to)
    }
}

#[cfg(test)]
mod tests;
