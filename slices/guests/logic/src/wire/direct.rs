//! [`Peer`]: a direct connection between the host and one guest, with WebRTC.
//!
//! It has two channels. What is said has one of its own, so that no picture holds it up. A
//! third one is only for measuring: what gets lost there is not sent again. An older page does
//! not have it. The guest opens them and makes the offer, in `offer`, since they are the one who
//! knows when they are in.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use onyx_talk::{Frame, LONGEST_FRAME};
use str0m::change::{SdpOffer, SdpPendingOffer};
use str0m::channel::ChannelId;
use str0m::net::{Protocol, Receive, Transmit};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcError};

use super::udp::Packet;

mod offer;
#[cfg(test)]
mod tests;

const WORDS: &str = "words";
const PICTURES: &str = "pictures";
const PULSE: &str = "pulse";
/// More is not taken by the library. Without this it would be 128 KB, too few for a line that
/// is fast and long.
const BUFFER: usize = 2 * 1024 * 1024;
/// What waits for somebody who does not take it. All drawings of a long talk are smaller, and
/// whoever is sent away for it comes back and gets the latest.
const MOST_WAITING: usize = 16 * 1024 * 1024;
/// Until a connection has to be there.
const PATIENCE: Duration = Duration::from_secs(20);

/// Brings a packet on its way.
pub(super) type Post<'a> = &'a dyn Fn(&Transmit);

pub(super) struct Peer {
    rtc: Rtc,
    /// What has happened since the last [`Self::drive`]. Only that changes who we are, so that
    /// whoever calls it sees the difference.
    events: Vec<Event>,
    words: Channel,
    pictures: Channel,
    pulse: Channel,
    /// Of a guest, until the host has answered.
    offer: Option<SdpPendingOffer>,
    /// It is given up if it is not open by then.
    until: Instant,
}

#[derive(Default)]
struct Channel {
    id: Option<ChannelId>,
    waiting: VecDeque<Vec<u8>>,
    /// How much that is, in bytes.
    size: usize,
}

/// With the addresses where we can be reached.
fn begin(ours: Vec<Candidate>, now: Instant) -> Rtc {
    let mut rtc = Rtc::builder()
        .set_sctp_max_buffered_amount(BUFFER)
        .build(now);
    for candidate in ours {
        rtc.add_local_candidate(candidate);
    }
    rtc
}

impl Peer {
    /// Answers the offer of a guest. `None` if it is not understood.
    pub(super) fn answer(
        offer: &str,
        ours: Vec<Candidate>,
        now: Instant,
    ) -> Option<(Self, String)> {
        let mut rtc = begin(ours, now);
        let offer = SdpOffer::from_sdp_string(offer);
        let answer = offer.map_err(|error| error.to_string()).and_then(|offer| {
            let answer = rtc.sdp_api().accept_offer(offer);
            answer.map_err(|error| error.to_string())
        });
        match answer {
            Ok(answer) => {
                let peer = Self::new(rtc, None, now);
                Some((peer, answer.to_sdp_string()))
            }
            Err(error) => {
                log::info!("no direct connection, since the offer is not understood: {error}");
                None
            }
        }
    }

    fn new(rtc: Rtc, offer: Option<SdpPendingOffer>, now: Instant) -> Self {
        Self {
            rtc,
            events: Vec::new(),
            words: Channel::default(),
            pictures: Channel::default(),
            pulse: Channel::default(),
            offer,
            until: now + PATIENCE,
        }
    }

    pub(super) const fn is_open(&self) -> bool {
        self.words.id.is_some() && self.pictures.id.is_some()
    }

    pub(super) fn is_alive(&self, now: Instant) -> bool {
        self.rtc.is_alive() && (self.is_open() || now < self.until)
    }

    /// Whether everything that was said is on its way.
    pub(super) fn is_quiet(&mut self) -> bool {
        let id = self.words.id;
        let waits = id
            .and_then(|id| self.rtc.channel(id))
            .map(|mut it| it.buffered_amount());
        self.words.waiting.is_empty() && waits.unwrap_or(0) == 0
    }

    /// Gives how many bytes that are.
    pub(super) fn send(&mut self, frame: &Frame<'_>) -> usize {
        let channel = match frame {
            Frame::Piece(_) => &mut self.pictures,
            Frame::Ping(_) | Frame::Pong(_) if self.pulse.id.is_some() => &mut self.pulse,
            Frame::Words(_)
            | Frame::Signal(_)
            | Frame::Ping(_)
            | Frame::Pong(_)
            | Frame::Got(_) => &mut self.words,
        };
        let data = frame.write();
        let bytes = data.len();
        channel.waiting.push_back(data);
        channel.size += bytes;
        if channel.size > MOST_WAITING {
            log::info!("a guest takes nothing of what is sent");
            self.rtc.disconnect();
        }
        bytes
    }

    /// Takes a packet, if it is for this connection.
    pub(super) fn hear(&mut self, packet: &Packet<'_>, now: Instant, post: Post<'_>) -> bool {
        let Ok(contents) = packet.data.try_into() else {
            return false;
        };
        let packet = Receive {
            proto: Protocol::Udp,
            source: packet.from,
            destination: packet.to,
            contents,
        };
        let input = Input::Receive(now, packet);
        if !self.rtc.accepts(&input) {
            return false;
        }
        if let Err(error) = self.rtc.handle_input(input) {
            self.fail(&error);
        } else {
            // At once, since the library keeps only 30 packets, and fails when there are more.
            // A computer that is busy elsewhere finds hundreds.
            self.work(post);
        }
        true
    }

    fn fail(&mut self, error: &RtcError) {
        log::info!("a direct connection has failed: {error}");
        self.rtc.disconnect();
    }

    /// Has the library do what it can do now, and gives when it has more. `None` if it failed.
    fn work(&mut self, post: Post<'_>) -> Option<Instant> {
        loop {
            match self.rtc.poll_output() {
                Ok(Output::Timeout(at)) => return Some(at),
                Ok(Output::Transmit(it)) => post(&it),
                Ok(Output::Event(event)) => self.events.push(event),
                Err(error) => {
                    self.fail(&error);
                    return None;
                }
            }
        }
    }

    /// Sends what is due, collects what was said, and gives when to come again.
    pub(super) fn drive(
        &mut self,
        now: Instant,
        post: Post<'_>,
        said: &mut Vec<Vec<u8>>,
    ) -> Instant {
        let far = now + PATIENCE;
        if !self.rtc.is_alive() || self.rtc.handle_input(Input::Timeout(now)).is_err() {
            self.rtc.disconnect();
            return far;
        }
        let next = loop {
            for event in std::mem::take(&mut self.events) {
                self.on(event, said);
            }
            let is_done = !self.hand_over();
            // What was handed over has to be sent now.
            let next = self.work(post);
            if next.is_none() || is_done && self.events.is_empty() {
                break next;
            }
        };
        next.map_or(far, |at| at.min(far))
    }

    /// Gives to the library what it takes. Whether it has taken anything.
    fn hand_over(&mut self) -> bool {
        let mut has_any = false;
        for channel in [&mut self.pulse, &mut self.words, &mut self.pictures] {
            let Some(mut open) = channel.id.and_then(|id| self.rtc.channel(id)) else {
                continue;
            };
            while let Some(next) = channel.waiting.front() {
                // It says only by this value that there is no room.
                if !matches!(open.write(true, next), Ok(true)) {
                    break;
                }
                channel.size -= next.len();
                channel.waiting.pop_front();
                has_any = true;
            }
        }
        has_any
    }

    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "the library has many events for sound and pictures"
    )]
    fn on(&mut self, event: Event, said: &mut Vec<Vec<u8>>) {
        match event {
            Event::ChannelOpen(id, name) if name == WORDS => self.words.id = Some(id),
            Event::ChannelOpen(id, name) if name == PICTURES => self.pictures.id = Some(id),
            Event::ChannelOpen(id, name) if name == PULSE => self.pulse.id = Some(id),
            Event::ChannelData(it) if it.data.len() <= LONGEST_FRAME => said.push(it.data),
            Event::ChannelData(_)
            | Event::ChannelClose(_)
            | Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                self.rtc.disconnect();
            }
            _ => {}
        }
    }
}
