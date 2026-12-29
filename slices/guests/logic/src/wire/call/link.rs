//! [`Link`]: one connection of a guest to the host, from the first word to the last. It begins
//! at the meeting point, and goes on directly if that works.

use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mio::{Interest, Registry, Waker};
use onyx_talk::{Frame, FromGuest, FromHost, Piece, Pieces};
use tungstenite::Message;

use super::{Gone, Told};
use crate::secret::{Greeting, Keys, Opener, Sealer, Side};
use crate::wire::dial::{Socket, is_later};
use crate::wire::direct::Peer;
use crate::wire::pulse::Pulse;
use crate::wire::udp::Udp;
use crate::wire::{Direct, MEETING, UDP};

mod meeting;

/// The host answers all questions, so it is gone after that.
const SILENCE: Duration = Duration::from_secs(12);
/// The meeting point is left when the direct way has held for that long.
const LEAVE: Duration = Duration::from_secs(5);
/// Then the rest has a turn, before more packets are read.
const PACKETS: usize = 500;

pub(super) struct Link {
    /// `None` when it is not needed any more.
    socket: Option<Socket>,
    /// Until the host has sent their key.
    greeting: Option<Greeting>,
    seal: Option<(Sealer, Opener)>,
    /// `None` if nothing may go directly.
    udp: Option<Udp>,
    peer: Option<Peer>,
    /// We are in, and have not tried the direct way yet.
    may_offer: bool,
    direct_since: Option<Instant>,
    pulse: Pulse,
    heard: Instant,
    pieces: Pieces,
    /// Pieces and descriptions of slides that have arrived here.
    got: u32,
}

impl Link {
    pub(super) fn new(
        mut socket: Socket,
        registry: &Registry,
        waker: Arc<Waker>,
        direct: Direct,
        now: Instant,
    ) -> io::Result<Self> {
        let both = Interest::READABLE | Interest::WRITABLE;
        registry.register(socket.get_mut().tcp_mut(), MEETING, both)?;
        let udp = match direct {
            Direct::Allowed => Udp::open(registry, UDP, waker)
                .inspect_err(|error| log::warn!("no direct connection: {error}"))
                .ok(),
            Direct::Never => None,
        };
        let greeting = Greeting::new();
        let mut link = Self {
            socket: Some(socket),
            greeting: None,
            seal: None,
            udp,
            peer: None,
            may_offer: false,
            direct_since: None,
            pulse: Pulse::new(Side::Guest, now),
            heard: now,
            pieces: Pieces::default(),
            got: 0,
        };
        link.write(greeting.public().to_vec());
        link.greeting = Some(greeting);
        Ok(link)
    }

    pub(super) const fn direct_since(&self) -> Option<Instant> {
        self.direct_since
    }

    pub(super) fn say(&mut self, words: &FromGuest, now: Instant) {
        self.pulse.heard(words, now);
        self.send(&Frame::Words(&words.write()));
    }

    /// Goes as soon as everything that was said is on its way. `true` when that is done.
    pub(super) fn leave(&mut self) -> bool {
        if !self.flush() || !self.peer.as_mut().is_none_or(Peer::is_quiet) {
            return false;
        }
        // Without this word, the system throws away what the other side has not read yet.
        self.leave_meeting();
        self.flush();
        self.socket.is_none()
    }

    fn is_direct(&self) -> bool {
        self.peer.as_ref().is_some_and(Peer::is_open)
    }

    fn send(&mut self, frame: &Frame<'_>) {
        if let Some(peer) = self.peer.as_mut().filter(|it| it.is_open()) {
            self.pulse.sent(peer.send(frame));
        } else if let Some((sealer, _)) = &mut self.seal {
            let data = frame.write();
            self.pulse.sent(data.len());
            let sealed = sealer.seal(&data);
            self.write(sealed);
        }
    }

    fn write(&mut self, data: Vec<u8>) {
        if let Some(socket) = &mut self.socket
            && let Err(error) = socket.write(Message::binary(data))
            && !is_later(&error)
        {
            // Reading fails as well then, and that is where it is dealt with.
            log::debug!("nothing can be sent to the meeting point: {error}");
        }
    }

    fn flush(&mut self) -> bool {
        let socket = self.socket.as_mut();
        socket.is_none_or(|it| !matches!(it.flush(), Err(error) if is_later(&error)))
    }

    /// Does what is due, and gives when to come again.
    pub(super) fn drive(
        &mut self,
        keys: &Keys,
        now: Instant,
        told: &mut Vec<Told>,
    ) -> Result<Instant, Gone> {
        let mut next = self.listen(keys, now, told)?;
        next = next.min(self.go_directly(now, told)?);
        if now.saturating_duration_since(self.heard) > SILENCE {
            return Err(Gone::Broken);
        }
        if self.seal.is_some() {
            if let Some(number) = self.pulse.ask(now) {
                if self.pulse.is_missing() {
                    told.extend(self.pulse.quality(now).map(Told::Measured));
                }
                self.send(&Frame::Ping(number));
                // Over a direct way it goes out with the next turn.
                next = now;
            }
            next = next.min(self.pulse.due());
        }
        if self.direct_since.is_some_and(|it| now >= it + LEAVE) {
            self.leave_meeting();
        }
        self.flush();
        Ok(next.min(self.heard + SILENCE + Duration::from_millis(10)))
    }

    /// Something was said, on whichever way.
    fn hear(&mut self, data: &[u8], now: Instant, told: &mut Vec<Told>) -> Result<(), Gone> {
        self.heard = now;
        self.pulse.got(data.len());
        match Frame::read(data).ok_or(Gone::Broken)? {
            Frame::Words(text) => {
                let words = FromHost::read(text).map_err(|error| {
                    log::info!("the host is not understood: {error}");
                    Gone::Broken
                })?;
                self.pulse.tells(&words, now);
                self.may_offer |= matches!(words, FromHost::Welcome { .. });
                if matches!(words, FromHost::Slide { .. }) {
                    self.has_got();
                }
                told.push(Told::Said(words));
            }
            Frame::Piece(piece) => {
                let piece = Piece::read(piece).ok_or(Gone::Broken)?;
                told.extend(self.pieces.take(&piece).map(Told::Picture));
                self.has_got();
            }
            Frame::Signal(answer) => {
                if self.peer.as_mut().is_some_and(|it| !it.accept(answer)) {
                    self.peer = None;
                }
            }
            Frame::Ping(number) => self.send(&Frame::Pong(number)),
            Frame::Pong(number) => {
                if self.pulse.answered(number, now) {
                    told.extend(self.pulse.quality(now).map(Told::Measured));
                }
            }
            Frame::Got(_) => {}
        }
        Ok(())
    }

    fn has_got(&mut self) {
        self.got = self.got.wrapping_add(1);
        self.send(&Frame::Got(self.got));
    }

    /// Tries to go without the meeting point between, and hears what comes that way.
    fn go_directly(&mut self, now: Instant, told: &mut Vec<Told>) -> Result<Instant, Gone> {
        let far = now + SILENCE;
        let Some(udp) = &mut self.udp else {
            return Ok(far);
        };
        let mut next = udp.tick(now);
        let mut buffer = [0; 2000];
        let mut packets = 0;
        while let Some(packet) = udp.next(&mut buffer) {
            if let Some(peer) = &mut self.peer {
                // One from somebody else is dropped. Anybody can send us packets.
                peer.hear(&packet, now, &|it| udp.post(it));
            }
            packets += 1;
            if packets == PACKETS {
                next = now;
                break;
            }
        }
        let Some(peer) = &mut self.peer else {
            if !self.may_offer {
                return Ok(next);
            }
            if let Some(at) = udp.knows_at(now) {
                return Ok(next.min(at));
            }
            // Once is enough. The host takes no second offer on the same connection.
            self.may_offer = false;
            if let Some((peer, offer)) = Peer::offer(udp.candidates(), now) {
                self.send(&Frame::Signal(&offer));
                self.peer = Some(peer);
            }
            return Ok(now);
        };
        let was_open = peer.is_open();
        let mut said = Vec::new();
        next = next.min(peer.drive(now, &|it| udp.post(it), &mut said));
        if !peer.is_alive(now) {
            self.peer = None;
            // Before it was open, everything went through the meeting point, and still does.
            return if was_open {
                Err(Gone::Broken)
            } else {
                Ok(next)
            };
        }
        if !was_open && peer.is_open() {
            self.direct_since = Some(now);
            // The host learns of the new way with the first question on it.
            self.pulse.go_direct(now);
            told.push(Told::Direct);
        }
        if !said.is_empty() || was_open != self.is_direct() {
            next = now;
        }
        for data in said {
            self.hear(&data, now, told)?;
        }
        Ok(next)
    }
}
