//! The network. A host has one [`Wire`] for each talk that is shared, and a guest one [`Call`]
//! for the talk that they see.
//!
//! The wire connects to the meeting point, greets the guests, and carries what is said, directly
//! where that is possible. It knows neither who has control nor what an act does, which is
//! the matter of [`crate::Host`]. In return, that one never waits for the network.
//!
//! One thread owns all sockets and sleeps until something happens (decision 0005). A second
//! one lives only while the meeting point is being called, since looking up a name takes as
//! long as it likes, and guests with a direct connection should not notice.

use std::io;
use std::sync::{Arc, mpsc};
use std::thread;

use mio::{Poll, Token, Waker};
use onyx_talk::{Code, Detail, FromGuest, FromHost, Note};

use crate::quality::Quality;
use crate::room::Line;

use self::serve::Serve;

pub use self::address::{Address, NoAddress};
pub use self::call::{Call, Gone, Told};

mod address;
mod allowance;
mod call;
mod connection;
mod dial;
mod direct;
mod ended;
mod meeting;
mod pictures;
mod pulse;
mod serve;
mod stun;
#[cfg(test)]
mod tests;
mod udp;
mod window;

const WAKER: Token = Token(0);
const MEETING: Token = Token(1);
/// The first of the UDP sockets. The others follow.
const UDP: usize = 2;

/// Whether guests may connect without the meeting point between, which is faster and tells
/// both sides the IP address of the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direct {
    /// Where the networks allow it.
    Allowed,
    /// Never. Nobody is asked for our address either.
    Never,
}

/// What the network has to tell.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The meeting point answers, so guests can join.
    Met,
    /// It does not, or not any more. It is called again and again.
    Away(NotMet),
    /// A guest has said something.
    Said(Line, FromGuest),
    /// This guest is not connected any more.
    Lost(Line),
    /// This guest is connected directly now.
    Direct(Line),
    /// So good is the connection to this guest, every few seconds.
    Measured(Line, Quality),
}

/// Why the meeting point cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotMet {
    /// No answer. Either end may be offline.
    Silent,
    /// It has answered, but is no meeting point, or not one of this version.
    Strange,
    /// It has too much to do.
    Busy,
}

/// What the network is to do.
#[derive(Debug)]
enum Task {
    Tell(Line, FromHost),
    Close(Line),
    Begin { deck: u32, count: usize },
    Describe(u32, (f32, f32), Option<Note>),
    Picture(u32, u32, Detail, Vec<u8>),
    Show(usize),
    End,
}

/// The network of a talk. Dropping it ends the talk for everybody.
#[derive(Debug)]
pub struct Wire {
    tasks: mpsc::Sender<Task>,
    waker: Arc<Waker>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Wire {
    /// Shares a talk under this code, and tells what happens. Nothing here waits for the
    /// network.
    ///
    /// # Errors
    ///
    /// Fails if the system gives us no thread, or no way to sleep on sockets.
    pub fn start(
        address: Address,
        code: Code,
        direct: Direct,
    ) -> io::Result<(Self, async_channel::Receiver<Heard>)> {
        let poll = Poll::new()?;
        let waker = Arc::new(Waker::new(poll.registry(), WAKER)?);
        let (tasks, todo) = mpsc::channel();
        let (tell, heard) = async_channel::unbounded();
        let ours = Arc::clone(&waker);
        let thread = thread::Builder::new()
            .name("guests".to_owned())
            .spawn(
                move || match Serve::new(poll, waker, address, &code, direct, tell) {
                    Ok(serve) => serve.run(&todo),
                    Err(error) => log::error!("a talk cannot be shared: {error}"),
                },
            )?;
        let wire = Self {
            tasks,
            waker: ours,
            thread: Some(thread),
        };
        Ok((wire, heard))
    }

    /// Says this to a guest.
    pub fn tell(&self, line: Line, words: FromHost) {
        self.add(Task::Tell(line, words));
    }

    /// Ends the connection to a guest, after what was said before.
    pub fn close(&self, line: Line) {
        self.add(Task::Close(line));
    }

    /// The slides are from this state of the file now. Those of an older one are forgotten.
    pub fn begin(&self, deck: u32, count: usize) {
        self.add(Task::Begin { deck, count });
    }

    /// Tells the size of a slide, and what the speaker wrote for it. Guests who are in get it.
    pub fn describe(&self, slide: u32, size: (f32, f32), note: Option<Note>) {
        self.add(Task::Describe(slide, size, note));
    }

    /// Takes the picture of a slide as JPEG, PNG or WebP. Guests who are in get it.
    pub fn picture(&self, deck: u32, slide: u32, detail: Detail, picture: Vec<u8>) {
        self.add(Task::Picture(deck, slide, detail, picture));
    }

    /// This slide is on, or will be next. Its picture goes first.
    pub fn show(&self, slide: usize) {
        self.add(Task::Show(slide));
    }

    /// Ends the talk, and waits until everybody was told, for two seconds at most. For a
    /// program that is about to end. Otherwise it is enough to drop this.
    pub fn finish(mut self) {
        let thread = self.thread.take();
        drop(self);
        if thread.is_some_and(|it| it.join().is_err()) {
            log::error!("the network of a talk has ended in a panic");
        }
    }

    fn add(&self, task: Task) {
        // If the thread is gone, so are all guests.
        if self.tasks.send(task).is_ok()
            && let Err(error) = self.waker.wake()
        {
            log::warn!("the network of a talk cannot be woken: {error}");
        }
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        self.add(Task::End);
    }
}
