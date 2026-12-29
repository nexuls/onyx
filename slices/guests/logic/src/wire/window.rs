//! [`Window`]: how many pictures may be on their way to one guest.
//!
//! What was handed to the system waits there, and nothing can go past it. On a slow line, a
//! "Next" would wait behind all the pictures. So only so much is handed over that it arrives
//! soon, and how much that is shows by itself: as long as pieces do not take longer than the
//! fastest one, there may be more of them.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

const LEAST: usize = 32 * 1024;
const MOST: usize = 1024 * 1024;
/// Pieces may take so much longer than the fastest. It is what others have to wait at most.
const PATIENCE: Duration = Duration::from_millis(250);

#[derive(Debug)]
pub(super) struct Window {
    /// In bytes.
    size: usize,
    /// What has not arrived, with its size.
    under_way: VecDeque<(Instant, usize)>,
    bytes: usize,
    fastest: Duration,
    /// Until then it does not shrink again. What arrives before was sent before.
    rests: Option<Instant>,
    /// All that have arrived. It starts again after the largest number.
    arrived: u32,
}

impl Window {
    pub(super) fn new() -> Self {
        Self {
            size: 2 * LEAST,
            under_way: VecDeque::new(),
            bytes: 0,
            fastest: Duration::MAX,
            rests: None,
            arrived: 0,
        }
    }

    pub(super) const fn has_room(&self) -> bool {
        self.bytes < self.size
    }

    pub(super) fn sent(&mut self, bytes: usize, now: Instant) {
        self.under_way.push_back((now, bytes));
        self.bytes += bytes;
    }

    /// The guest has got so many since the beginning. Gives how many of them are new, and
    /// `None` if there were never so many. An older number can come late, when the guest has
    /// just begun to use another way.
    pub(super) fn got(&mut self, all: u32, now: Instant) -> Option<usize> {
        if all.wrapping_sub(self.arrived) > u32::MAX / 2 {
            return Some(0);
        }
        let new = usize::try_from(all.wrapping_sub(self.arrived)).ok()?;
        if new > self.under_way.len() {
            return None;
        }
        self.arrived = all;
        for (sent, bytes) in self.under_way.drain(..new) {
            self.bytes -= bytes;
            let took = now.saturating_duration_since(sent);
            self.fastest = self.fastest.min(took);
            let most = self.fastest + PATIENCE;
            if took < self.fastest + PATIENCE / 2 {
                self.size = (self.size + bytes).min(MOST);
            } else if took > most && self.rests.is_none_or(|end| now >= end) {
                self.rests = Some(now + took);
                self.size = shrink(self.size, most, took).max(LEAST);
            }
        }
        Some(new)
    }
}

/// So much of the size that a piece would have taken `most` instead of `took`.
fn shrink(size: usize, most: Duration, took: Duration) -> usize {
    let all = size as u128 * most.as_millis() / took.as_millis().max(1);
    usize::try_from(all).unwrap_or(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIECE: usize = 16 * 1024;

    /// Sends for 20 seconds over a line and gives how much of it was used, from 0 to 1, and
    /// how long the last pieces have waited.
    fn play(bytes_in_second: f64, there_and_back: Duration) -> (f64, Duration) {
        let start = Instant::now();
        let mut window = Window::new();
        let mut line = VecDeque::new();
        // When the line has sent everything.
        let mut free = start;
        let (mut all, mut wait) = (0, Duration::ZERO);
        for step in 0..20_000 {
            let now = start + Duration::from_millis(step);
            while line.front().is_some_and(|(at, _)| *at <= now) {
                let (_, sent) = line.pop_front().unwrap();
                all += 1;
                wait = now - sent;
                window.got(all, now).unwrap();
            }
            while window.has_room() {
                window.sent(PIECE, now);
                free = free.max(now) + Duration::from_secs_f64(16384.0 / bytes_in_second);
                line.push_back((free + there_and_back, now));
            }
        }
        (f64::from(all) * 16384.0 / bytes_in_second / 20.0, wait)
    }

    #[test]
    fn a_line_is_used_but_never_filled() {
        for (speed, latency) in [(100e3, 600), (250e3, 600), (1e6, 50), (5e6, 20), (1e6, 600)] {
            let latency = Duration::from_millis(latency);
            let (used, wait) = play(speed, latency);
            assert!(used > 0.6, "{speed} {latency:?}: {used}");
            let piece = Duration::from_secs_f64(2.0 * 16384.0 / speed);
            assert!(
                wait < latency + PATIENCE * 2 + piece,
                "{speed} {latency:?}: {wait:?}"
            );
        }
    }

    #[test]
    fn a_guest_cannot_get_what_was_never_sent() {
        let now = Instant::now();
        let mut window = Window::new();
        window.sent(10, now);
        assert_eq!(window.got(2, now), None);
        assert_eq!(window.got(1, now), Some(1));
        assert_eq!(window.got(0, now), Some(0), "late, on another way");
    }
}
