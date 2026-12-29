//! The side of a guest: opens the channels, makes the offer, and takes the answer.

use std::time::Instant;

use onyx_talk::LONGEST_FRAME;
use str0m::Candidate;
use str0m::change::SdpAnswer;
use str0m::channel::{ChannelConfig, Reliability};

use super::{PICTURES, PULSE, Peer, WORDS, begin};

impl Peer {
    /// Offers a connection to the host. The words go there, and [`Self::accept`] takes what
    /// comes back.
    pub(in crate::wire) fn offer(ours: Vec<Candidate>, now: Instant) -> Option<(Self, String)> {
        let mut rtc = begin(ours, now);
        let mut change = rtc.sdp_api();
        change.add_channel(WORDS.into());
        change.add_channel(PICTURES.into());
        change.add_channel_with_config(ChannelConfig {
            label: PULSE.into(),
            ordered: false,
            reliability: Reliability::MaxRetransmits { retransmits: 0 },
            ..ChannelConfig::default()
        });
        let (offer, pending) = change.apply()?;
        Some((Self::new(rtc, Some(pending), now), offer.to_sdp_string()))
    }

    /// The host has answered. Whether that is understood.
    pub(in crate::wire) fn accept(&mut self, answer: &str) -> bool {
        let Some(offer) = self.offer.take().filter(|_| answer.len() <= LONGEST_FRAME) else {
            return false;
        };
        let answer = SdpAnswer::from_sdp_string(answer).map_err(|error| error.to_string());
        let accepted = answer.and_then(|answer| {
            let accepted = self.rtc.sdp_api().accept_answer(offer, answer);
            accepted.map_err(|error| error.to_string())
        });
        if let Err(error) = &accepted {
            log::info!("no direct connection, since the answer is not understood: {error}");
        }
        accepted.is_ok()
    }
}
