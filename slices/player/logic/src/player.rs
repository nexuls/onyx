//! [`Player`]: plays one film or song.
//!
//! Pictures and sound come from two decoders, so that neither waits for the other, and one
//! can begin anew while the other goes on. The [`Deck`] knows which place is heard, and
//! [`Player::tick`] finds the picture for it. Whoever shows the film calls that before each
//! frame. Nothing here waits, so all of it can be called while a window is drawn.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use onyx_core::AbsPath;

use crate::deck::Deck;
use crate::decoder::{Decoder, PlayError};
use crate::film::{Film, Size};
use crate::mixer::Chunk;
use crate::settings::{Loudness, Speed, Volume};
use crate::speaker::{Output, Speaker};
use crate::stream::Stream;

mod breaking;
mod measuring;
mod moving;
mod opening;
#[cfg(test)]
mod tests;
mod ticking;

pub use self::measuring::Stats;

/// Turns bytes into a picture that the view can show, on another thread. There are four for
/// each pixel, blue first.
pub type Make<P> = Arc<dyn Fn(Size, Vec<u8>) -> Option<P> + Send + Sync>;

/// How many pictures are decoded ahead: enough for a hitch of the disk, and little memory.
const PICTURES: usize = 8;

/// How the film is looked at. It is the same for the next film.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// How large the pictures are.
    pub size: Size,
    /// How fast it goes.
    pub speed: Speed,
    /// How loud it is.
    pub volume: Volume,
    /// How far quiet and loud parts are apart.
    pub loudness: Loudness,
}

/// What it does at the moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The user wants to see it, but the next picture or sound is not there yet.
    Waiting,
    /// It goes on.
    Playing,
    /// The user has stopped it.
    Paused,
    /// All of it was played.
    Ended,
    /// The file ends before the film does. It may be tried again there.
    Cut,
    /// See [`Player::error`].
    Failed,
}

/// A picture with its place in the film.
#[derive(Clone, Debug)]
struct Shot<P> {
    at: f64,
    picture: P,
}

/// How far it is, apart from what the user wants.
#[derive(Debug)]
enum Phase {
    /// The first picture of this place is not there.
    Fresh,
    /// That one is, but not enough to go on.
    Filling,
    /// It can go on.
    Ready,
    /// Looks for the pictures before this place.
    Back(f64),
    /// There was no more, but the file grows. Since when it waits.
    Growing(Instant),
    /// The file was closed, and is opened again when the user wants to go on.
    Idle,
    Ended,
    Cut,
    Failed(PlayError),
}

/// Pictures in one size, from a place on.
struct Pictures<P> {
    stream: Stream<Shot<P>>,
    /// The place of the first one.
    from: f64,
}

/// Plays one film. Dropping it ends everything that belongs to it.
pub struct Player<P> {
    decoder: Arc<dyn Decoder>,
    path: AbsPath,
    film: Arc<Film>,
    make: Make<P>,
    look: Look,
    /// Twice as fast, for as long as a key is held.
    is_hurried: bool,
    track: usize,
    /// Subtitles that are part of the pictures.
    burnt: Option<usize>,
    deck: Arc<Deck>,
    speaker: Speaker,
    /// What the user wants.
    wants_to_play: bool,
    phase: Phase,
    pictures: Option<Pictures<P>>,
    /// The same in another size, until they have caught up.
    resized: Option<Pictures<P>>,
    sound: Option<Stream<Chunk>>,
    /// On screen.
    current: Option<Shot<P>>,
    /// Taken from the stream, but not yet shown.
    ahead: VecDeque<Shot<P>>,
    /// Those before the one on screen, while single pictures are looked at.
    past: Vec<Shot<P>>,
    /// Where the user wants to go, before the decoders know it.
    jump: Option<f64>,
    /// When they were started last.
    started: Option<Instant>,
    stats: Stats,
}

impl<P: Clone + Send + 'static> Player<P> {
    /// Stands at a place of the film, and shows its picture as soon as that is there.
    #[must_use]
    pub fn new(
        (decoder, path, film): (Arc<dyn Decoder>, AbsPath, Arc<Film>),
        make: Make<P>,
        look: Look,
        output: Output,
        from: Duration,
    ) -> Self {
        // Nobody has to open a loudspeaker for silence.
        let output = if film.sounds.is_empty() {
            Output::Nobody
        } else {
            output
        };
        let deck = Arc::new(Deck::new());
        deck.set_speed(look.speed);
        deck.set_volume(look.volume);
        let speaker = Speaker::start(Arc::clone(&deck), output);
        let mut player = Self {
            decoder,
            path,
            film,
            make,
            look,
            is_hurried: false,
            track: 0,
            burnt: None,
            deck,
            speaker,
            wants_to_play: false,
            phase: Phase::Fresh,
            pictures: None,
            resized: None,
            sound: None,
            current: None,
            ahead: VecDeque::new(),
            past: Vec::new(),
            jump: None,
            started: None,
            stats: Stats::default(),
        };
        player.seek(from);
        player
    }

    /// What is in the file.
    #[must_use]
    pub const fn film(&self) -> &Arc<Film> {
        &self.film
    }

    /// The file has another path now. What is decoded goes on.
    pub fn set_path(&mut self, path: AbsPath) {
        self.path = path;
    }

    /// What it does at the moment.
    #[must_use]
    pub const fn state(&self) -> State {
        match &self.phase {
            Phase::Failed(_) => State::Failed,
            Phase::Ended => State::Ended,
            Phase::Cut => State::Cut,
            _ if !self.wants_to_play => State::Paused,
            Phase::Ready => State::Playing,
            Phase::Fresh | Phase::Filling | Phase::Back(_) | Phase::Growing(_) | Phase::Idle => {
                State::Waiting
            }
        }
    }

    /// Why nothing is played, if that is so.
    #[must_use]
    pub const fn error(&self) -> Option<&PlayError> {
        match &self.phase {
            Phase::Failed(error) => Some(error),
            Phase::Fresh
            | Phase::Filling
            | Phase::Ready
            | Phase::Back(_)
            | Phase::Growing(_)
            | Phase::Idle
            | Phase::Ended
            | Phase::Cut => None,
        }
    }

    /// The picture to be shown now. `None` until the first one is there, and for music.
    #[must_use]
    pub fn picture(&self) -> Option<&P> {
        self.current.as_ref().map(|shot| &shot.picture)
    }

    /// The place in the film.
    #[must_use]
    pub fn place(&self) -> Duration {
        let place = self.jump.unwrap_or_else(|| self.deck.at(Instant::now()));
        let place = Duration::try_from_secs_f64(place).unwrap_or_default();
        self.film.duration.map_or(place, |most| place.min(most))
    }

    /// Whether the next frame of the window may show something else.
    #[must_use]
    pub const fn is_moving(&self) -> bool {
        match &self.phase {
            Phase::Ended | Phase::Cut | Phase::Idle | Phase::Failed(_) => self.jump.is_some(),
            Phase::Ready => self.wants_to_play || self.jump.is_some() || self.resized.is_some(),
            Phase::Fresh | Phase::Filling | Phase::Back(_) | Phase::Growing(_) => true,
        }
    }

    /// How it is looked at.
    #[must_use]
    pub const fn look(&self) -> Look {
        self.look
    }

    /// Which one of [`Film::sounds`] is heard.
    #[must_use]
    pub const fn track(&self) -> usize {
        self.track
    }

    /// How loud it is, from now on.
    pub fn set_volume(&mut self, volume: Volume) {
        self.look.volume = volume;
        self.deck.set_volume(volume);
    }

    /// How fast it goes, from now on.
    pub fn set_speed(&mut self, speed: Speed) {
        self.look.speed = speed;
        self.deck.set_speed(self.speed());
    }

    /// Twice as fast until this is called again.
    pub fn hurry(&mut self, is_hurried: bool) {
        self.is_hurried = is_hurried;
        self.deck.set_speed(self.speed());
    }

    /// How fast it goes at the moment.
    #[must_use]
    pub const fn speed(&self) -> Speed {
        if self.is_hurried {
            Speed::TWICE
        } else {
            self.look.speed
        }
    }

    /// How long a picture stays, in seconds. For music it is the step of the bar.
    fn picture_time(&self) -> f64 {
        let vision = self.film.vision.as_ref();
        vision.map_or(1.0 / 30.0, |vision| vision.rate.time())
    }
}
