//! [`Meeting`]: the connection to the meeting point. It comes back by itself.
//!
//! Each message begins with the number that the meeting point has given a guest. A message
//! with nothing behind it says that this guest is gone, or in the other direction, that they
//! are to be sent away. The number 0 is nobody, and ends the talk.

use std::io::ErrorKind;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use mio::{Interest, Registry, Waker};
use tungstenite::{Bytes, Error, Message};

use super::dial::{Socket, dial};
use super::{Address, MEETING, NotMet};
use crate::secret::{Keys, new_proof};

/// Routers forget a connection on which nothing happens.
const PING: Duration = Duration::from_secs(20);
/// It answers a ping at once, so it is gone after that.
const SILENCE: Duration = Duration::from_secs(45);
const SHORTEST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(30);

pub(super) struct Meeting {
    address: Address,
    keys: Keys,
    proof: String,
    waker: Arc<Waker>,
    state: State,
    /// Until it is called again. Grows each time that it does not answer.
    pause: Duration,
}

enum State {
    /// To be called at that time.
    Away(Instant),
    Calling(mpsc::Receiver<Result<Socket, NotMet>>),
    Here {
        socket: Box<Socket>,
        heard: Instant,
        pinged: Instant,
    },
}

/// What has come from there.
pub(super) enum Post {
    Met,
    Away(NotMet),
    /// A guest with this number has said something, still sealed.
    Said(u32, Vec<u8>),
    Gone(u32),
}

impl Meeting {
    pub(super) fn new(address: Address, keys: Keys, waker: Arc<Waker>) -> Self {
        Self {
            address,
            keys,
            proof: new_proof(),
            waker,
            state: State::Away(Instant::now()),
            pause: SHORTEST_PAUSE,
        }
    }

    pub(super) const fn keys(&self) -> &Keys {
        &self.keys
    }

    /// Does what is due, and gives when to come again.
    pub(super) fn drive(
        &mut self,
        registry: &Registry,
        now: Instant,
        posts: &mut Vec<Post>,
    ) -> Instant {
        match &mut self.state {
            State::Away(at) if now < *at => {}
            State::Away(_) => self.state = self.call(),
            State::Calling(call) => match call.try_recv() {
                Ok(Ok(mut socket)) => {
                    let both = Interest::READABLE | Interest::WRITABLE;
                    let tcp = socket.get_mut().tcp_mut();
                    if let Err(error) = registry.register(tcp, MEETING, both) {
                        log::error!("the meeting point cannot be listened to: {error}");
                        self.lose(NotMet::Silent, now, posts);
                    } else {
                        self.pause = SHORTEST_PAUSE;
                        self.state = State::Here {
                            socket: Box::new(socket),
                            heard: now,
                            pinged: now,
                        };
                        posts.push(Post::Met);
                    }
                }
                Ok(Err(why)) => self.lose(why, now, posts),
                Err(mpsc::TryRecvError::Disconnected) => self.lose(NotMet::Silent, now, posts),
                Err(mpsc::TryRecvError::Empty) => {}
            },
            State::Here { .. } => {}
        }
        self.listen(now, posts);
        match &self.state {
            State::Away(at) => *at,
            // The thread that calls wakes us.
            State::Calling(_) => now + LONGEST_PAUSE,
            State::Here { pinged, .. } => *pinged + PING,
        }
    }

    fn call(&self) -> State {
        let (tell, call) = mpsc::channel();
        let (address, keys) = (self.address.clone(), self.keys.clone());
        let (proof, waker) = (self.proof.clone(), Arc::clone(&self.waker));
        let thread = thread::Builder::new().name("guests-call".to_owned());
        let thread = thread.spawn(move || {
            // Nobody listens if the talk was ended meanwhile.
            if tell.send(dial(&address, &keys, &proof)).is_ok() {
                let _ = waker.wake();
            }
        });
        if let Err(error) = thread {
            // The channel is closed then, and it is tried again.
            log::error!("the meeting point cannot be called: {error}");
        }
        State::Calling(call)
    }

    fn lose(&mut self, why: NotMet, now: Instant, posts: &mut Vec<Post>) {
        self.state = State::Away(now + self.pause);
        self.pause = (self.pause * 2).min(LONGEST_PAUSE);
        posts.push(Post::Away(why));
    }

    fn listen(&mut self, now: Instant, posts: &mut Vec<Post>) {
        let State::Here {
            socket,
            heard,
            pinged,
        } = &mut self.state
        else {
            return;
        };
        let why = loop {
            match socket.read() {
                Ok(message) => {
                    *heard = now;
                    if let Message::Binary(data) = message
                        && let Some((guest, rest)) = data.split_first_chunk()
                    {
                        let guest = u32::from_be_bytes(*guest);
                        posts.push(if rest.is_empty() {
                            Post::Gone(guest)
                        } else {
                            Post::Said(guest, rest.to_vec())
                        });
                    }
                }
                Err(Error::Io(error)) if error.kind() == ErrorKind::WouldBlock => break None,
                Err(error) => break Some(error),
            }
        };
        if let Some(why) = why {
            log::info!("the meeting point is gone: {why}");
        } else if now.saturating_duration_since(*heard) > SILENCE {
            log::info!("the meeting point is silent");
        } else {
            if now.saturating_duration_since(*pinged) >= PING {
                *pinged = now;
                self.write(Message::Ping(Bytes::new()));
            }
            return;
        }
        self.lose(NotMet::Silent, now, posts);
    }

    /// Passes something to a guest. Nothing stands for sending them away.
    pub(super) fn send(&mut self, guest: u32, sealed: &[u8]) {
        let message = [&guest.to_be_bytes(), sealed].concat();
        self.write(Message::binary(message));
    }

    fn write(&mut self, message: Message) {
        if let State::Here { socket, .. } = &mut self.state
            && let Err(error) = socket.write(message)
            && !is_later(&error)
        {
            // Reading fails as well then, and that is where it is dealt with.
            log::debug!("nothing can be sent to the meeting point: {error}");
        }
    }

    /// Hands over what was written. `true` if all of it is on its way.
    pub(super) fn flush(&mut self) -> bool {
        match &mut self.state {
            State::Here { socket, .. } => !matches!(socket.flush(), Err(it) if is_later(&it)),
            State::Away(_) | State::Calling(_) => true,
        }
    }
}

/// Whether it is kept, and sent when there is room.
fn is_later(error: &Error) -> bool {
    matches!(error, Error::Io(it) if it.kind() == ErrorKind::WouldBlock)
}
