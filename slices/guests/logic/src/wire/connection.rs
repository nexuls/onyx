//! [`Connection`]: one guest, first through the meeting point, and then directly if that works.
//!
//! It is one [`crate::Line`] for the rules, whichever way it goes. The way changes once at most, and
//! only from the meeting point to a direct one. If that breaks, the line is lost, and the
//! guest comes back with a new one. Two ways at the same time would leave it open which of
//! them has the truth.

use std::time::{Duration, Instant};

use onyx_talk::{Frame, FromGuest, FromHost};

use super::allowance::{Allowance, cost_of};
use super::direct::{Peer, Post};
use super::ended::Ended;
use super::meeting::Meeting;
use super::pictures::{Next, Pictures, Progress};
use super::pulse::Pulse;
use super::udp::{Packet, Udp};
use super::window::Window;
use crate::quality::Quality;
use crate::secret::{Greeting, Opener, Sealer, Side};

/// Whoever waits at the door is asked after that whether they are still there. The page
/// asks as well, but browsers let a page sleep when nobody looks at it.
const ASK: Duration = Duration::from_secs(5);
/// They are gone if they say nothing for that long.
const SILENCE: Duration = Duration::from_secs(20);
/// Until what was said last has arrived, before a direct connection is cut.
const GOODBYE: Duration = Duration::from_secs(1);

/// What a guest needs from the rest of the network.
pub(super) struct Around<'a> {
    pub(super) meeting: &'a mut Meeting,
    /// `None` if nobody may connect directly.
    pub(super) udp: Option<&'a Udp>,
    pub(super) pictures: &'a Pictures,
    pub(super) now: Instant,
}

pub(super) struct Connection {
    /// Their number at the meeting point, while they are connected to it.
    guest: Option<u32>,
    /// `None` until they have sent their key.
    seal: Option<(Sealer, Opener)>,
    peer: Option<Peer>,
    /// Whether the speaker has let them in. Only then do they get slides and our address.
    is_in: bool,
    allowance: Allowance,
    window: Window,
    progress: Progress,
    pulse: Pulse,
    /// There is something new to tell about the connection.
    is_measured: bool,
    heard: Instant,
    asked: Instant,
    /// They are to go by then.
    closes: Option<Instant>,
}

impl Connection {
    pub(super) fn new(guest: u32, now: Instant) -> Self {
        Self {
            guest: Some(guest),
            seal: None,
            peer: None,
            is_in: false,
            allowance: Allowance::new(now),
            window: Window::new(),
            progress: Progress::default(),
            pulse: Pulse::new(Side::Host, now),
            is_measured: false,
            heard: now,
            asked: now,
            closes: None,
        }
    }

    pub(super) const fn guest(&self) -> Option<u32> {
        self.guest
    }

    pub(super) fn is_direct(&self) -> bool {
        self.peer.as_ref().is_some_and(Peer::is_open)
    }

    /// The meeting point does not know them any more, which is fine with a direct connection.
    pub(super) fn leave_meeting(&mut self) -> Result<(), Ended> {
        self.guest = None;
        self.is_direct().then_some(()).ok_or(Ended::Left)
    }

    /// Something has come through the meeting point.
    pub(super) fn hear_sealed(
        &mut self,
        mut data: Vec<u8>,
        around: &mut Around<'_>,
    ) -> Result<Option<FromGuest>, Ended> {
        if let Some((_, opener)) = &mut self.seal {
            let open = opener.open(&mut data).ok_or(Ended::Nonsense)?;
            let open = open.to_vec();
            return self.hear(&open, around);
        }
        let greeting = Greeting::new();
        let ours = *greeting.public();
        let keys = around.meeting.keys();
        self.seal = Some(
            greeting
                .agree(Side::Host, &data, keys)
                .ok_or(Ended::Nonsense)?,
        );
        if let Some(guest) = self.guest {
            around.meeting.send(guest, &ours);
        }
        Ok(None)
    }

    /// Something was said, on whichever way.
    fn hear(&mut self, data: &[u8], around: &mut Around<'_>) -> Result<Option<FromGuest>, Ended> {
        let now = around.now;
        self.heard = now;
        self.pulse.got(data.len());
        let frame = Frame::read(data).ok_or(Ended::Nonsense)?;
        let cost = match frame {
            // It depends on what is said.
            Frame::Words(_) => 0,
            Frame::Signal(_) => 100,
            Frame::Piece(_) | Frame::Ping(_) | Frame::Pong(_) => 5,
            // There can only be as many as there were pieces.
            Frame::Got(all) => u32::from(self.window.got(all, now).ok_or(Ended::Nonsense)? == 0),
        };
        if !self.allowance.take(cost, now) {
            return Err(Ended::TooMuch);
        }
        match frame {
            Frame::Words(text) => {
                let words = FromGuest::read(text).map_err(|error| {
                    log::info!("a guest is not understood: {error}");
                    Ended::Nonsense
                })?;
                if !self.allowance.take(cost_of(&words), now) {
                    return Err(Ended::TooMuch);
                }
                self.pulse.heard(&words, now);
                return Ok(Some(words));
            }
            Frame::Piece(_) => return Err(Ended::Nonsense),
            Frame::Signal(offer) => self.connect(offer, around),
            Frame::Ping(number) => self.send(&Frame::Pong(number), around.meeting),
            Frame::Pong(number) => self.is_measured |= self.pulse.answered(number, now),
            Frame::Got(_) => {}
        }
        Ok(None)
    }

    /// They would like to connect directly.
    fn connect(&mut self, offer: &str, around: &mut Around<'_>) {
        // Answering tells our address, so whoever only knocks gets no answer.
        let Some(udp) = around.udp.filter(|_| self.is_in && self.peer.is_none()) else {
            return;
        };
        if let Some((peer, answer)) = Peer::answer(offer, udp.candidates(), around.now) {
            self.send(&Frame::Signal(&answer), around.meeting);
            self.peer = Some(peer);
        }
    }

    pub(super) fn tell(&mut self, words: &FromHost, meeting: &mut Meeting, now: Instant) {
        if matches!(words, FromHost::Welcome { .. }) && !self.is_in {
            self.is_in = true;
            self.pulse.begin(now);
        }
        self.pulse.tells(words, now);
        self.send(&Frame::Words(&words.write()), meeting);
    }

    fn send(&mut self, frame: &Frame<'_>, meeting: &mut Meeting) {
        if let Some(peer) = self.peer.as_mut().filter(|it| it.is_open()) {
            self.pulse.sent(peer.send(frame));
        } else if let (Some(guest), Some((sealer, _))) = (self.guest, &mut self.seal) {
            let data = frame.write();
            self.pulse.sent(data.len());
            meeting.send(guest, &sealer.seal(&data));
        }
    }

    /// Sends them away, after what was said before.
    pub(super) fn close(&mut self, meeting: &mut Meeting, now: Instant) {
        if let Some(guest) = self.guest.take() {
            meeting.send(guest, &[]);
        }
        self.closes = Some(now + GOODBYE);
    }

    /// Takes a packet, if it is from them.
    pub(super) fn take(&mut self, packet: &Packet<'_>, now: Instant, post: Post<'_>) -> bool {
        (self.peer.as_mut()).is_some_and(|peer| peer.hear(packet, now, post))
    }

    /// Does what is due, and gives when to come again.
    pub(super) fn drive(
        &mut self,
        around: &mut Around<'_>,
        heard: &mut Vec<FromGuest>,
    ) -> Result<Instant, Ended> {
        let now = around.now;
        if let Some(end) = self.closes {
            let is_quiet = self.peer.as_mut().is_none_or(Peer::is_quiet);
            if now >= end || is_quiet {
                return Err(Ended::Closed);
            }
        } else {
            if now.saturating_duration_since(self.heard) > SILENCE {
                return Err(Ended::Silent);
            }
            self.ask(around);
            self.send_pictures(around);
        }
        let ask = if self.is_in {
            self.pulse.due()
        } else {
            self.heard.max(self.asked) + ASK
        };
        let mut next = self.closes.unwrap_or(ask);
        let (Some(peer), Some(udp)) = (&mut self.peer, around.udp) else {
            return Ok(next);
        };
        let was_open = peer.is_open();
        let mut said = Vec::new();
        next = next.min(peer.drive(now, &|it| udp.post(it), &mut said));
        if !peer.is_alive(now) {
            // Before it was open, everything went through the meeting point, and still does.
            self.peer = None;
            return if was_open {
                Err(Ended::Broken)
            } else {
                Ok(next)
            };
        }
        if !was_open && peer.is_open() {
            self.pulse.go_direct(now);
        }
        if !said.is_empty() || was_open != peer.is_open() {
            // There may be room for more pictures, or another way for them.
            next = now;
        }
        for data in said {
            heard.extend(self.hear(&data, around)?);
        }
        Ok(next)
    }

    /// Asks whether they are there. If they are in, this measures the connection as well.
    fn ask(&mut self, around: &mut Around<'_>) {
        let now = around.now;
        if !self.is_in {
            if now.saturating_duration_since(self.heard.max(self.asked)) >= ASK {
                self.asked = now;
                self.send(&Frame::Ping(0), around.meeting);
            }
        } else if let Some(number) = self.pulse.ask(now) {
            self.is_measured |= self.pulse.is_missing();
            self.send(&Frame::Ping(number), around.meeting);
        }
    }

    /// How good the connection is, if that was measured since the last time.
    pub(super) fn measured(&mut self, now: Instant) -> Option<Quality> {
        let is_new = std::mem::take(&mut self.is_measured);
        is_new.then(|| self.pulse.quality(now)).flatten()
    }

    fn send_pictures(&mut self, around: &mut Around<'_>) {
        while self.is_in && self.window.has_room() {
            let Some(next) = self.progress.next(around.pictures) else {
                return;
            };
            let bytes = match next {
                Next::Words(words) => {
                    self.send(&Frame::Words(&words), around.meeting);
                    words.len()
                }
                Next::Piece(piece) => {
                    self.send(&Frame::Piece(&piece), around.meeting);
                    piece.len()
                }
            };
            self.window.sent(bytes, around.now);
        }
    }
}
