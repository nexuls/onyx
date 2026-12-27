//! Tells the desktop what is played, and hears what its media controls want (PLY-11).
//!
//! That is what the panel, the lock screen, headphones and the media keys of a keyboard work
//! with. On Linux it is MPRIS over D-Bus.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use onyx_core::AbsPath;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(test)]
mod tests;

/// A film or a song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// Its file.
    pub path: AbsPath,
    /// What it is called.
    pub title: String,
    /// Who made it.
    pub artist: Option<String>,
    /// Where it is from.
    pub album: Option<String>,
    /// Unknown for some files.
    pub length: Option<Duration>,
    /// A PNG of its cover, or of a place in the film.
    pub picture: Option<Arc<[u8]>>,
}

/// What it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// It goes on.
    Playing,
    /// It stands still.
    Paused,
    /// It is over.
    Ended,
}

/// What happens at the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AtEnd {
    /// Nothing.
    #[default]
    Stop,
    /// The same again.
    Repeat,
    /// The next file of the folder.
    Next,
}

/// Everything that the controls show.
#[derive(Clone, Debug, PartialEq)]
pub struct Now {
    /// What is played.
    pub piece: Piece,
    /// Whether it goes on.
    pub motion: Motion,
    /// Where it is at this moment.
    pub place: Duration,
    /// Seconds of the film that pass in one.
    pub speed: f64,
    /// From 0 to 1.
    pub volume: f64,
    /// What happens at the end.
    pub at_end: AtEnd,
    /// Whether there is a file before this one, and one after it.
    pub has_previous: bool,
    /// See [`Self::has_previous`].
    pub has_next: bool,
}

/// What somebody wants who uses the controls of the desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    /// To go on.
    Play,
    /// To stand still.
    Pause,
    /// One or the other.
    Toggle,
    /// To stand still at the beginning.
    Stop,
    /// The next file.
    Next,
    /// The file before.
    Previous,
    /// To go on by so many seconds, or back.
    JumpBy(f64),
    /// To go to a place.
    GoTo(Duration),
    /// From 0 to 1.
    Volume(f64),
    /// Seconds of the film that pass in one.
    Speed(f64),
    /// What shall happen at the end.
    AtEnd(AtEnd),
    /// To see the film.
    Show,
}

/// A clock may differ so much from what was told before that counts as a jump.
const DRIFT: Duration = Duration::from_millis(700);

/// What was told, and when.
#[derive(Clone, Debug)]
struct Told {
    now: Now,
    at: Instant,
}

impl Told {
    /// Where it is by now, if nobody has said anything else.
    fn place(&self, at: Instant) -> Duration {
        let passed = match self.now.motion {
            Motion::Playing => at.saturating_duration_since(self.at),
            Motion::Paused | Motion::Ended => Duration::ZERO,
        };
        let place = self.now.place + passed.mul_f64(self.now.speed.max(0.0));
        self.now
            .piece
            .length
            .map_or(place, |length| place.min(length))
    }

    /// Whether this says something that nobody could know from what was told before.
    fn is_news(&self, before: &Self) -> bool {
        let same_place = Now {
            place: before.now.place,
            ..self.now.clone()
        };
        same_place != before.now || self.has_jumped(before)
    }

    /// Whether it is at another place than it would have come to.
    fn has_jumped(&self, before: &Self) -> bool {
        self.now.piece.path != before.now.piece.path
            || self.now.place.abs_diff(before.place(self.at)) > DRIFT
    }
}

/// The controls of the desktop show what is told to this one, and go when it is dropped.
pub struct Announcer {
    last: Mutex<Option<Told>>,
    #[cfg(target_os = "linux")]
    teller: linux::Teller,
}

impl Announcer {
    /// Calls `wish` on another thread. `None` where that is not done yet.
    pub fn new(wish: impl Fn(Wish) + Send + Sync + 'static) -> Option<Self> {
        #[cfg(target_os = "linux")]
        {
            let teller = linux::Teller::start(Arc::new(wish));
            let teller = teller
                .inspect_err(|error| log::warn!("the desktop is not told what plays: {error}"));
            Some(Self {
                last: Mutex::default(),
                teller: teller.ok()?,
            })
        }
        #[cfg(not(target_os = "linux"))]
        {
            drop(wish);
            None
        }
    }

    /// Never blocks, and may be called often: only what is new goes on.
    pub fn tell(&self, now: Now) {
        let told = Told {
            now,
            at: Instant::now(),
        };
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if last.as_ref().is_none_or(|last| told.is_news(last)) {
            #[cfg(target_os = "linux")]
            self.teller.tell(told.clone());
            *last = Some(told);
        }
    }
}
