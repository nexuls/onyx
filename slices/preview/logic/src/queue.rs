//! [`Previews`]: who waits for a picture, and who comes first.
//!
//! A few threads take work from three lines, each with a helper of its own. One thread
//! serves only files that were opened, so that nobody waits for the thumbnails of a
//! folder. Work is cancelled by dropping the receiver of its answer, which is what a view
//! does anyway when it is gone.

use std::collections::{HashMap, VecDeque};
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use async_channel::{Receiver, Sender};
use onyx_core::AbsPath;
use onyx_fs::ChangeError;
use onyx_platform::confined::{Confined, Program};
use onyx_platform::thumbnail_folder;
use onyx_platform::volumes::{Place, place_of};

use self::given::Given;
pub use self::given::Origin;
use crate::helper;
use crate::picture::{Decoded, Picture, Side, Unreadable};
use crate::settings::Reach;

pub(crate) mod asking;
mod given;
mod reading;
#[cfg(test)]
mod tests;

/// A helper without work goes after this time, and its memory with it.
const REST: Duration = Duration::from_secs(10);

/// How much somebody waits for a picture. The first come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urgency {
    /// The user opened this file, and looks at an empty place.
    Opened,
    /// One of many that can be seen.
    Visible,
    /// May be seen soon.
    Ahead,
}

impl Urgency {
    /// How long a file may take. People wait for one that they opened, but one bad file
    /// must not hold up a whole folder.
    fn time(self) -> Duration {
        match self {
            Self::Opened => Duration::from_secs(20),
            Self::Visible | Self::Ahead => Duration::from_secs(5),
        }
    }
}

/// Why there is no picture.
#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    /// The file is gone, may not be read, or is a pipe or a device.
    #[error(transparent)]
    NotOpened(#[from] ChangeError),
    /// The system does not let us start a helper. The file may be fine.
    #[error("files cannot be read safely now: {0}")]
    NoHelper(#[source] io::Error),
    /// The file is on another computer, and those are left out.
    #[error("the file is on another computer")]
    FarAway,
    /// The picture could not be brought here.
    #[error("the picture did not come: {0}")]
    NotFetched(#[source] io::Error),
    /// The file is to blame.
    #[error(transparent)]
    Unreadable(#[from] Unreadable),
}

/// What comes in the end.
pub type Answer = Result<Decoded, PreviewError>;

/// Reads files for the whole app. Dropping it ends the helpers.
#[derive(Debug)]
pub struct Previews {
    shared: Arc<Shared>,
    given: Sender<Given>,
}

#[derive(Debug)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    store: Store,
}

/// Where small pictures are kept.
#[derive(Debug)]
struct Store {
    /// `None` where the system has no place for them.
    folder: Option<AbsPath>,
    /// Tells where a file is, seen from that folder.
    place: fn(&AbsPath, &AbsPath) -> Place,
}

#[derive(Debug, Default)]
struct State {
    opened: VecDeque<Work>,
    visible: VecDeque<Work>,
    ahead: VecDeque<Work>,
    /// Files that failed, as they were then. They are not tried again by themselves.
    failed: HashMap<AbsPath, (Mark, Unreadable)>,
    closed: bool,
}

#[derive(Debug)]
struct Work {
    path: AbsPath,
    side: Side,
    urgency: Urgency,
    wish: Wish,
}

/// What is wanted of a file, and who waits for it.
#[derive(Debug)]
enum Wish {
    Full(Sender<Answer>),
    Thumbnail(Reach, Sender<Result<Picture, PreviewError>>),
}

impl Wish {
    fn is_given_up(&self) -> bool {
        match self {
            Self::Full(answer) => answer.is_closed(),
            Self::Thumbnail(_, answer) => answer.is_closed(),
        }
    }
}

/// Tells whether a file has changed.
type Mark = (u64, Option<SystemTime>);

/// What a thread takes from the lines.
#[derive(Clone, Copy, Debug)]
enum Duty {
    OnlyOpened,
    Everything,
}

impl Previews {
    /// Starts the threads. Helpers start with the first work.
    ///
    /// # Errors
    ///
    /// Fails when the system does not say which program is running.
    pub fn start() -> io::Result<Self> {
        let store = Store {
            folder: thumbnail_folder(),
            place: place_of,
        };
        Ok(Self::with(&helper::program()?, store))
    }

    fn with(program: &Program, store: Store) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
            store,
        });
        for duty in [Duty::OnlyOpened, Duty::Everything, Duty::Everything] {
            let (shared, helper) = (Arc::clone(&shared), helper::start(program.clone()));
            let thread = thread::Builder::new().name("preview".into());
            if let Err(error) = thread.spawn(move || shared.work(duty, helper)) {
                log::error!("no thread for previews: {error}");
            }
        }
        Self {
            shared,
            given: given::start(program),
        }
    }

    /// Asks for a picture that fits into a square. It never waits, and so may be called
    /// from the interface. Dropping the receiver cancels the work.
    #[must_use]
    pub fn read(&self, path: AbsPath, side: Side, urgency: Urgency) -> Receiver<Answer> {
        let (answer, receiver) = async_channel::bounded(1);
        self.queue(path, side, urgency, Wish::Full(answer));
        receiver
    }

    /// Asks for a small picture of one of many files. It is taken from the store that all
    /// programs share, or put there. Otherwise this is like [`read`](Self::read).
    #[must_use]
    pub fn thumbnail(
        &self,
        path: AbsPath,
        side: Side,
        reach: Reach,
    ) -> Receiver<Result<Picture, PreviewError>> {
        let (answer, receiver) = async_channel::bounded(1);
        self.queue(path, side, Urgency::Visible, Wish::Thumbnail(reach, answer));
        receiver
    }

    fn queue(&self, path: AbsPath, side: Side, urgency: Urgency, wish: Wish) {
        let work = Work {
            path,
            side,
            urgency,
            wish,
        };
        let mut state = self.shared.lock();
        match urgency {
            Urgency::Opened => state.opened.push_back(work),
            Urgency::Visible => state.visible.push_back(work),
            Urgency::Ahead => state.ahead.push_back(work),
        }
        drop(state);
        // Not every thread does all work.
        self.shared.changed.notify_all();
    }
}

impl Drop for Previews {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.changed.notify_all();
    }
}

impl State {
    fn next(&mut self, duty: Duty) -> Option<Work> {
        loop {
            let opened = self.opened.pop_front();
            let work = match duty {
                Duty::OnlyOpened => opened,
                Duty::Everything => opened
                    .or_else(|| self.visible.pop_front())
                    .or_else(|| self.ahead.pop_front()),
            }?;
            if !work.wish.is_given_up() {
                return Some(work);
            }
        }
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // Nothing is left half done under this lock.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self, duty: Duty, mut helper: Confined) {
        while let Some(work) = self.wait(duty, &mut helper) {
            // Sending fails when nobody waits any more.
            let _ = match &work.wish {
                Wish::Full(answer) => {
                    let read = self.read(&work, &mut helper);
                    answer.try_send(read).is_ok()
                }
                Wish::Thumbnail(reach, answer) => {
                    let made = self.thumbnail(&work, *reach, &mut helper);
                    answer.try_send(made).is_ok()
                }
            };
        }
    }

    /// Returns `None` when the app needs no more pictures.
    fn wait(&self, duty: Duty, helper: &mut Confined) -> Option<Work> {
        let mut rested = false;
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(work) = state.next(duty) {
                return Some(work);
            }
            if rested {
                let waited = self.changed.wait(state);
                state = waited.unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            let waited = self.changed.wait_timeout(state, REST);
            let (guard, time) = waited.unwrap_or_else(PoisonError::into_inner);
            state = guard;
            if time.timed_out() {
                // Takes a moment, and the interface may need the lock.
                drop(state);
                helper.rest();
                rested = true;
                state = self.lock();
            }
        }
    }
}
