//! Starts the decoders and reads what they write.

use std::sync::Arc;

use super::{PICTURES, Pictures, Player, Shot};
use crate::decoder::{Opened, PlayError, Request};
use crate::dimmer::Dimmer;
use crate::mixer::Chunk;
use crate::stream::{Stream, fill};

/// How many pieces of sound are decoded ahead, of 21 ms each.
const CHUNKS: usize = 48;
const CHUNK: usize = 1024;

impl<P: Clone + Send + 'static> Player<P> {
    pub(super) fn open_pictures(&self, from: f64) -> Option<Pictures<P>> {
        let vision = self.film.vision.as_ref()?;
        let (time, dimmer) = (vision.rate.time(), Dimmer::of(vision.colours));
        let (size, burnt) = (self.look.size, self.burnt);
        let (make, mut count) = (Arc::clone(&self.make), 0_u32);
        let stream = Stream::start(
            PICTURES,
            self.opener(Request::Pictures { from, size, burnt }),
            move |output| {
                let mut bytes = vec![0; size.bytes()];
                if !fill(output, &mut bytes) {
                    return None;
                }
                if let Some(dimmer) = dimmer {
                    dimmer.dim(&mut bytes);
                }
                let at = f64::from(count).mul_add(time, from);
                count = count.checked_add(1)?;
                let picture = make(size, bytes)?;
                Some(Shot { at, picture })
            },
        );
        Some(Pictures { stream, from })
    }

    pub(super) fn open_sound(&self, from: f64) -> Option<Stream<Chunk>> {
        let (track, loudness) = (self.track, self.look.loudness);
        self.film.sounds.get(track)?;
        Some(Stream::start(
            CHUNKS,
            self.opener(Request::Sound {
                from,
                track,
                loudness,
            }),
            |output| {
                let mut bytes = [0; CHUNK * 8];
                fill(output, &mut bytes).then(|| {
                    bytes
                        .as_chunks::<8>()
                        .0
                        .iter()
                        .copied()
                        .map(frame)
                        .collect()
                })
            },
        ))
    }

    fn opener(
        &self,
        request: Request,
    ) -> impl FnOnce() -> Result<Opened, PlayError> + Send + 'static {
        let (decoder, film) = (Arc::clone(&self.decoder), Arc::clone(&self.film));
        let path = self.path.clone();
        move || decoder.open(&path, &film, request)
    }
}

/// Two samples of four bytes. Broken ones would hurt the ears.
pub(super) fn frame(bytes: [u8; 8]) -> [f32; 2] {
    let sample = |at: usize| {
        let bytes = [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]];
        let sample = f32::from_le_bytes(bytes);
        if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    };
    [sample(0), sample(4)]
}
