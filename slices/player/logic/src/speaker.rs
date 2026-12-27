//! [`Speaker`]: a thread that asks the [`Deck`] for sound and gives it to the loudspeaker of
//! the system, or to nobody.
//!
//! A film without a sound, and a computer without a loudspeaker, need the same steady hand.
//! So silence is played as well, and the film goes on in the same way.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{BufferSize, ErrorKind, OutputCallbackInfo, StreamConfig};

use crate::deck::Deck;
use crate::stretch::RATE;

/// Where the sound goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Output {
    /// To the loudspeaker that the system uses.
    #[default]
    Loudspeaker,
    /// To nobody, but in the same time.
    Nobody,
}

impl Output {
    /// The loudspeaker, but nobody where films are made up, since tests must not be heard.
    #[must_use]
    pub fn usual() -> Self {
        #[cfg(any(test, feature = "test-support"))]
        if crate::testing::is_made_up() {
            return Self::Nobody;
        }
        Self::Loudspeaker
    }
}

/// How often a silent buffer is taken.
const TICK: Duration = Duration::from_millis(10);

/// How often to look whether the loudspeaker is still there.
const GLANCE: Duration = Duration::from_millis(250);

/// After this time a loudspeaker that was lost is looked for again.
const AGAIN: Duration = Duration::from_secs(2);

/// A loudspeaker that takes nothing for so long is lost, although nobody said so. That happens
/// when the sound server of the system ends, or the computer has slept.
const SILENT: Duration = Duration::from_secs(1);

/// So long after the last sound it is given back, since keeping it open costs power.
const REST: Duration = Duration::from_secs(10);

/// Dropping it ends the thread.
#[derive(Debug)]
pub(crate) struct Speaker(Sender<Wake>);

/// Something is played again.
struct Wake;

impl Speaker {
    pub(crate) fn start(deck: Arc<Deck>, output: Output) -> Self {
        let (sender, orders) = mpsc::channel();
        let thread = std::thread::Builder::new().name("player-sound".into());
        if let Err(error) = thread.spawn(move || run(&deck, output, &orders)) {
            log::warn!("nothing can be heard: {error}");
        }
        Self(sender)
    }

    pub(crate) fn wake(&self) {
        // Fails only without the thread, which was said above.
        let _ = self.0.send(Wake);
    }
}

fn run(deck: &Arc<Deck>, output: Output, orders: &Receiver<Wake>) {
    loop {
        // Nothing is opened before something is played.
        if deck.rests_for(Duration::ZERO) && orders.recv().is_err() {
            return;
        }
        let ended = match output {
            Output::Loudspeaker => match play(deck, orders) {
                Ok(ended) => Some(ended),
                Err(error) => {
                    log::warn!("the loudspeaker cannot be used: {error}");
                    None
                }
            },
            Output::Nobody => None,
        };
        let ended = ended.unwrap_or_else(|| {
            let time = (output == Output::Loudspeaker).then_some(AGAIN);
            play_silently(deck, orders, time)
        });
        if ended == Ended::Dropped {
            return;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// Nobody wants to hear anything any more.
    Dropped,
    /// Nothing was played for a while, or it has to be opened anew.
    Released,
}

/// Until the player is gone, or rests, or the loudspeaker is lost.
fn play(deck: &Arc<Deck>, orders: &Receiver<Wake>) -> Result<Ended, cpal::Error> {
    let device = cpal::default_host().default_output_device();
    let device = device.ok_or_else(|| cpal::Error::from(ErrorKind::DeviceNotAvailable))?;
    let config = StreamConfig {
        channels: 2,
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it is 48000"
        )]
        sample_rate: RATE as u32,
        buffer_size: BufferSize::Default,
    };
    let (lost, is_lost) = mpsc::channel();
    let source = Arc::clone(deck);
    let stream = device.build_output_stream(
        config,
        move |out: &mut [f32], info: &OutputCallbackInfo| {
            let time = info.timestamp();
            let until = time.playback.saturating_duration_since(time.callback);
            source.fill(out, Instant::now() + until);
        },
        move |error: cpal::Error| {
            log::debug!("the loudspeaker says: {error}");
            // Others, such as a buffer that came too late, pass by themselves.
            if matches!(
                error.kind(),
                ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated
            ) {
                let _ = lost.send(());
            }
        },
        None,
    )?;
    stream.play()?;
    let start = Instant::now();
    loop {
        match orders.recv_timeout(GLANCE) {
            Err(RecvTimeoutError::Disconnected) => return Ok(Ended::Dropped),
            Ok(Wake) | Err(RecvTimeoutError::Timeout) => {}
        }
        let is_dead = start.elapsed() > SILENT && deck.is_ignored_for(SILENT);
        if is_dead {
            log::debug!("the loudspeaker takes nothing");
        }
        if is_dead || is_lost.try_recv().is_ok() || deck.rests_for(REST) {
            return Ok(Ended::Released);
        }
    }
}

/// The same without a loudspeaker, at most for some time.
fn play_silently(deck: &Deck, orders: &Receiver<Wake>, time: Option<Duration>) -> Ended {
    let start = Instant::now();
    let (mut given, mut buffer) = (0_u64, Vec::new());
    loop {
        match orders.recv_timeout(TICK) {
            Err(RecvTimeoutError::Disconnected) => return Ended::Dropped,
            Ok(Wake) | Err(RecvTimeoutError::Timeout) => {}
        }
        let passed = start.elapsed();
        if time.is_some_and(|time| passed > time) || deck.rests_for(REST) {
            return Ended::Released;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it counts frames since the start"
        )]
        let due = (passed.as_secs_f64() * RATE) as u64;
        // After the computer has slept there is no need to catch up.
        let count = usize::try_from(due - given).unwrap_or_default().min(9600);
        #[expect(
            clippy::cast_precision_loss,
            reason = "it counts frames since the start"
        )]
        let when = start + Duration::from_secs_f64(given as f64 / RATE);
        given = due;
        buffer.resize(count * 2, 0.0);
        deck.fill(&mut buffer, when);
    }
}
