//! What a film has cost so far, for the log and for whoever is curious (PLY-10).

use std::time::Duration;

use super::Player;

/// What a film has cost so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Pictures that were on screen.
    pub shown: u64,
    /// Those that came too late.
    pub dropped: u64,
    /// How often it had to wait for the decoder.
    pub stalls: u64,
    /// How far the last picture was behind the sound.
    pub late: Duration,
}

impl<P: Clone + Send + 'static> Player<P> {
    /// What it has cost so far.
    #[must_use]
    pub const fn stats(&self) -> Stats {
        self.stats
    }

    /// How many pictures are decoded, but not yet due.
    #[must_use]
    pub fn ready(&self) -> usize {
        let pictures = self.pictures.as_ref();
        self.ahead.len() + pictures.map_or(0, |pictures| pictures.stream.queue.len())
    }
}
