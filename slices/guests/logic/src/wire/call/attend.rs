//! [`Attend`]: what the thread of a [`super::Call`] does. It has one connection at a time, and
//! makes the next one when that is gone.

use std::io;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use mio::{Events, Poll, Waker};
use onyx_talk::Code;

use super::link::Link;
use super::{Gone, Task, Told};
use crate::secret::Keys;
use crate::wire::dial::{Caller, Socket, call};
use crate::wire::{Address, Direct, NotMet};

const SHORTEST_PAUSE: Duration = Duration::from_secs(1);
/// The host may be back at any moment, and somebody looks at the screen.
const LONGEST_PAUSE: Duration = Duration::from_secs(10);
/// So long the last words may take.
const GOODBYE: Duration = Duration::from_secs(1);
/// A direct way that breaks before that was not good. After two of them we stay with the
/// meeting point, or the guest would come and go for ever.
const HOLDS: Duration = Duration::from_secs(30);
const TRIES: usize = 2;
/// Nothing else is due while the meeting point is called. The thread that does it wakes us.
const LONG: Duration = Duration::from_secs(30);

pub(super) struct Attend {
    poll: Poll,
    waker: Arc<Waker>,
    address: Address,
    keys: Keys,
    direct: Direct,
    state: State,
    /// Until it is called again. Grows each time that nobody answers.
    pause: Duration,
    /// Direct ways that did not hold.
    broken: usize,
    tell: async_channel::Sender<Told>,
}

enum State {
    /// To be called at that time.
    Away(Instant),
    Calling(mpsc::Receiver<Result<Socket, NotMet>>),
    Here(Box<Link>),
}

impl Attend {
    pub(super) fn new(
        poll: Poll,
        waker: Arc<Waker>,
        address: Address,
        code: &Code,
        direct: Direct,
        tell: async_channel::Sender<Told>,
    ) -> Self {
        Self {
            poll,
            waker,
            address,
            keys: Keys::of(code),
            direct,
            state: State::Away(Instant::now()),
            pause: SHORTEST_PAUSE,
            broken: 0,
            tell,
        }
    }

    pub(super) fn run(mut self, tasks: &mpsc::Receiver<Task>) {
        let mut events = Events::with_capacity(16);
        let mut ends = None;
        loop {
            let now = Instant::now();
            loop {
                match tasks.try_recv() {
                    Ok(Task::Say(words)) => {
                        if let State::Here(link) = &mut self.state {
                            link.say(&words, now);
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Ok(Task::End) | Err(mpsc::TryRecvError::Disconnected) => {
                        ends.get_or_insert(now + GOODBYE);
                        break;
                    }
                }
            }
            let mut next = self.turn(now);
            if let Some(end) = ends {
                let is_done = match &mut self.state {
                    State::Here(link) => link.leave(),
                    State::Away(_) | State::Calling(_) => true,
                };
                if is_done || now >= end {
                    return;
                }
                next = next.min(end);
            }
            let wait = next.saturating_duration_since(Instant::now());
            if let Err(error) = self.poll.poll(&mut events, Some(wait))
                && error.kind() != io::ErrorKind::Interrupted
            {
                log::error!("the network of a visit has failed: {error}");
                return;
            }
        }
    }

    /// Does what is due, and gives when to come again.
    fn turn(&mut self, now: Instant) -> Instant {
        match &mut self.state {
            State::Away(at) if now < *at => return *at,
            State::Away(_) => {
                let (address, keys) = (self.address.clone(), self.keys.clone());
                let waker = Arc::clone(&self.waker);
                self.state = State::Calling(call(address, keys, Caller::Guest, waker));
            }
            State::Calling(call) => match call.try_recv() {
                Ok(Ok(socket)) => {
                    let direct = match self.direct {
                        Direct::Allowed if self.broken < TRIES => Direct::Allowed,
                        Direct::Allowed | Direct::Never => Direct::Never,
                    };
                    let waker = Arc::clone(&self.waker);
                    let link = Link::new(socket, self.poll.registry(), waker, direct, now);
                    match link {
                        Ok(link) => self.state = State::Here(Box::new(link)),
                        Err(error) => {
                            log::error!("the meeting point cannot be listened to: {error}");
                            return self.lose(Gone::NotMet(NotMet::Silent), now);
                        }
                    }
                    // It has something to say at once.
                    return now;
                }
                Ok(Err(why)) => return self.lose(Gone::NotMet(why), now),
                Err(mpsc::TryRecvError::Disconnected) => {
                    return self.lose(Gone::NotMet(NotMet::Silent), now);
                }
                Err(mpsc::TryRecvError::Empty) => {}
            },
            State::Here(link) => {
                let mut told = Vec::new();
                let fate = link.drive(&self.keys, now, &mut told);
                if told.iter().any(|it| matches!(it, Told::Connected)) {
                    self.pause = SHORTEST_PAUSE;
                }
                let was_short = link.direct_since().is_some_and(|it| now < it + HOLDS);
                for it in told {
                    self.say(it);
                }
                match fate {
                    Ok(next) => return next,
                    Err(why) => {
                        self.broken += usize::from(was_short);
                        return self.lose(why, now);
                    }
                }
            }
        }
        now + LONG
    }

    fn lose(&mut self, why: Gone, now: Instant) -> Instant {
        log::info!("no connection to the host: {why:?}");
        let at = now + self.pause;
        self.pause = (self.pause * 2).min(LONGEST_PAUSE);
        self.state = State::Away(at);
        self.say(Told::Lost(why));
        at
    }

    fn say(&self, told: Told) {
        // If nobody listens, the end comes as a task.
        let _ = self.tell.try_send(told);
    }
}
