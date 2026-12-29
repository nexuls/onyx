//! [`Call`]: the network of a guest (TLK-07).
//!
//! It calls the meeting point, greets the host, and goes on directly where that is possible.
//! If it breaks, all of it is made again. The page does the same in `web/page/js/wire.js`. What
//! the words mean is the matter of [`crate::Guest`], which has to say who it is after each
//! [`Told::Connected`].

use std::io;
use std::sync::{Arc, mpsc};
use std::thread;

use mio::{Poll, Waker};
use onyx_talk::{Code, FromGuest, FromHost, Whole};

use self::attend::Attend;
use super::{Address, Direct, NotMet, WAKER};
use crate::quality::Quality;

mod attend;
mod link;
#[cfg(test)]
mod tests;

/// What the network of a guest has to tell.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// The host can hear us, and does not know yet who we are.
    Connected,
    /// Nothing goes through the meeting point any more.
    Direct,
    /// Nobody hears us any more, or nobody has. It is tried again.
    Lost(Gone),
    /// The host has said something.
    Said(FromHost),
    /// The picture of a slide has arrived.
    Picture(Whole),
    /// So good is the connection to the host, every few seconds.
    Measured(Quality),
}

/// Why there is no connection to the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gone {
    /// The meeting point knows no talk with this code. The host may only be offline.
    Nobody,
    /// The host has ended the talk.
    Over,
    /// No more guests have room at the meeting point.
    Full,
    /// The connection has broken.
    Broken,
    /// The meeting point cannot be used.
    NotMet(NotMet),
}

/// What the network is to do.
#[derive(Debug)]
enum Task {
    Say(FromGuest),
    End,
}

/// The network of a guest. Dropping it ends the visit, after what was said before.
#[derive(Debug)]
pub struct Call {
    tasks: mpsc::Sender<Task>,
    waker: Arc<Waker>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Call {
    /// Calls the host who has given out this code. Nothing here waits for the network.
    ///
    /// # Errors
    ///
    /// Fails if the system gives us no thread, or no way to sleep on sockets.
    pub fn start(
        address: Address,
        code: Code,
        direct: Direct,
    ) -> io::Result<(Self, async_channel::Receiver<Told>)> {
        let poll = Poll::new()?;
        let waker = Arc::new(Waker::new(poll.registry(), WAKER)?);
        let (tasks, todo) = mpsc::channel();
        let (tell, told) = async_channel::unbounded();
        let ours = Arc::clone(&waker);
        let thread = thread::Builder::new()
            .name("visit".to_owned())
            .spawn(move || Attend::new(poll, waker, address, &code, direct, tell).run(&todo))?;
        let call = Self {
            tasks,
            waker: ours,
            thread: Some(thread),
        };
        Ok((call, told))
    }

    /// Says this to the host. It is lost while there is no connection.
    pub fn say(&self, words: FromGuest) {
        self.add(Task::Say(words));
    }

    /// Ends the visit, and waits until the last words are on their way, for a second at most.
    /// For a program that is about to end. Otherwise it is enough to drop this.
    pub fn finish(mut self) {
        let thread = self.thread.take();
        drop(self);
        if thread.is_some_and(|it| it.join().is_err()) {
            log::error!("the network of a visit has ended in a panic");
        }
    }

    fn add(&self, task: Task) {
        if self.tasks.send(task).is_ok()
            && let Err(error) = self.waker.wake()
        {
            log::warn!("the network of a visit cannot be woken: {error}");
        }
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        self.add(Task::End);
    }
}
